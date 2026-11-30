//! One-way backup transit: jknetwork (party 0) buys backup from JalebiStreet (party 1)
//! between jknetwork's two towns. Replaces #713.
//!
//! #713 counted every packet that crossed jknetwork -> JalebiStreet and came
//! straight back (`returned`) as backup carriage. In Round 4 our crossing
//! failed and our own packets bounced between the two ASes; the meter counted
//! each bounce as returned, and #713 refunded the lost ones: we paid $37.44.
//!
//! This version counts an epoch's returned traffic only when backup carriage
//! is physically what it can be:
//! - jknetwork's crossing was down during that epoch (otherwise its towns are
//!   joined and it has nothing to send around), and
//! - JalebiStreet's crossing was up for the whole epoch (the backup path runs
//!   across it; when it is down, returned traffic is a loop, not carriage).
//!
//! In counted epochs, per class (1 Web, 2 Video, 3 Calls, 4 Trading):
//! - jknetwork pays the class price per returned Mb that arrived on time;
//! - the price of each returned Mb that was late or lost comes off that
//!   (Web, Video and Calls; not Trading).
//!
//! The round's total never goes below zero: a refund only reduces what
//! jknetwork pays, so JalebiStreet never pays jknetwork under this file.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW, A4_OUT_CROSSING};

const PRICES: [(u8, &str); 4] = [(1, "price_web"), (2, "price_video"), (3, "price_calls"), (4, "price_trading")];
const TRADING: u8 = 4;

/// Whether AS `as_id`'s crossing was down at any moment in `[start, end)` ms.
fn crossing_down(input: &SettleInput2W, as_id: u32, start: u64, end: u64) -> bool {
    input
        .outages
        .iter()
        .any(|o| o.as_id == as_id && o.what == A4_OUT_CROSSING && o.start_ms < end && o.end_ms > start)
}

fn counted(input: &SettleInput2W, epoch: u32) -> bool {
    let start = epoch as u64 * input.epoch_ms;
    let end = start + input.epoch_ms;
    crossing_down(input, input.as_id(0), start, end) && !crossing_down(input, input.as_id(1), start, end)
}

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (buyer, seller) = (input.as_id(0), input.as_id(1));
    let mut owed = 0i64;
    for r in input.readings.iter().filter(|r| r.from == buyer && r.to == seller && counted(input, r.epoch)) {
        if let Some((_, name)) = PRICES.iter().find(|(c, _)| *c == r.class) {
            let price = input.term(name);
            let failed = r.returned.saturating_sub(r.returned_on_time);
            let refunded = if r.class == TRADING { 0 } else { failed };
            owed += wire::per_mb(price, r.returned_on_time) - wire::per_mb(price, refunded);
        }
    }
    let mut out = input.out();
    out.pay(0, 1, owed.max(0));
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["jknetwork", "JalebiStreet"],
    links: [("jknetwork", "JalebiStreet", "backup")],
    cap: 100,
    rounds: 1,
    terms: [
        ("price_web", "$/Mb", 0.80), ("price_video", "$/Mb", 0.80),
        ("price_calls", "$/Mb", 20.00), ("price_trading", "$/Mb", 5.00),
    ],
    reads: [
        "jknetwork buys backup transit from JalebiStreet, between jknetwork's own two towns. Replaces #713.",
        "No standby fee: jknetwork pays only in a round JalebiStreet actually carries its traffic.",
        "Carriage counts only in a meter epoch when jknetwork's crossing was down and JalebiStreet's crossing was up the whole epoch. Packets bouncing between us while our own crossing is down are a loop, not backup, and are not counted.",
        "In those epochs jknetwork pays per Mb JalebiStreet carried between its towns that arrived on time: Web $0.80, Video $0.80, Calls $20, Trading $5.",
        "Each such Mb that arrived late or was lost takes the same price off that payment (Web, Video and Calls; not Trading). The total never goes below $0.",
        "jknetwork pays at most $100 in a round. 1 round, then renews unless either side declines.",
    ],
}

