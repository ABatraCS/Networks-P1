//! # egg24_asym_delay — link 1-2's two directions differ in delay
//!
//! Our own name for an egg seen in truth run 1: keepalives from S2 reach
//! S1 in 30.05 ms all run, and from S1 reach S2 in 2.05 ms, while every
//! other link reads 0.55 ms. The near misses we test against: a slight
//! difference on 1-2 (1.5 ms against 0.5), the same big difference on
//! another link, 1-2 slow both ways, and 1-2 full in one direction, whose
//! queue holds that direction's keepalives back.
//!
//! **What is measured.** Each window, S1 and S2 log the keepalives they
//! heard from each other: how many, and their 1st, 50th and 99th
//! percentile one-way delay. With ten a window, the 1st percentile is
//! the fastest of the ten, the link's own delay with little queueing on
//! top. Each also logs the bytes in on every switch port each second
//! (LINKS) and its ports' speeds once (CAPACITY). Only the `delay` build of
//! `our_logger` is this small: S1 logs, and only S1 and S2 send.
//!
//! **The rule.** A window counts when both directions heard a keepalive
//! and both carried under `CALM_PCT` of the link's speed: on a fuller
//! link a queue can hold every keepalive back, and its p1 is then the
//! queue's delay, not the link's. Over the windows that count, the median
//! p1 of each direction is its delay. The egg is the slower direction
//! more than `SLOW_RATIO` times the faster and at least `MIN_GAP_US`
//! slower, over at least `MIN_WINDOWS` windows.
//!
//! Real-network analogue: one-way delay probes (OWAMP, RFC 4656) between
//! PTP-synced routers, read against interface utilisation (SNMP ifInOctets
//! over ifSpeed), as TWAMP-based SLA monitors do to tell a slow path from
//! a busy one.

use log_views::{Record, capacity, latency, load};
use std::collections::BTreeMap;

const S1: u8 = 1;
const S2: u8 = 2;
/// The slower direction is more than this many times the faster [user].
const SLOW_RATIO: u32 = 3;
/// ... and at least this much slower: 5 ms [user]. The egg seen is 28 ms;
/// the slight near miss we test, 1 ms.
const MIN_GAP_US: u32 = 5_000;
/// A window counts only below this load, in percent of the link's speed
/// [user: "at low load factor"; 80 is claude's]. A queue that holds every
/// keepalive back forms only near 100%: at 59% (asym12 world 4, load 1.5)
/// p1 is still the link's 30.05 ms, and a full link reads 99.9%.
const CALM_PCT: u64 = 80;
/// Fewer windows than this that count is too little to say yes on.
const MIN_WINDOWS: usize = 3;

/// One direction of 1-2, as measured at its receiving end: window end ->
/// (p1 delay in us, whether the port took in under CALM_PCT of its speed
/// in that window's second).
fn direction(records: &[Record], to: u8, from: u8, kbps: Option<u32>) -> BTreeMap<u16, (u32, bool)> {
    let load = load::per_port(records);
    let Some(rows) = latency::per_link(records).remove(&(to, from)) else { return BTreeMap::new() };
    rows.into_iter()
        .filter(|(_, p)| p.count > 0)
        .map(|(end_s, p)| {
            // LINKS is labelled with the second it covers, a window with
            // the second it ends.
            let bytes = end_s.checked_sub(1).and_then(|sec| load.get(&(to, p.port))?.get(&sec).copied());
            // A lost LINKS second, or no speed, is not known to be calm.
            let calm = bytes.zip(kbps).is_some_and(|(b, k)| u64::from(b) * 8 * 100 < u64::from(k) * 1_000 * CALM_PCT);
            (end_s, (p.p1, calm))
        })
        .collect()
}

/// The speed of link 1-2: either end's CAPACITY for its port facing the
/// other, so one lost report does not lose it. A link runs at one speed.
fn link_kbps(records: &[Record]) -> Option<u32> {
    capacity::ports(records)
        .into_iter()
        .find(|&((switch, _), (faces, _))| (switch, faces) == (S1, Some(S2)) || (switch, faces) == (S2, Some(S1)))
        .map(|(_, (_, kbps))| kbps)
}

