//! The sampling stage of the candidate WASM's data plane: one packet in N of
//! the sampled class is marked for a trace at the first switch it enters,
//! and forwarding is unchanged. A4_SWITCH_WASM overrides submission/switch.wasm.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    packet::{IpAddr, Packet},
    tinyvm::{PipelineResult, StageDecision, ValidatorLimits, run_stage, validate},
    types::{MetaKey, PacketId, PortId},
    wasm::{LoadedProgram, WasmLimits, load_program_observed},
};
use std::{path::PathBuf, sync::OnceLock, time::Duration};
use switch_program_types as wire;

const WEB: u8 = wire::A4_WEB;
const VIDEO: u8 = wire::A4_VIDEO;

fn info() -> wire::A4InfoW {
    wire::A4InfoW {
        as_id: 1,
        switches: vec![11, 12, 13],
        internal: vec![
            wire::A4LinkW { a: 11, a_port: 1, b: 12, b_port: 1 },
            wire::A4LinkW { a: 12, a_port: 2, b: 13, b_port: 1 },
        ],
        borders: vec![
            wire::A4BorderW { switch: 11, port: 0, peer_as: 2, rel: wire::A4_PEER },
            wire::A4BorderW { switch: 11, port: 4, peer_as: 99, rel: wire::A4_TIER1 },
        ],
        own: vec![wire::A4PrefixW { addr: 0x0a01_0000, len: 24, switch: 13, port: 3, class: WEB }],
        routes: vec![
            wire::A4RouteW { addr: 0x0a02_0000, len: 24, switch: 11, port: 0, rel: wire::A4_PEER, as_path: vec![2], med: 0 },
            wire::A4RouteW { addr: 0, len: 0, switch: 11, port: 4, rel: wire::A4_TIER1, as_path: vec![99], med: 0 },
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
        WasmLimits { fuel_per_call: 400_000_000, max_output_bytes: 1 << 20, max_table_entries: 1 << 16, ..Default::default() },
    )
    .unwrap()
}

/// A customer packet toward AS 2 (out of switch 11) or toward our own home.
fn customer(class: u8, ingress: u16, dst: u32) -> Packet {
    let mut p = Packet::new(PacketId::new(1), Duration::ZERO, 1000);
    p.ip_proto = 17;
    p.ip_src = IpAddr(0x0a01_0001);
    p.ip_dst = IpAddr(dst);
    p.ip_dscp = class;
    p.ip_ttl = 63;
    p.ingress_port = Some(PortId::new(ingress));
    // Metadata of an earlier switch must not leak into the sampling decision.
    p.metadata.insert(MetaKey::new(12), 1);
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

/// Positions (1-based) of the marked packets among `count` sent.
fn marks(loaded: &mut LoadedProgram, count: usize, make: impl Fn() -> Packet) -> Vec<usize> {
    (1..=count)
        .filter(|_| {
            let (decision, result) = run(loaded, &mut make());
            assert_eq!(decision, StageDecision::Continue);
            result.trace_marked
        })
        .collect()
}

/// The marks must be evenly spaced; returns the spacing (N).
fn spacing(marked: &[usize]) -> usize {
    assert!(marked.len() >= 3, "too few marks: {marked:?}");
    let n = marked[0];
    assert!((2..=64).contains(&n), "first mark at {n}");
    assert!(marked.windows(2).all(|w| w[1] - w[0] == n), "uneven marks {marked:?}");
    n
}

#[test]
fn the_program_has_five_stages_that_pass_the_validator() {
    let loaded = load(11);
    assert_eq!(loaded.program.stages.len(), 5, "fairness build excepted");
    validate(&loaded.program, &loaded.state, &ValidatorLimits::default()).unwrap();
}

#[test]
fn the_sampled_class_arriving_on_a_border_is_marked_one_in_n() {
    let mut loaded = load(11);
    let marked = marks(&mut loaded, 400, || customer(WEB, 0, 0x0a02_0001));
    let n = spacing(&marked);
    assert_eq!(marked.len(), 400 / n);
    let tier1 = marks(&mut loaded, 400, || customer(WEB, 4, 0x0a09_0001));
    assert_eq!(spacing(&tier1), n, "the Tier-1 link is an entry port");
}

#[test]
fn a_host_facing_port_marks_outbound_packets() {
    let mut loaded = load(13);
    let marked = marks(&mut loaded, 400, || customer(WEB, 3, 0x0a02_0001));
    spacing(&marked);
}

#[test]
fn another_class_is_never_marked_while_web_is_sampled() {
    let mut loaded = load(11);
    assert!(marks(&mut loaded, 400, || customer(VIDEO, 0, 0x0a02_0001)).is_empty());
}

#[test]
fn packets_from_inside_the_as_are_never_marked() {
    let mut loaded = load(11);
    assert!(marks(&mut loaded, 400, || customer(WEB, 1, 0x0a02_0001)).is_empty());
}

#[test]
fn marking_does_not_change_the_egress_or_queue() {
    let mut loaded = load(11);
    let outcomes: Vec<_> = (0..40)
        .map(|_| {
            let (_, result) = run(&mut loaded, &mut customer(WEB, 0, 0x0a02_0001));
            (result.egress_port, result.queue.map(|q| q.raw()), result.trace_marked)
        })
        .collect();
    assert!(outcomes.iter().any(|o| o.2) && outcomes.iter().any(|o| !o.2));
    assert!(outcomes.iter().all(|o| o.0 == outcomes[0].0 && o.1 == outcomes[0].1));
}

#[test]
fn the_mark_flag_set_by_an_earlier_switch_does_not_count_a_packet_here() {
    let mut loaded = load(11);
    // Not sampled here (internal ingress), though m12 arrived set.
    let mut p = customer(WEB, 1, 0x0a02_0001);
    p.metadata.insert(MetaKey::new(12), 7);
    let (_, result) = run(&mut loaded, &mut p);
    assert!(!result.trace_marked);
    assert_eq!(p.metadata[&MetaKey::new(12)], 0);
}
