//! Exercise the data plane emitted by the candidate WASM, including adversarial
//! ingress/src combinations. A4_SWITCH_WASM overrides submission/switch.wasm.
//! The candidate is read once: this test never rebuilds or overwrites it.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    controller::{ControllerAction, SwitchController},
    packet::{IpAddr, Packet},
    tinyvm::{PipelineResult, StageDecision, run_stage},
    types::{MetaKey, PacketId, PortId},
    wasm::{LoadedProgram, WasmLimits, load_program_observed},
};
use std::{path::PathBuf, sync::OnceLock, time::Duration};
use switch_program_types as wire;

fn info() -> wire::A4InfoW {
    wire::A4InfoW {
        as_id: 1,
        switches: vec![11, 12, 13],
        internal: vec![
            wire::A4LinkW {
                a: 11,
                a_port: 1,
                b: 12,
                b_port: 1,
            },
            wire::A4LinkW {
                a: 12,
                a_port: 2,
                b: 13,
                b_port: 1,
            },
        ],
        borders: vec![
            wire::A4BorderW {
                switch: 11,
                port: 0,
                peer_as: 2,
                rel: wire::A4_PEER,
            },
            wire::A4BorderW {
                switch: 11,
                port: 4,
                peer_as: 99,
                rel: wire::A4_TIER1,
            },
            wire::A4BorderW {
                switch: 11,
                port: 5,
                peer_as: 3,
                rel: 0,
            },
        ],
        own: vec![wire::A4PrefixW {
            addr: 0x0a01_0000,
            len: 24,
            switch: 13,
            port: 3,
            class: wire::A4_WEB,
        }],
        routes: vec![
            wire::A4RouteW {
                addr: 0x0a02_0000,
                len: 24,
                switch: 11,
                port: 0,
                rel: wire::A4_PEER,
                as_path: vec![2],
                med: 0,
            },
            wire::A4RouteW {
                addr: 0,
                len: 0,
                switch: 11,
                port: 4,
                rel: wire::A4_TIER1,
                as_path: vec![99],
                med: 0,
            },
        ],
        queue_bytes: 12500,
    }
}

fn load(me: u32) -> LoadedProgram {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let path = std::env::var_os("A4_SWITCH_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/switch.wasm"));
        std::fs::read(&path).unwrap_or_else(|e| panic!("build candidate first, cannot read {}: {e}", path.display()))
    });
    load_program_observed(
        bytes,
        me,
        (0..6).collect(),
        vec![1_000_000_000; 6],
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
    .unwrap()
}

fn packet(proto: u8, ingress: u16, src: u32) -> Packet {
    let mut p = Packet::new(PacketId::new(1), Duration::ZERO, 20);
    p.ip_proto = proto;
    p.ip_src = IpAddr(src);
    p.ip_dst = IpAddr(0x0a02_0001);
    p.ip_ttl = 63;
    p.ingress_port = Some(PortId::new(ingress));
    p
}

fn run(loaded: &mut LoadedProgram, p: &mut Packet) -> (StageDecision, PipelineResult) {
    let mut result = PipelineResult::default();
    for stage in &loaded.program.stages {
        let decision = run_stage(stage, p, &mut loaded.state, &mut result);
        if decision != StageDecision::Continue {
            return (decision, result);
        }
    }
    (StageDecision::Continue, result)
}

#[test]
fn externally_supplied_probe_cannot_alias_internal_ingress_or_mark_trace() {
    let mut loaded = load(11);
    // Port 0 is especially important: OR-ing unmasked source bits into ingress
    // could otherwise manufacture internal port 1 from this external ingress.
    for ingress in [0, 2, 3, 4, 5] {
        for target in [0u32, 1, 3, 4, 5, 65535] {
            for forged_low_bits in [0u32, 1, 2, 3, 65535] {
                let mut p = packet(91, ingress, (target << 16) | forged_low_bits);
                p.metadata.insert(MetaKey::new(11), 1);
                let (decision, result) = run(&mut loaded, &mut p);
                assert_eq!(
                    decision,
                    StageDecision::Drop,
                    "ingress={ingress}, target={target}, low={forged_low_bits}"
                );
                assert!(!result.trace_marked);
                assert!(result.egress_port.is_none());
            }
        }
    }
    assert!(!loaded.controller.failed);
}

