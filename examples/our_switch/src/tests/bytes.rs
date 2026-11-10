//! The per-customer byte totals leaving on the timer and spreading by flood.

use switch_program_sdk::*;

use super::{greeting, timer};
use crate::OurSwitch;
use crate::control::TICK_NS;
use crate::dataplane::{PROTO_BYTES, T_PROTO, setup};

fn customer(prefix_addr: u32) -> Customer {
    Customer { prefix_addr, prefix_len: 24, cca: Cca::Aimd, ask_bps: None }
}

/// Switch `id` with two customers on ports 0 and 1.
fn switch(id: u32) -> OurSwitch {
    let (me, _) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: id,
        local_ports: vec![0, 1],
        port_capacity_bps: vec![1_000_000, 1_000_000],
        customers: vec![customer(0x0a00_0100), customer(0x0a00_0200)],
    });
    me
}

/// The (port, ip_src, ip_dst, ttl) of every byte report in `out`, in order.
fn reports(out: &[Action]) -> Vec<(u16, u32, u32, u8)> {
    out.iter()
        .filter_map(|a| match a {
            Action::InjectPacket { port, ip_src, ip_dst, ip_proto, ip_ttl, payload, .. }
                if *ip_proto == PROTO_BYTES =>
            {
                assert!(payload.is_empty(), "a byte report is header-only");
                Some((port.0, *ip_src, *ip_dst, *ip_ttl))
            }
            _ => None,
        })
        .collect()
}

/// A byte report about `prefix` from switch `origin`, arriving on `port`.
fn report(port: u16, origin: u32, prefix: u32, total: u32, now_ns: u64) -> PuntEvent {
    PuntEvent {
        seq: 0,
        harness_egress: None,
        arrived_ns: 0,
        now_ns,
        switch_id: 0,
        ingress_port: port,
        reason: PuntReason::Custom(PROTO_BYTES as u32),
        packet_size: 20,
        ip_src: prefix | origin,
        ip_dst: total,
        ip_proto: PROTO_BYTES,
        ip_ttl: 0,
        payload: Vec::new(),
    }
}

#[test]
fn the_due_tick_floods_one_report_per_counted_customer_on_every_port() {
    let mut me = switch(7);
    // Slot 1 (customer 0) has been read back; slot 2 never has, slot 0 is
    // the miss bucket and has no prefix.
    me.on_punt(PuntEvent { ip_ttl: 1, ip_src: 5000, ..greeting(0, 3, 1) });
    me.on_punt(PuntEvent { ip_ttl: 0, ip_src: 77, ..greeting(0, 3, 2) });

    // Ticks 1..=22 are not due for switch 7 (tick + 7 = 30 at tick 23).
    // Neighbour 3 greets each tick so port 0 is not reaped as dead.
    for t in 1..=22u64 {
        me.on_punt(greeting(0, 3, t * TICK_NS));
        let out = me.on_timer(timer(t * TICK_NS));
        assert!(reports(&out).is_empty(), "tick {t} reported early");
    }
    me.on_punt(greeting(0, 3, 23 * TICK_NS));
    let out = me.on_timer(timer(23 * TICK_NS));
    assert_eq!(reports(&out), vec![(0, 0x0a00_0107, 5000, 1), (1, 0x0a00_0107, 5000, 1)]);
    assert_eq!(me.load.reports[&(7, 0x0a00_0100)], (23 * TICK_NS, 5000));
}

#[test]
fn a_report_is_kept_and_refloods_everywhere_but_its_ingress_port() {
    let mut me = switch(1);
    let mut out = Vec::new();
    me.on_bytes_report(&report(0, 9, 0x0a00_0200, 4242, 50), &mut out);
    assert_eq!(reports(&out), vec![(1, 0x0a00_0209, 4242, 1)]);
    assert_eq!(me.load.reports[&(9, 0x0a00_0200)], (50, 4242));

    // The same report by another path, and an older one: both stop here.
    for stale in [4242, 4000] {
        let mut out = Vec::new();
        me.on_bytes_report(&report(1, 9, 0x0a00_0200, stale, 60), &mut out);
        assert!(reports(&out).is_empty());
        assert_eq!(me.load.reports[&(9, 0x0a00_0200)], (50, 4242));
    }

    // A larger total is news again.
    let mut out = Vec::new();
    me.on_bytes_report(&report(1, 9, 0x0a00_0200, 5000, 70), &mut out);
    assert_eq!(reports(&out), vec![(0, 0x0a00_0209, 5000, 1)]);
}

#[test]
fn our_own_report_come_around_a_ring_is_dropped() {
    let mut me = switch(1);
    let mut out = Vec::new();
    me.on_bytes_report(&report(0, 1, 0x0a00_0200, 4242, 50), &mut out);
    assert!(reports(&out).is_empty());
    assert!(me.load.reports.is_empty());
}

/// A report must leave the pipeline at T_PROTO: the later stages take any
/// other T_PROTO hit for a greeting and would overwrite its fields.
#[test]
fn a_report_is_punted_by_the_protocol_table() {
    let setup = setup(&[], 0, 0, 0).into_wire();
    let t = setup.tables.iter().find(|t| t.id.0 == T_PROTO).unwrap();
    let e = t.initial_entries.iter().find(|e| e.key == PROTO_BYTES as u64).unwrap();
    assert!(matches!(e.action, TableAction::Punt { reason: PuntReason::Custom(91) }));
}
