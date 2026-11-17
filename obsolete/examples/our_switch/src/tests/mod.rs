//! Unit tests. They live under `src/` rather than a top-level `tests/`
//! because the crate is a `cdylib` only, which an integration test cannot
//! link against, and because they exercise crate-private pieces.
//!
//! Where they can, tests drive the switch through its own handlers --
//! greetings, data punts, timers -- rather than setting its fields.

mod bytes;
mod classes;
mod fairrate;
mod links;
mod policer;
mod queues;
mod routing;
mod wire;

use switch_program_sdk::*;

use crate::OurSwitch;
use crate::control::TICK_NS;
use crate::dataplane::PROTO_GREETING;
use crate::lsa::Lsa;

fn timer(now_ns: u64) -> TimerEvent {
    TimerEvent { now_ns, port_drops: Vec::new(), counters: Vec::new() }
}

/// A greeting from switch `from`, arriving on `port`.
fn greeting(port: u16, from: u32, now_ns: u64) -> PuntEvent {
    PuntEvent {
        seq: 0,
        harness_egress: None,
        arrived_ns: 0,
        now_ns,
        switch_id: 0,
        ingress_port: port,
        reason: PuntReason::Custom(PROTO_GREETING as u32),
        packet_size: 24,
        ip_src: 0xa9fe_0000 | from,
        ip_dst: 0, // no count of the link's traffic
        ip_proto: PROTO_GREETING,
        ip_ttl: u8::MAX, // no byte-count slot, so nothing is recorded
        payload: from.to_le_bytes().to_vec(),
    }
}

/// A customer packet from `src` that missed the route table, on `port`.
fn data(port: u16, src: u32) -> PuntEvent {
    PuntEvent {
        seq: 0,
        harness_egress: None,
        arrived_ns: 0,
        now_ns: 0,
        switch_id: 0,
        ingress_port: port,
        reason: PuntReason::NoRoute,
        packet_size: 1000,
        ip_src: src,
        ip_dst: 0x0a00_ff01,
        ip_proto: 0,
        ip_ttl: 63,
        payload: Vec::new(),
    }
}

/// One contract row, on a /24.
fn customer(prefix_addr: u32, cca: Cca, ask_bps: Option<u64>) -> Customer {
    Customer { prefix_addr, prefix_len: 24, cca, ask_bps }
}

/// A switch with no contract.
fn bare(id: u32, local_ports: Vec<u16>) -> OurSwitch {
    OurSwitch::new(InitInput { observe: None, harness: None, a4: None, switch_id: id, local_ports, port_capacity_bps: Vec::new(), customers: Vec::new() })
}

/// Switch `id`, with a live neighbour on each `(port, neighbour id)`: each
/// port has heard one greeting, at t = 1 ns.
fn switch_with(id: u32, links: &[(u16, u32)]) -> OurSwitch {
    let mut s = bare(id, links.iter().map(|&(p, _)| p).collect());
    for &(port, nbr) in links {
        s.on_greeting(&greeting(port, nbr, 1), &mut Vec::new());
    }
    s
}

/// Mark every port that has greeted as dead.
fn reap_all(s: &mut OurSwitch) {
    s.reap_dead_ports(TICK_NS * 1000, &mut Vec::new());
}

/// Put an advertisement from `origin` straight into the database.
fn put(s: &mut OurSwitch, origin: u32, neighbours: &[u32], prefixes: &[(u32, u8)]) {
    s.lsdb.insert(origin, Lsa { seq: 1, neighbours: neighbours.to_vec(), prefixes: prefixes.to_vec() });
}

/// The (port, up) of every link declaration in `out`, in order.
fn declarations(out: &[Action]) -> Vec<(u16, bool)> {
    out.iter()
        .filter_map(|a| match a {
            Action::DeclareLink { port, up } => Some((port.0, *up)),
            _ => None,
        })
        .collect()
}
