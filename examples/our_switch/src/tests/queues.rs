//! The customer contract becoming tables and queues.

use switch_program_sdk::*;

use super::{TICK_NS, greeting, timer};
use crate::OurSwitch;
use crate::dataplane::{CTRL_QUEUE_CAP, CUST_QUEUE_CAP, UNLIMITED_QUEUE_CAP, T_CUST, customer_queue};

fn customer(prefix_addr: u32, cca: Cca, ask_bps: Option<u64>) -> Customer {
    Customer { prefix_addr, prefix_len: 24, cca, ask_bps }
}

/// The contract becomes T_CUST: one LPM entry per customer, keyed on its
/// source prefix, sending it to queue 1 + its index. The entry id is its
/// byte-count slot, also 1 + its index.
#[test]
fn init_with_puts_each_customer_in_its_own_queue() {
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
    for (i, (e, c)) in t.initial_entries.iter().zip(&customers).enumerate() {
        assert_eq!((e.id.0, e.key, e.prefix_len), (i as u64 + 1, c.prefix_addr as u64, c.prefix_len));
        match e.action {
            TableAction::SetQueue { queue } => assert_eq!(queue.0, 1 + i as u16),
            ref other => panic!("expected SetQueue, got {other:?}"),
        }
    }
}

/// Past the fifteenth customer, everyone shares the last queue rather than
/// falling into the control queue.
#[test]
fn customers_past_the_queue_limit_share_the_last_queue() {
    assert_eq!(customer_queue(0), 1);
    assert_eq!(customer_queue(14), 15);
    assert_eq!(customer_queue(15), 15);
    assert_eq!(customer_queue(40), 15);
}

/// The first timer configures every local port, the app port included, with
/// control plus one queue per customer: the unlimited download gets the
/// deeper queue, the rate-limited customer the standard one. The second
/// timer configures nothing.
#[test]
fn the_first_timer_sets_queues_once_on_every_port() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![2_000_000, 2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, Some(4_000_000))],
    });
    let configs = |out: &[Action]| -> Vec<(u16, u8, Vec<QueueSpec>)> {
        out.iter()
            .filter_map(|a| match a {
                Action::SetQueueConfig { port, discipline, queues } => Some((port.0, *discipline, queues.clone())),
                _ => None,
            })
            .collect()
    };

    let first = configs(&me.on_timer(timer(0)));
    assert_eq!(first.iter().map(|c| c.0).collect::<Vec<_>>(), vec![0, 1, 100]);
    for (_, d, q) in &first {
        assert_eq!(*d, Discipline::Drr as u8);
        assert_eq!(q.len(), 3);
        assert_eq!((q[0].max_packets, q[0].weight), (CTRL_QUEUE_CAP, u32::MAX));
        assert_eq!((q[1].max_packets, q[1].weight), (UNLIMITED_QUEUE_CAP, 1));
        assert_eq!((q[2].max_packets, q[2].weight), (CUST_QUEUE_CAP, 1));
    }

    assert!(configs(&me.on_timer(timer(TICK_NS))).is_empty());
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
