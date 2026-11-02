//! The customer contract becoming tables and queues.

use switch_program_sdk::*;

use super::{TICK_NS, greeting, timer};
use crate::OurSwitch;
use crate::dataplane::T_CUST;
use crate::queues::{CTRL_QUEUE_CAP, N_QUEUES, archetype_queue};

fn customer(prefix_addr: u32, cca: Cca, ask_bps: Option<u64>) -> Customer {
    Customer { prefix_addr, prefix_len: 24, cca, ask_bps }
}

/// The law picks the column, the ask the row. 1 Mbit/s is the first rated ask.
#[test]
fn archetype_is_law_by_size() {
    let q = |cca, ask| archetype_queue(&customer(0x0a00_0100, cca, ask));
    assert_eq!(q(Cca::Aimd, Some(500_000)), 1);
    assert_eq!(q(Cca::RateMatch, Some(999_999)), 2);
    assert_eq!(q(Cca::Aimd, Some(1_000_000)), 3);
    assert_eq!(q(Cca::RateMatch, Some(4_000_000)), 4);
    assert_eq!(q(Cca::Aimd, None), 5);
    assert_eq!(q(Cca::RateMatch, None), 6);
}

/// The contract becomes T_CUST: one LPM entry per customer, keyed on its
/// source prefix, sending it to its archetype queue. The entry id is its
/// byte-count slot, 1 + its index.
#[test]
fn init_with_sends_each_customer_to_its_archetype_queue() {
    let customers = vec![
        customer(0x0a00_0500, Cca::Aimd, Some(4_000_000)),
        customer(0x0a00_0900, Cca::RateMatch, None),
        customer(0x0a00_0a00, Cca::RateMatch, Some(200_000)),
    ];
    let (me, setup) = OurSwitch::init_with(InitInput {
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
    let want = [3, 6, 2]; // (Aimd 4M), (RM None), (RM 200k)
    for (i, (e, c)) in t.initial_entries.iter().zip(&customers).enumerate() {
        assert_eq!((e.id.0, e.key, e.prefix_len), (i as u64 + 1, c.prefix_addr as u64, c.prefix_len));
        match e.action {
            TableAction::SetQueue { queue } => assert_eq!(queue.0, want[i]),
            ref other => panic!("expected SetQueue, got {other:?}"),
        }
    }
}

/// Until part 2: each queue holds its members' D21 depths (4, or 8 if
/// unlimited), and its weight is its member count. Empty queues get 1/1.
/// The second timer configures nothing.
#[test]
fn the_first_timer_sets_seven_queues_once_on_every_port() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![2_000_000, 2_000_000, 1_000_000_000],
        customers: vec![
            customer(0x0a00_0100, Cca::Aimd, None),
            customer(0x0a00_0200, Cca::RateMatch, Some(4_000_000)),
            customer(0x0a00_0300, Cca::Aimd, Some(6_000_000)),
            customer(0x0a00_0400, Cca::Aimd, Some(7_000_000)),
        ],
    });
    let first = configs(&me.on_timer(timer(0)));
    assert_eq!(first.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 1, 100]);
    for (_, d, q) in &first {
        assert_eq!(*d, Discipline::Drr as u8);
        let shape: Vec<(u32, u32)> = q.iter().map(|s| (s.max_packets, s.weight)).collect();
        assert_eq!(shape, vec![(CTRL_QUEUE_CAP, u32::MAX), (1, 1), (1, 1), (8, 2), (4, 1), (8, 1), (1, 1)]);
    }

    assert!(configs(&me.on_timer(timer(TICK_NS))).is_empty());
}

/// G1: forty customers still get seven queues, and nobody lands in q0.
#[test]
fn forty_customers_still_get_seven_queues() {
    let kinds = [
        (Cca::Aimd, Some(500_000)),
        (Cca::RateMatch, Some(999_999)),
        (Cca::Aimd, Some(1_000_000)),
        (Cca::RateMatch, Some(4_000_000)),
        (Cca::Aimd, None),
        (Cca::RateMatch, None),
    ];
    let customers: Vec<Customer> =
        (0..40u32).map(|k| customer(0x0a00_0000 | (k + 1) << 8, kinds[k as usize % 6].0, kinds[k as usize % 6].1)).collect();
    let (mut me, setup) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 100],
        port_capacity_bps: vec![10_000_000, 1_000_000_000],
        customers,
    });
    let first = configs(&me.on_timer(timer(0)));
    assert_eq!(first.len(), 2);
    assert!(first.iter().all(|(_, _, q)| q.len() == N_QUEUES));

    let wire = setup.into_wire();
    let t = wire.tables.iter().find(|t| t.id.0 == T_CUST).expect("T_CUST declared");
    for e in &t.initial_entries {
        match e.action {
            TableAction::SetQueue { queue } => assert!((1..=6).contains(&queue.0)),
            ref other => panic!("expected SetQueue, got {other:?}"),
        }
    }
}

/// Every port's `SetQueueConfig` in `out`, in order.
fn configs(out: &[Action]) -> Vec<(u16, u8, Vec<QueueSpec>)> {
    out.iter()
        .filter_map(|a| match a {
            Action::SetQueueConfig { port, discipline, queues } => Some((port.0, *discipline, queues.clone())),
            _ => None,
        })
        .collect()
}

/// A greeting carries the slot it asked for in `ip_dst` and the neighbour's
/// count in `ip_src`; the controller keeps the latest reading per slot. A
/// slot past the contract records nothing.
#[test]
fn a_greeting_carries_a_byte_count_into_load() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 100],
        port_capacity_bps: vec![2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, Some(4_000_000))],
    });
    me.on_punt(PuntEvent { ip_dst: 2, ip_src: 5000, ..greeting(0, 7, 42) });
    assert_eq!(me.load.bytes[&2], (42, 5000));

    me.on_punt(PuntEvent { ip_dst: 3, ip_src: 9, ..greeting(0, 7, 43) });
    assert!(!me.load.bytes.contains_key(&3));
}