#[cfg(test)]
mod tests {
    use super::*;
    use switch_program_sdk::wire::{OutageW, ReadingW};

    const JK: u32 = 15;
    const JAL: u32 = 13;
    const DOLLAR: f64 = 1e6;

    fn reading(epoch: u32, class: u8, returned: u64, returned_on_time: u64) -> ReadingW {
        ReadingW { from: JK, to: JAL, epoch, class, bytes: returned, returned, returned_on_time, ..Default::default() }
    }

    fn crossing(as_id: u32, start_ms: u64, end_ms: u64) -> OutageW {
        OutageW { as_id, what: A4_OUT_CROSSING, start_ms, end_ms }
    }

    fn input(readings: Vec<ReadingW>, outages: Vec<OutageW>) -> SettleInput2W {
        let terms = [("price_web", 0.80), ("price_video", 0.80), ("price_calls", 20.0), ("price_trading", 5.0)];
        SettleInput2W {
            parties: vec![JK, JAL],
            links: vec![(0, 1, wire::A4_LINK_BACKUP)],
            terms: terms.iter().map(|(k, v)| (k.to_string(), (v * DOLLAR).round() as i64)).collect(),
            epoch_ms: 5000,
            round_ms: 10_000,
            readings,
            outages,
            ..Default::default()
        }
    }

    /// What jknetwork pays, in dollars.
    fn paid(i: &SettleInput2W) -> f64 {
        settle(i).pay[0] as f64 / DOLLAR
    }

    /// Round 4's actual 15 -> 13 readings (runs/readings-w3-r4.csv, epoch 0),
    /// with the only failure that round: our crossing, 1.70-3.05 s.
    fn round4() -> Vec<ReadingW> {
        vec![reading(0, 1, 930_000, 40_000), reading(0, 2, 2_300_000, 150_000),
             reading(0, 3, 160_000, 20_000), reading(0, 4, 40_000, 0)]
    }

    #[test]
    fn round_4_loop_costs_nothing() {
        assert_eq!(paid(&input(round4(), vec![crossing(JAL, 1700, 3050)])), 0.0);
    }

    #[test]
    fn round_4_readings_during_their_failure_and_our_crossing_up_are_counted_and_clamped() {
        // Same readings, but as if jknetwork's crossing had failed instead:
        // on time 4.42 - refund 41.86 < 0, so the clamp makes it $0, not -$37.44.
        assert_eq!(paid(&input(round4(), vec![crossing(JK, 1700, 3050)])), 0.0);
    }

    #[test]
    fn good_carriage_is_paid_and_refund_only_reduces_it() {
        // 10 Mb Web returned, 9 on time, 1 lost: 9 x 0.80 - 1 x 0.80 = 6.40.
        let r = vec![reading(1, 1, 1_250_000, 1_125_000)];
        assert!((paid(&input(r, vec![crossing(JK, 6000, 8000)])) - 6.40).abs() < 1e-9);
    }

    #[test]
    fn only_epochs_with_their_crossing_down_count() {
        let r = vec![reading(0, 1, 1_250_000, 1_250_000), reading(1, 1, 1_250_000, 1_250_000)];
        assert!((paid(&input(r, vec![crossing(JK, 6000, 8000)])) - 8.0).abs() < 1e-9);
    }

    #[test]
    fn both_crossings_down_in_one_epoch_counts_nothing() {
        let r = vec![reading(0, 1, 1_250_000, 1_250_000)];
        assert_eq!(paid(&input(r, vec![crossing(JK, 1000, 2000), crossing(JAL, 3000, 4000)])), 0.0);
    }

    #[test]
    fn traffic_the_other_way_is_ignored() {
        let mut r = reading(0, 1, 1_250_000, 0);
        (r.from, r.to) = (JAL, JK);
        assert_eq!(paid(&input(vec![r], vec![crossing(JK, 1000, 2000)])), 0.0);
    }
}
