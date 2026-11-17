//! The customer contract becoming tables and queues.

use switch_program_sdk::*;

use super::{TICK_NS, customer, greeting, timer};
use crate::OurSwitch;
use crate::classes::{Q_BIG_AIMD, Q_BIG_RM, Q_SMALL_RM, big_queue_cap};
use crate::dataplane::{RM_BIT, T_CUST};

/// The SetQueueConfig actions in `out`, as (port, discipline, queues).
fn configs(out: &[Action]) -> Vec<(u16, u8, Vec<QueueSpec>)> {
    out.iter()
        .filter_map(|a| match a {
            Action::SetQueueConfig { port, discipline, queues } => Some((port.0, *discipline, queues.clone())),
            _ => None,
        })
        .collect()
}

/// The contract becomes T_CUST: one LPM entry per customer, keyed on its
/// source prefix, sending it to its class queue. Over the 2 Mbit/s port the
/// level is (2 - 0.2) / 2 = 0.9 Mbit/s, so only the 0.2 Mbit/s ask is
/// small. The entry id is the byte-count slot, 1 + the customer's index,
/// plus `RM_BIT` for a rate-matching sender.
#[test]
fn init_with_puts_each_customer_in_its_class_queue() {
    let customers = vec![
        customer(0x0a00_0500, Cca::Aimd, Some(4_000_000)),
        customer(0x0a00_0900, Cca::RateMatch, None),
        customer(0x0a00_0a00, Cca::RateMatch, Some(200_000)),
    ];
    let (me, setup) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: 3,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![10_000_000, 2_000_000, 1_000_000_000],
        customers: customers.clone(),
    });
    assert_eq!(me.load.port_capacity[&1], 2_000_000);
    assert_eq!(me.customers, customers);

    let wire = setup.into_wire();
    let t = wire.tables.iter().find(|t| t.id.0 == T_CUST).expect("T_CUST declared");
    assert!(matches!(t.kind, MatchKind::Lpm));
    assert_eq!(t.initial_entries.len(), customers.len());
    let expected = [(1, Q_BIG_AIMD), (2 + RM_BIT, Q_BIG_RM), (3 + RM_BIT, Q_SMALL_RM)];
    for ((e, c), (id, q)) in t.initial_entries.iter().zip(&customers).zip(expected) {
        assert_eq!((e.id.0, e.key, e.prefix_len), (id, c.prefix_addr as u64, c.prefix_len));
        match e.action {
            TableAction::SetQueue { queue } => assert_eq!(queue.0, q),
            ref other => panic!("expected SetQueue, got {other:?}"),
        }
    }
}

/// Sixty-four customers, the most T_CUST holds, still get the same five
/// queues on every port.
#[test]
fn a_full_contract_still_gets_five_queues_per_port() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: 1,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![10_000_000; 3],
        customers: (0..64).map(|i| customer(0x0a00_0000 | i << 8, Cca::RateMatch, None)).collect(),
    });
    let first = configs(&me.on_timer(timer(0)));
    assert_eq!(first.len(), 3);
    assert!(first.iter().all(|(_, _, q)| q.len() == 5));
}

/// The first timer configures every local port, the app port included, with
/// control, the two small classes, and the two big ones. The second
/// configures nothing.
#[test]
fn the_first_timer_sets_queues_once_on_every_port() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: 1,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![2_000_000, 2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, None)],
    });
    let first = configs(&me.on_timer(timer(0)));
    assert_eq!(first.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 1, 100]);
    for (_, d, q) in &first {
        assert_eq!(*d, Discipline::Drr as u8);
        assert_eq!(q.len(), 5);
        assert!(q[..3].iter().all(|s| s.weight == u32::MAX));
        assert!(q[3..].iter().all(|s| (s.max_packets, s.weight) == (big_queue_cap(3), 1)));
    }

    assert!(configs(&me.on_timer(timer(TICK_NS))).is_empty());
}

/// A greeting carries the slot it asked for in `ip_ttl` and the neighbour's
/// count in `ip_src`; the controller keeps the latest reading per slot. A
/// slot past the contract records nothing.
#[test]
fn a_greeting_carries_a_byte_count_into_load() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: 1,
        local_ports: vec![0, 100],
        port_capacity_bps: vec![2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, None)],
    });
    me.on_punt(PuntEvent { ip_ttl: 2, ip_src: 5000, ..greeting(0, 7, 42) });
    assert_eq!(me.load.bytes[&2], (42, 5000));

    me.on_punt(PuntEvent { ip_ttl: 3, ip_src: 9, ..greeting(0, 7, 43) });
    assert!(!me.load.bytes.contains_key(&3));
}
