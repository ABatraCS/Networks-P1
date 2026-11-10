//! Actual experimental WASM, interpreted with persistent TinyVM registers.
//! Build `make program-fairness` first. This is deliberately a separate target
//! from the default submission tests; A4_FAIRNESS_WASM may select a snapshot.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    controller::{ControllerAction, SwitchController},
    packet::{IpAddr, Packet},
    tinyvm::{PipelineResult, StageDecision, ValidatorLimits, run_stage, validate},
    types::{MetaKey, PacketId, PortId, RegisterArrayId, TableId},
    wasm::{LoadedProgram, WasmLimits, load_program_observed},
};
use std::{path::PathBuf, sync::OnceLock, time::Duration};
use switch_program_types as wire;

const FIRST: u32 = 0x0a01_0001;
const SECOND: u32 = 0x0a01_0101;
const DEST: u32 = 0x0a02_0001;

fn info() -> wire::A4InfoW {
    wire::A4InfoW {
        as_id: 1,
        switches: vec![11],
        internal: vec![],
        borders: [(0, 2), (1, 3)]
            .into_iter()
            .map(|(port, peer_as)| wire::A4BorderW {
                switch: 11,
                port,
                peer_as,
                rel: wire::A4_PEER,
            })
            .collect(),
        own: [0x0a01_0000, 0x0a01_0100]
            .into_iter()
            .map(|addr| wire::A4PrefixW {
                addr,
                len: 24,
                switch: 11,
                port: 2,
                class: wire::A4_WEB,
            })
            .collect(),
        routes: [(0x0a02_0000, 0, 2), (0x0a03_0000, 1, 3)]
            .into_iter()
            .map(|(addr, port, peer)| wire::A4RouteW {
                addr,
                len: 24,
                switch: 11,
                port,
                rel: wire::A4_PEER,
                as_path: vec![peer],
                med: 0,
            })
            .collect(),
        queue_bytes: 12500,
    }
}

fn load() -> LoadedProgram {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let path = std::env::var_os("A4_FAIRNESS_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("submission/switch-fairness-experimental.wasm")
            });
        std::fs::read(&path)
            .unwrap_or_else(|e| panic!("build experimental WASM first: {}: {e}", path.display()))
    });
    let loaded = load_program_observed(
        bytes,
        11,
        vec![0, 1, 2],
        vec![8_000_000; 3],
        vec![],
        None,
        None,
        Some(info()),
        WasmLimits {
            fuel_per_call: 400_000_000,
            max_output_bytes: 1 << 20,
            max_table_entries: 1 << 16,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        loaded.program.stages.len(),
        8,
        "this must be the experimental feature build"
    );
    validate(&loaded.program, &loaded.state, &ValidatorLimits::default()).unwrap();
    loaded
}

fn send(
    loaded: &mut LoadedProgram,
    src: u32,
    dst: u32,
    class: u8,
) -> (StageDecision, PipelineResult, Packet) {
    let mut packet = Packet::new(PacketId::new(1), Duration::ZERO, 1000);
    packet.ip_src = IpAddr(src);
    packet.ip_dst = IpAddr(dst);
    packet.ip_proto = 17;
    packet.ip_dscp = class;
    packet.ip_ttl = 63;
    packet.ingress_port = Some(PortId::new(2));
    // A prior hop's per-switch metadata must not select another group's state.
    for key in [1, 10, 20, 21, 22, 23, 24, 25, 26] {
        packet.metadata.insert(MetaKey::new(key), u64::MAX);
    }
    let mut result = PipelineResult::default();
    let mut decision = StageDecision::Continue;
    for stage in &loaded.program.stages {
        decision = run_stage(stage, &mut packet, &mut loaded.state, &mut result);
        if decision != StageDecision::Continue {
            break;
        }
    }
    assert_eq!(
        packet.ip_dscp, class,
        "fairness must preserve the class tag"
    );
    assert_eq!(packet.ip_ttl, 63);
    (decision, result, packet)
}

fn queues(
    loaded: &mut LoadedProgram,
    src: u32,
    dst: u32,
    class: u8,
    count: usize,
) -> Vec<Option<u16>> {
    (0..count)
        .map(|_| {
            let (decision, result, _) = send(loaded, src, dst, class);
            if decision == StageDecision::Drop {
                None
            } else {
                assert_eq!(decision, StageDecision::Continue);
                Some(result.queue.unwrap().raw())
            }
        })
        .collect()
}

