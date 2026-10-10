//! The customer contract becoming tables and queues.

use switch_program_sdk::*;

use super::{TICK_NS, greeting, timer};
use crate::OurSwitch;
use crate::dataplane::{
    CTRL_QUEUE_CAP, CUST_PORT_BUDGET, CUST_QUEUE_CAP, FIXED_CUST_CAP, Load, RATE_WINDOW_NS, RERANK_TICKS, T_CUST,
    customer_queue, rank,
};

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
/// control plus one queue per customer. The second configures nothing.
#[test]
fn the_first_timer_sets_queues_once_on_every_port() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 1, 100],
        port_capacity_bps: vec![2_000_000, 2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, None)],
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
        assert!(q[1..].iter().all(|s| s.max_packets == CUST_QUEUE_CAP && s.weight == 1));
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
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, None)],
    });
    me.on_punt(PuntEvent { ip_dst: 2, ip_src: 5000, ..greeting(0, 7, 42) });
    assert_eq!(me.load.bytes[&2].back(), Some(&(42, 5000)));
    assert_eq!(me.load.latest_bytes(2), Some(5000));

    me.on_punt(PuntEvent { ip_dst: 3, ip_src: 9, ..greeting(0, 7, 43) });
    assert!(!me.load.bytes.contains_key(&3));
}

/// A slot's rate is the bytes between its oldest and newest readings over
/// the time between them, and the history keeps one reading at least a
/// window old once there is that much.
#[test]
fn the_rate_is_taken_over_a_window_of_readings() {
    let mut load = Load::default();
    assert_eq!(load.rate_bps(1), None);
    load.record_bytes(1, 0, 0);
    assert_eq!(load.rate_bps(1), None);
    // Two readings at the same instant say nothing about rate.
    load.record_bytes(1, 0, 10);
    assert_eq!(load.rate_bps(1), None);

    // 1000 bytes every 100 ms is 80 kbit/s, whatever the window.
    let mut load = Load::default();
    for k in 0..=30u64 {
        load.record_bytes(1, k * 100_000_000, (k * 1000) as u32);
    }
    assert_eq!(load.rate_bps(1), Some(80_000));
    let q = &load.bytes[&1];
    let span = q.back().unwrap().0 - q.front().unwrap().0;
    assert_eq!(span, RATE_WINDOW_NS);

    // A total that wrapped past u32::MAX still gives the right delta.
    let mut load = Load::default();
    load.record_bytes(2, 0, u32::MAX - 99);
    load.record_bytes(2, 1_000_000_000, 900);
    assert_eq!(load.rate_bps(2), Some(8_000));
}

/// Lightest first, ties to the lower contract index; caps by rate share.
#[test]
fn rank_orders_customers_by_rate_and_splits_the_budget() {
    let r = rank(&[300, 100, 300, 0]);
    // Order: 3 (0), 1 (100), 0 (300, lower index), 2 (300).
    assert_eq!(r.queue_of, vec![3, 2, 4, 1]);
    assert_eq!(r.caps[0], CTRL_QUEUE_CAP);
    assert_eq!(r.caps.len(), 5);
    let cust = &r.caps[1..];
    assert!(cust.iter().all(|&c| c >= 1));
    assert!(cust.iter().sum::<u32>() <= CUST_PORT_BUDGET);
    if FIXED_CUST_CAP.is_none() {
        // 20 x (0, 100, 300, 300) / 700 = 0 -> 1, 2.86 -> 3, 8.57 -> 9, 9.
        // 22 is over the budget, so the first of the largest gives way.
        assert_eq!(cust, &[1, 3, 8, 8][..]);
    }
}

#[test]
fn rank_edge_cases() {
    if let Some(cap) = FIXED_CUST_CAP {
        assert_eq!(rank(&[5, 1]).caps, vec![CTRL_QUEUE_CAP, cap, cap]);
        return;
    }
    // One customer gets the whole budget.
    assert_eq!(rank(&[123]), crate::dataplane::Ranking { queue_of: vec![1], caps: vec![CTRL_QUEUE_CAP, 20] });
    // Nothing measured: an even split, in contract order.
    let r = rank(&[0, 0, 0]);
    assert_eq!(r.queue_of, vec![1, 2, 3]);
    assert_eq!(r.caps, vec![CTRL_QUEUE_CAP, 6, 6, 6]);
    // One giant and a crowd: the giant is capped so everyone keeps 1.
    let r = rank(&[1_000_000_000, 1, 1, 1, 1]);
    assert_eq!(r.caps, vec![CTRL_QUEUE_CAP, 1, 1, 1, 1, 16]);
    // Twenty customers: ranks past 14 share queue 15, never queue 0, and
    // the caps still fit the budget with at least 1 each.
    let rates: Vec<u64> = (0..20).map(|i| 1000 * (20 - i)).collect();
    let r = rank(&rates);
    assert_eq!(r.caps.len(), 16);
    assert!(r.queue_of.iter().all(|&q| (1..=15).contains(&q)));
    assert_eq!(r.queue_of[19], 1);
    assert_eq!(r.queue_of[0], 15);
    assert!(r.caps[1..].iter().all(|&c| c >= 1));
    assert!(r.caps[1..].iter().sum::<u32>() <= CUST_PORT_BUDGET);
    assert_eq!(rank(&[]).caps, vec![CTRL_QUEUE_CAP]);
}