fn median(mut v: Vec<u32>) -> u32 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let kbps = link_kbps(&records);
    let to_s1 = direction(&records, S1, S2, kbps);
    let to_s2 = direction(&records, S2, S1, kbps);
    let (a, b): (Vec<u32>, Vec<u32>) = to_s1
        .iter()
        .filter_map(|(end, &(p1, calm))| {
            let &(q1, calm_too) = to_s2.get(end)?;
            (calm && calm_too).then_some((p1, q1))
        })
        .unzip();
    if a.len() < MIN_WINDOWS {
        return false;
    }
    let (a, b) = (median(a), median(b));
    let (slow, fast) = (a.max(b), a.min(b));
    slow > fast.saturating_mul(SLOW_RATIO) && slow - fast >= MIN_GAP_US
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::PortLatency;

    const LAST_S: u16 = 39;
    /// 10 Mbit/s, the speed of every grid link seen so far.
    const KBPS: u32 = 10_000;
    /// S1's port toward S2, and S2's toward S1.
    const S1_PORT: u16 = 1;
    const S2_PORT: u16 = 0;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One port's window, every keepalive at `p1_us` and a little over.
    fn heard(port: u16, neighbour: u8, p1_us: u32) -> PortLatency {
        PortLatency { port, neighbour, count: 10, p1: p1_us, p50: p1_us + 20, p99: p1_us + 50 }
    }

    /// LATENCY at both ends every window: 2->1 at `to_s1_us`, 1->2 at
    /// `to_s2_us`. Each also hears a third neighbour, at the default delay.
    fn delays(to_s1_us: impl Fn(u16) -> u32, to_s2_us: impl Fn(u16) -> u32) -> Vec<Record> {
        (1..=LAST_S)
            .flat_map(|end_s| {
                [
                    Record::Latency { switch: S1, end_s, ports: vec![heard(0, 0, 550), heard(S1_PORT, S2, to_s1_us(end_s))] },
                    Record::Latency { switch: S2, end_s, ports: vec![heard(S2_PORT, S1, to_s2_us(end_s)), heard(1, 3, 550)] },
                ]
            })
            .collect()
    }

    /// LINKS at both ends every second: `to_s1` and `to_s2` bytes in from
    /// the other end.
    fn loads(to_s1: impl Fn(u16) -> u32, to_s2: impl Fn(u16) -> u32) -> Vec<Record> {
        (0..LAST_S)
            .flat_map(|sec| {
                [
                    Record::Links { switch: S1, sec, ports: vec![(0, 1_000), (S1_PORT, to_s1(sec))] },
                    Record::Links { switch: S2, sec, ports: vec![(S2_PORT, to_s2(sec)), (1, 1_000)] },
                ]
            })
            .collect()
    }

    fn capacities() -> Vec<Record> {
        vec![
            Record::Capacity { switch: S1, ports: vec![(0, KBPS), (S1_PORT, KBPS), (100, 1_000_000)] },
            Record::Capacity { switch: S2, ports: vec![(S2_PORT, KBPS), (1, KBPS)] },
        ]
    }

    /// Idle: keepalives only, 640 B a second.
    fn idle(_: u16) -> u32 {
        640
    }

    /// 9.8 Mbit/s in a second: a full link.
    fn full(_: u16) -> u32 {
        1_225_000
    }

    fn run(to_s1_us: u32, to_s2_us: u32) -> Vec<Record> {
        [capacities(), delays(|_| to_s1_us, |_| to_s2_us), loads(idle, idle)].concat()
    }

    #[test]
    fn s2_to_s1_at_30_ms_and_back_at_2_is_the_egg() {
        // As truth run 1 measured it.
        assert!(detect(&log(&run(30_050, 2_050))));
    }

    #[test]
    fn the_slow_direction_may_be_either() {
        assert!(detect(&log(&run(2_050, 30_050))));
    }

    #[test]
    fn eight_ms_against_half_a_ms_is_the_egg() {
        assert!(detect(&log(&run(8_050, 550))));
    }

    #[test]
    fn no_difference_is_not_the_egg() {
        assert!(!detect(&log(&run(550, 550))));
    }

    #[test]
    fn a_slight_difference_is_not_the_egg() {
        // 3x but 1 ms apart; and 2.6 against 2.0 ms.
        assert!(!detect(&log(&run(1_550, 550))));
        assert!(!detect(&log(&run(2_050, 2_650))));
    }

    #[test]
    fn a_big_gap_under_the_ratio_is_not_the_egg() {
        // 6 ms apart but only 1.5x: a slow link, a little slower one way.
        assert!(!detect(&log(&run(18_000, 12_000))));
    }

    #[test]
    fn slow_both_ways_is_not_the_egg() {
        assert!(!detect(&log(&run(30_050, 30_050))));
    }

    #[test]
    fn the_difference_on_another_link_is_not_the_egg() {
        // S1 hears S0 at 30 ms, S0 hears S1 normally: not link 1-2.
        let mut records = run(550, 550);
        for r in &mut records {
            if let Record::Latency { switch: S1, ports, .. } = r {
                ports[0].p1 = 30_050;
            }
        }
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_full_direction_queueing_its_keepalives_is_not_the_egg() {
        // 2->1 full all run: its keepalives wait ~32 ms behind a 40 KB queue.
        let records = [capacities(), delays(|_| 32_000, |_| 550), loads(full, idle)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn the_egg_shows_through_busy_seconds_once_they_are_left_out() {
        // 2->1 full for 20 s of the run, its delay then the queue's.
        let busy = |s: u16| (10..30).contains(&s);
        let to_s1 = |end_s: u16| if busy(end_s - 1) { 32_000 } else { 30_050 };
        let records = [capacities(), delays(to_s1, |_| 2_050), loads(|s| if busy(s) { full(s) } else { idle(s) }, idle)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_full_direction_in_most_seconds_does_not_make_the_egg() {
        // Queueing makes the gap in busy seconds only; the calm ones are even.
        let busy = |s: u16| s % 4 != 0;
        let to_s1 = |end_s: u16| if busy(end_s - 1) { 32_000 } else { 550 };
        let records = [capacities(), delays(to_s1, |_| 550), loads(|s| if busy(s) { full(s) } else { idle(s) }, idle)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn one_ends_capacity_is_enough() {
        let mut records = run(30_050, 2_050);
        records.retain(|r| !matches!(r, Record::Capacity { switch: S2, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn without_load_or_capacity_nothing_is_known_calm() {
        let mut no_links = run(30_050, 2_050);
        no_links.retain(|r| !matches!(r, Record::Links { .. }));
        let mut no_capacity = run(30_050, 2_050);
        no_capacity.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert!(!detect(&log(&no_links)));
        assert!(!detect(&log(&no_capacity)));
    }

    #[test]
    fn windows_heard_at_one_end_only_do_not_count() {
        // S2's LATENCY lost after the first two windows.
        let mut records = run(30_050, 2_050);
        records.retain(|r| !matches!(r, Record::Latency { switch: S2, end_s: 3.., .. }));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn half_the_windows_are_plenty() {
        // The log kept only even windows.
        let mut records = run(30_050, 2_050);
        records.retain(|r| !matches!(r, Record::Latency { end_s, .. } if end_s % 2 == 1));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_silent_window_does_not_count_as_fast() {
        // 1->2 heard nothing in most windows (count 0, delays 0).
        let mut records = run(30_050, 2_050);
        for r in &mut records {
            if let Record::Latency { switch: S2, end_s, ports } = r {
                if *end_s > 5 {
                    ports[0] = PortLatency { count: 0, p1: 0, p50: 0, p99: 0, ..ports[0] };
                }
            }
        }
        assert!(detect(&log(&records)));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