#[test]
fn foreign_and_customer_controls_drop_before_punt_but_internal_controls_punt() {
    let mut loaded = load(11);
    for proto in [89, 90, 92] {
        for ingress in 0..6 {
            for src in [0, 1, u32::MAX] {
                let mut p = packet(proto, ingress, src);
                p.payload = vec![1; 64];
                let (decision, result) = run(&mut loaded, &mut p);
                if ingress == 1 || (ingress == 0 && proto == 89 && src == 0) {
                    assert_eq!(
                        decision,
                        StageDecision::Punt(competitive_net_sim::packet::PuntReason::Custom(
                            proto as u32
                        ))
                    );
                } else {
                    assert_eq!(
                        decision,
                        StageDecision::Drop,
                        "external/customer control must not occupy punt pipe: proto={proto}, ingress={ingress}, src={src}"
                    );
                }
                assert!(!result.trace_marked);
                assert!(result.egress_port.is_none());
            }
        }
    }
    assert!(!loaded.controller.failed);
}

#[test]
fn helper_probe_targets_only_eligible_border_and_leaves_with_zero_ttl() {
    let mut loaded = load(11);
    let mut p = packet(91, 1, 0);
    let (decision, result) = run(&mut loaded, &mut p);
    assert_eq!(decision, StageDecision::Continue);
    assert_eq!(result.egress_port, Some(PortId::new(0)));
    assert_eq!(
        p.ip_ttl, 0,
        "the foreign ingress must expire this before its pipeline"
    );
    assert!(result.trace_marked);
    assert_eq!(result.queue.unwrap().raw(), 0);
    for target in [1u32, 2, 3, 4, 5, 65535] {
        let mut p = packet(91, 1, target << 16);
        let (decision, result) = run(&mut loaded, &mut p);
        assert_eq!(decision, StageDecision::Drop, "unexpected target {target}");
        assert!(!result.trace_marked);
    }
    assert!(!loaded.controller.failed);
}

#[test]
fn ordinary_packet_across_three_own_switches_clears_inherited_probe_metadata() {
    let mut p = packet(17, 0, 0x0a02_0001);
    p.ip_dst = IpAddr(0x0a01_0001);
    p.ip_dscp = wire::A4_CALLS;
    // Metadata travels with a packet; neither a previous hop nor a malicious
    // initial value may skip normal routing/classification on the next switch.
    for (me, ingress, expected_egress) in [(11, 0, 1), (12, 1, 2), (13, 1, 3)] {
        p.ingress_port = Some(PortId::new(ingress));
        for key in [0, 1, 2, 10, 11, 14] {
            p.metadata.insert(MetaKey::new(key), 1);
        }
        let mut loaded = load(me);
        let (decision, result) = run(&mut loaded, &mut p);
        assert_eq!(decision, StageDecision::Continue);
        assert_eq!(
            result.egress_port,
            Some(PortId::new(expected_egress)),
            "switch {me}"
        );
        assert!(!result.trace_marked, "ordinary data marked at {me}");
        assert_eq!(p.ip_ttl, 63);
        assert_eq!(p.metadata[&MetaKey::new(10)], 0);
        assert_eq!(p.metadata[&MetaKey::new(11)], 0);
        assert!(!loaded.controller.failed);
    }
}

#[test]
fn a_peer_heartbeat_flood_can_punt_only_once_until_the_controller_rearms_it() {
    let mut loaded = load(11);
    for n in 0..1000 {
        let mut p = packet(89, 0, n);
        p.ip_ttl = 0;
        let (decision, result) = run(&mut loaded, &mut p);
        assert_eq!(
            decision,
            if n == 0 {
                StageDecision::Punt(competitive_net_sim::packet::PuntReason::Custom(89))
            } else {
                StageDecision::Drop
            }
        );
        assert!(result.egress_port.is_none());
    }
    for a in loaded.controller.on_timer(Duration::from_millis(50)) {
        match a {
            ControllerAction::InstallTableEntry { table_id, entry } => {
                loaded.state.table_mut(table_id).unwrap().install(entry).unwrap();
            }
            ControllerAction::DeleteTableEntry { table_id, entry_id } => {
                loaded.state.table_mut(table_id).unwrap().delete(entry_id);
            }
            _ => {}
        }
    }
    let (decision, _) = run(&mut loaded, &mut packet(89, 0, 0));
    assert_eq!(decision, StageDecision::Punt(competitive_net_sim::packet::PuntReason::Custom(89)));
    let (decision, _) = run(&mut loaded, &mut packet(89, 0, 0));
    assert_eq!(decision, StageDecision::Drop);
    assert!(!loaded.controller.failed);
}