/// Two customers on a switch with one neighbour (port 0) and the app port.
fn ranked_switch() -> OurSwitch {
    let (me, _) = OurSwitch::init_with(InitInput {
        switch_id: 1,
        local_ports: vec![0, 100],
        port_capacity_bps: vec![2_000_000, 1_000_000_000],
        customers: vec![customer(0x0a00_0100, Cca::Aimd, None), customer(0x0a00_0200, Cca::RateMatch, None)],
    });
    me
}

/// Tick `k` at `k` x 100 ms: neighbour 7 reads back both slots, customer 0
/// having sent 10 kB per tick and customer 1 1 kB, then the timer runs.
fn ranked_tick(me: &mut OurSwitch, k: u64) -> Vec<Action> {
    let now = k * 100_000_000;
    me.on_punt(PuntEvent { ip_dst: 1, ip_src: (k * 10_000) as u32, ..greeting(0, 7, now) });
    me.on_punt(PuntEvent { ip_dst: 2, ip_src: (k * 1_000) as u32, ..greeting(0, 7, now) });
    me.on_timer(timer(now))
}

/// The T_CUST deletes and installs in `out`, as (entry id, Some(queue)) for
/// an install and (entry id, None) for a delete, in order.
fn cust_moves(out: &[Action]) -> Vec<(u64, Option<u16>)> {
    out.iter()
        .filter_map(|a| match a {
            Action::DeleteTableEntry { table_id, entry_id } if table_id.0 == T_CUST => Some((entry_id.0, None)),
            Action::InstallTableEntry { table_id, entry } if table_id.0 == T_CUST => match entry.action {
                TableAction::SetQueue { queue } => Some((entry.id.0, Some(queue.0))),
                ref other => panic!("T_CUST install with {other:?}"),
            },
            _ => None,
        })
        .collect()
}

fn queue_configs(out: &[Action]) -> Vec<(u16, u8, Vec<u32>)> {
    out.iter()
        .filter_map(|a| match a {
            Action::SetQueueConfig { port, discipline, queues } => {
                Some((port.0, *discipline, queues.iter().map(|q| q.max_packets).collect()))
            }
            _ => None,
        })
        .collect()
}

/// The first due tick with two readings per slot ranks the light customer
/// into queue 1 and the heavy one into queue 2, flips every port to strict
/// priority with caps by rate, and nothing moves again while rates hold.
#[test]
fn the_first_ranking_moves_customers_and_flips_to_strict_priority() {
    let mut me = ranked_switch();
    for k in 1..RERANK_TICKS as u64 {
        let out = ranked_tick(&mut me, k);
        assert!(cust_moves(&out).is_empty(), "tick {k} moved a customer");
        assert!(queue_configs(&out).iter().all(|c| c.1 == Discipline::Drr as u8));
    }
    assert_eq!(me.tick, RERANK_TICKS - 1);

    let out = ranked_tick(&mut me, RERANK_TICKS as u64);
    assert_eq!(cust_moves(&out), vec![(1, None), (1, Some(2)), (2, None), (2, Some(1))]);
    // 80 and 800 kbit/s: 20 x 80/880 = 1.8 -> 2 for queue 1, 18.2 -> 18.
    let caps = match FIXED_CUST_CAP {
        None => vec![CTRL_QUEUE_CAP, 2, 18],
        Some(c) => vec![CTRL_QUEUE_CAP, c, c],
    };
    let sp = Discipline::StrictPriority as u8;
    assert_eq!(queue_configs(&out), vec![(0, sp, caps.clone()), (100, sp, caps)]);

    for k in RERANK_TICKS as u64 + 1..=4 * RERANK_TICKS as u64 {
        let out = ranked_tick(&mut me, k);
        assert!(cust_moves(&out).is_empty(), "tick {k} moved a customer");
        assert!(queue_configs(&out).is_empty(), "tick {k} reconfigured queues");
    }
}

/// A due tick that also floods an advertisement leaves the re-rank to the
/// next due tick.
#[test]
fn a_rerank_waits_out_a_tick_with_a_flood() {
    let mut me = ranked_switch();
    for k in 1..RERANK_TICKS as u64 {
        ranked_tick(&mut me, k);
    }
    // A new neighbour on the app port: news, so this tick originates.
    let k = RERANK_TICKS as u64;
    me.on_punt(greeting(100, 8, k * 100_000_000));
    let out = ranked_tick(&mut me, k);
    assert!(out.iter().any(|a| matches!(a, Action::InjectPacket { ip_proto: 90, .. })), "no origination");
    assert!(cust_moves(&out).is_empty());
    assert!(queue_configs(&out).is_empty());

    for k in k + 1..2 * RERANK_TICKS as u64 {
        me.on_punt(greeting(100, 8, k * 100_000_000));
        assert!(cust_moves(&ranked_tick(&mut me, k)).is_empty());
    }
    let k = 2 * RERANK_TICKS as u64;
    me.on_punt(greeting(100, 8, k * 100_000_000));
    let out = ranked_tick(&mut me, k);
    assert_eq!(cust_moves(&out).len(), 4);
    assert_eq!(queue_configs(&out).len(), 2);
}