fn apply_timer(loaded: &mut LoadedProgram, seconds: u64) {
    // Apply emitted updates in their order. This unit-level VM test deliberately
    // excludes config-pipe delay; gap safety is exercised separately below.
    for action in loaded.controller.on_timer(Duration::from_secs(seconds)) {
        match action {
            ControllerAction::InstallTableEntry { table_id, entry } => loaded
                .state
                .table_mut(table_id)
                .unwrap()
                .install(entry)
                .unwrap(),
            ControllerAction::DeleteTableEntry { table_id, entry_id } => {
                loaded.state.table_mut(table_id).unwrap().delete(entry_id);
            }
            _ => {}
        }
    }
    assert!(!loaded.controller.failed);
}

#[test]
fn burst_is_shared_by_ips_in_a_prefix_but_separate_across_prefixes_and_egresses() {
    let mut loaded = load();
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_WEB, 5),
        vec![Some(5), Some(5), Some(3), Some(3), None]
    );
    assert_eq!(
        queues(&mut loaded, FIRST + 1, DEST, wire::A4_WEB, 1),
        vec![None]
    );
    assert_eq!(
        queues(&mut loaded, SECOND, DEST, wire::A4_WEB, 1),
        vec![Some(5)]
    );
    assert_eq!(
        queues(&mut loaded, FIRST, 0x0a03_0001, wire::A4_WEB, 1),
        vec![Some(5)]
    );
    assert_eq!(
        queues(&mut loaded, 0xac10_0001, DEST, wire::A4_VIDEO, 5),
        vec![Some(6), Some(6), Some(4), Some(4), None]
    );
    assert_eq!(
        queues(&mut loaded, 0xc000_0201, DEST, wire::A4_WEB, 1),
        vec![None],
        "all unknown prefixes intentionally share the explicit unknown bucket"
    );
}

#[test]
fn urgent_classes_bypass_exhausted_bulk_tokens_and_long_idle_is_burst_capped() {
    let mut loaded = load();
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_VIDEO, 5),
        vec![Some(6), Some(6), Some(4), Some(4), None]
    );
    let before = loaded
        .state
        .register(RegisterArrayId::new(5))
        .unwrap()
        .data
        .clone();
    for (class, queue) in [(wire::A4_CALLS, 2), (wire::A4_TRADING, 1)] {
        assert_eq!(
            queues(&mut loaded, FIRST, DEST, class, 32),
            vec![Some(queue); 32]
        );
    }
    assert_eq!(
        loaded.state.register(RegisterArrayId::new(5)).unwrap().data,
        before
    );
    apply_timer(&mut loaded, 100);
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_WEB, 8),
        vec![Some(5), Some(5), Some(3), Some(3), None, None, None, None],
        "an idle group must not bank 100 seconds of capacity"
    );
}

#[test]
fn config_pipe_mapping_or_line_gap_fails_open_without_spending_another_groups_tokens() {
    let mut loaded = load();
    let before = loaded
        .state
        .register(RegisterArrayId::new(5))
        .unwrap()
        .data
        .clone();
    let ordinary = loaded
        .state
        .table_mut(TableId::new(7))
        .unwrap()
        .entries
        .remove(0);
    assert_eq!(ordinary.key, 1);
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_WEB, 8),
        vec![Some(3); 8]
    );
    assert_eq!(
        loaded.state.register(RegisterArrayId::new(5)).unwrap().data,
        before
    );
    loaded
        .state
        .table_mut(TableId::new(7))
        .unwrap()
        .install(ordinary)
        .unwrap();
    loaded
        .state
        .table_mut(TableId::new(6))
        .unwrap()
        .entries
        .clear();
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_WEB, 8),
        vec![Some(3); 8]
    );
    assert_eq!(
        loaded.state.register(RegisterArrayId::new(5)).unwrap().data,
        before
    );
}

#[test]
fn missing_green_line_keeps_ordinary_policing_and_yellow_classification() {
    let mut loaded = load();
    loaded
        .state
        .table_mut(TableId::new(7))
        .unwrap()
        .entries
        .retain(|e| e.key != 257);
    assert_eq!(
        queues(&mut loaded, FIRST, DEST, wire::A4_WEB, 6),
        vec![Some(3), Some(3), Some(3), Some(3), None, None]
    );
}
