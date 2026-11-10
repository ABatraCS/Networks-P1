//! The fixed queue layout, and which class each customer joins.

use switch_program_sdk::*;

use super::customer;
use crate::classes::{
    Q_BIG_AIMD, Q_BIG_RM, Q_CONTROL, Q_SMALL_AIMD, Q_SMALL_RM, big_queue_cap, class_queue, queue_specs, small_level,
    water_level,
};

const MBPS: u64 = 1_000_000;

#[test]
fn newer_sender_laws_use_rm_queues_and_green_marker() {
    use crate::dataplane::{RM_BIT, cust_entry_id};

    for cca in [Cca::Fixed, Cca::Withheld] {
        assert_eq!(class_queue(&customer(0, cca, Some(MBPS)), MBPS), Q_SMALL_RM);
        assert_eq!(class_queue(&customer(0, cca, None), MBPS), Q_BIG_RM);
        assert_eq!(cust_entry_id(0, cca), 1 + RM_BIT);
    }
}

/// The asks of the practice worlds' contracts, in file order. Steam is None.
fn ring_020() -> Vec<Option<u64>> {
    vec![Some(4_500_000), Some(600_000), None, Some(7_000_000), Some(600_000)]
}
fn grid_009() -> Vec<Option<u64>> {
    vec![Some(600_000), Some(3_500_000), None, Some(600_000)]
}
fn dumb_004() -> Vec<Option<u64>> {
    vec![Some(50_000), Some(7_000_000), None, Some(100_000), Some(3_000_000)]
}

#[test]
fn the_water_level_is_what_is_left_split_over_whoever_wants_more() {
    // 6 - 0.6 - 0.6 = 4.8, over Netflix, Steam and Amazon.
    assert_eq!(water_level(&ring_020(), 6 * MBPS), 1_600_000);
    // 2 over all four: both Fortnites want more than 0.5.
    assert_eq!(water_level(&grid_009(), 2 * MBPS), 500_000);
    // 2 - 0.05 - 0.1 = 1.85, over Amazon, Steam and Netflix.
    assert_eq!(water_level(&dumb_004(), 2 * MBPS), 616_666);
}

#[test]
fn when_every_ask_fits_the_level_is_the_whole_link() {
    assert_eq!(water_level(&[Some(MBPS), Some(2 * MBPS)], 10 * MBPS), 10 * MBPS);
    assert_eq!(water_level(&[], 10 * MBPS), 10 * MBPS);
}

/// Switch 4 of ring-020: the 6 Mbit/s link to 7 is its thinnest port.
#[test]
fn small_means_satisfied_even_if_everyone_crosses_the_thinnest_port() {
    let contract: Vec<Customer> = ring_020()
        .into_iter()
        .zip([Cca::Aimd, Cca::Aimd, Cca::RateMatch, Cca::RateMatch, Cca::Aimd])
        .map(|(ask, cca)| customer(0, cca, ask))
        .collect();
    assert_eq!(small_level(&contract, &[10 * MBPS, 6 * MBPS, 10 * MBPS]), 1_600_000);
    assert_eq!(small_level(&contract, &[]), 0);
}

#[test]
fn steam_is_big_however_high_the_level() {
    assert_eq!(class_queue(&customer(0, Cca::RateMatch, None), u64::MAX), Q_BIG_RM);
    assert_eq!(class_queue(&customer(0, Cca::Aimd, None), u64::MAX), Q_BIG_AIMD);
}

#[test]
fn an_ask_at_or_below_the_level_is_small_and_keeps_its_law() {
    let level = 600_000;
    assert_eq!(class_queue(&customer(0, Cca::Aimd, Some(600_000)), level), Q_SMALL_AIMD);
    assert_eq!(class_queue(&customer(0, Cca::RateMatch, Some(50_000)), level), Q_SMALL_RM);
    assert_eq!(class_queue(&customer(0, Cca::Aimd, Some(600_001)), level), Q_BIG_AIMD);
    assert_eq!(class_queue(&customer(0, Cca::RateMatch, Some(3_000_000)), level), Q_BIG_RM);
}

/// However many customers there are, each lands in q1..=q4, never q0, and
/// an AIMD sender never shares a queue with a rate-matching one.
#[test]
fn any_number_of_customers_fits_the_four_customer_queues_without_mixing_laws() {
    for n in [1u32, 5, 20, 64] {
        let contract: Vec<Customer> = (0..n)
            .map(|i| {
                let cca = if i % 2 == 0 { Cca::Aimd } else { Cca::RateMatch };
                let ask = if i % 3 == 0 { None } else { Some((i as u64 + 1) * 100_000) };
                customer(0x0a00_0000 | i << 8, cca, ask)
            })
            .collect();
        let asks: Vec<Option<u64>> = contract.iter().map(|c| c.ask_bps).collect();
        let level = water_level(&asks, 2 * MBPS);
        for c in &contract {
            let q = class_queue(c, level);
            assert_ne!(q, Q_CONTROL, "{n} customers: {c:?}");
            assert_eq!([Q_SMALL_AIMD, Q_BIG_AIMD].contains(&q), c.cca == Cca::Aimd, "{n} customers: {c:?} in q{q}");
        }
    }
}

/// Control and the small classes drain on every visit; the two big classes
/// split what is left evenly.
#[test]
fn every_port_gets_five_queues_with_only_the_big_ones_weighted_down() {
    for ports in 1..=7 {
        let specs = queue_specs(ports);
        assert_eq!(specs.len(), 5);
        assert!(specs[..3].iter().all(|s| (s.max_packets, s.weight) == (4, u32::MAX)));
        assert!(specs[3..].iter().all(|s| (s.max_packets, s.weight) == (big_queue_cap(ports), 1)));
    }
}

/// Two big queues on every local port, together, leave at least 10 of the
/// switch's 40 packets for the queues that drain on every visit.
#[test]
fn the_big_queues_of_up_to_seven_ports_leave_ten_packets_of_the_pool() {
    for ports in 1..=7u32 {
        assert!(2 * ports * big_queue_cap(ports as usize) <= 30, "{ports} ports");
    }
    assert_eq!([1, 2, 3, 4].map(big_queue_cap), [8, 7, 5, 3]);
}
