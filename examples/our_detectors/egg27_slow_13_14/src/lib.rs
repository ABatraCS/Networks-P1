//! # egg27_slow_13_14 — link 13-14 is slow both ways
//!
//! Our own name for an egg seen in truth run 1: keepalives on link 13-14
//! take 25.05 ms in both directions, in every logged window, while every
//! other link reads 0.55 ms (but 1-2, egg 14's one-way 2 / 30 ms). The
//! link carried 0.42 Mbit/s one way and nothing the other, so the 25 ms
//! is not a queue. The near misses we test against: 13-14 slow one way
//! only, 13-14 slightly slow (2-3 ms), 25 ms both ways on another link,
//! 13-14 queue-delayed by load with no delay planted, and 13-14 down.
//!
//! **What is measured.** Each window, S13 and S14 log the keepalives they
//! heard from each neighbour: how many, and their 1st, 50th and 99th
//! percentile one-way delay. With ten a window, the 1st percentile is
//! the fastest of the ten, the link's own delay with little queueing on
//! top. Each also logs the bytes in on every switch port each second
//! (LINKS) and its ports' speeds once (CAPACITY). Only the `delay1314`
//! build of `our_logger` is this small: S14 logs, and only S13 and S14
//! send.
//!
//! **The rule.** As egg 24's: a window counts when both directions of
//! 13-14 heard a keepalive and both carried under `CALM_PCT` of the
//! link's speed, and each direction's delay is its median p1 over the
//! windows that count (at least `MIN_WINDOWS`). The egg is both
//! directions at least `MIN_SLOW_US`, and the slower at most `SYM_RATIO`
//! times the faster.
//!
//! Choices, each marked [user] (asked for) or [claude] (picked here):
//! - [claude] Rows are picked by (measuring switch, sending neighbour),
//!   13<-14 and 14<-13, never by switch alone: S13's rows from S8 and
//!   S12 are in the same log, and a slow S8-S13 must read false.
//! - [user] Calm windows only, both directions under ~80% of capacity;
//!   [claude] `CALM_PCT` = 80, as egg 24: at 80% and over, a queue can
//!   hold every keepalive back, so p1 is then the queue's delay (a full
//!   10 Mbit/s link with a 40 KB queue reads ~32 ms, like the egg).
//! - [user] A floor of ~5 ms over the 0.55 ms base; [claude]
//!   `MIN_SLOW_US`, see its doc for where it sits between worlds.
//! - [user] Slow/fast under ~2-3x, so it is not the one-way shape;
//!   [claude] `SYM_RATIO`, see its doc. Egg 24 says yes above 3x, so
//!   the two detectors never both say yes on one log.
//! - [claude] Medians, not means or every window: a few windows lost to
//!   the cap, or a few busy ones that slipped under `CALM_PCT`, do not
//!   move a median.
//!
//! Real-network analogue: one-way delay probes (OWAMP, RFC 4656) between
//! PTP-synced routers, or TWAMP (RFC 5357) round trips split by
//! timestamps, read against interface utilisation (SNMP ifInOctets over
//! ifSpeed), as SLA monitors do to flag a link whose propagation delay
//! is out of line with its length.

use log_views::{Record, capacity, latency, load};
use std::collections::BTreeMap;

const S13: u8 = 13;
const S14: u8 = 14;
/// Both directions' delay at least this: 5 ms [user: "~5 ms over the
/// 0.55 ms base"; claude: 5 ms flat]. The egg seen is 25.05 ms each way.
/// On `worlds/slow1314` the weakest positive reads 10.05 ms both ways
/// (run02) and the closest near miss 3.05 / 2.05 ms (run07); 5 ms is
/// near their geometric middle (5.5), 1.6x over one and 2x under the
/// other. An unplanted link reads 0.55 ms.
const MIN_SLOW_US: u32 = 5_000;
/// The slower direction at most this many times the faster [user: "under
/// ~2-3x"; claude: 2]. The egg seen is 1.0x and the most unequal positive
/// 1.5x (run03, 30 / 20 ms); egg 14's one-way shape is 15x (run06,
/// 30 / 2 ms), and its detector (egg 24) fires above 3x, so 2 leaves a
/// gap where neither says yes. No world has both sides over the floor at
/// 2-3x; unit tests hold 1.7x (yes) and 2.5x (no).
const SYM_RATIO: u32 = 2;
/// A window counts only below this load, in percent of the link's speed
/// [user: ~80%; claude: 80, as egg 24]. The busiest positive runs one
/// direction at 53% with p1 up only 0.6 ms (run04 at load 1.5); the
/// congestion near miss (run10) runs both at 100% every second, its p1
/// ramping 0.55 -> 20 ms, so no window counts and the answer is no.
const CALM_PCT: u64 = 80;
/// Fewer windows than this that count is too little to say yes on
/// [claude, as egg 24].
const MIN_WINDOWS: usize = 3;

/// One direction of 13-14, as measured at its receiving end: window end
/// -> (p1 delay in us, whether the port took in under CALM_PCT of its
/// speed in that window's second).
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

/// The speed of link 13-14: either end's CAPACITY for its port facing the
/// other, so one lost report does not lose it. A link runs at one speed.
fn link_kbps(records: &[Record]) -> Option<u32> {
    capacity::ports(records)
        .into_iter()
        .find(|&((switch, _), (faces, _))| (switch, faces) == (S13, Some(S14)) || (switch, faces) == (S14, Some(S13)))
        .map(|(_, (_, kbps))| kbps)
}

fn median(mut v: Vec<u32>) -> u32 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let kbps = link_kbps(&records);
    let to_13 = direction(&records, S13, S14, kbps);
    let to_14 = direction(&records, S14, S13, kbps);
    let (a, b): (Vec<u32>, Vec<u32>) = to_13
        .iter()
        .filter_map(|(end, &(p1, calm))| {
            let &(q1, calm_too) = to_14.get(end)?;
            (calm && calm_too).then_some((p1, q1))
        })
        .unzip();
    if a.len() < MIN_WINDOWS {
        return false;
    }
    let (a, b) = (median(a), median(b));
    let (slow, fast) = (a.max(b), a.min(b));
    fast >= MIN_SLOW_US && u64::from(slow) <= u64::from(fast) * u64::from(SYM_RATIO)
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::PortLatency;

    const LAST_S: u16 = 39;
    /// 10 Mbit/s, the speed of every grid link seen so far.
    const KBPS: u32 = 10_000;
    /// S13's port toward S14 and toward S8, and S14's toward S13, as on
    /// the grid in truth run 1.
    const S13_PORT: u16 = 2;
    const S13_TO_S8: u16 = 0;
    const S14_PORT: u16 = 1;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One port's window, every keepalive at `p1_us` and a little over.
    fn heard(port: u16, neighbour: u8, p1_us: u32) -> PortLatency {
        PortLatency { port, neighbour, count: 10, p1: p1_us, p50: p1_us + 20, p99: p1_us + 50 }
    }

    /// LATENCY at both ends every window: 14->13 at `to_13_us`, 13->14 at
    /// `to_14_us`, S13 hearing S8 at `s8_us`, S14 hearing S9 at 0.55 ms.
    fn delays(to_13_us: impl Fn(u16) -> u32, to_14_us: impl Fn(u16) -> u32, s8_us: u32) -> Vec<Record> {
        (1..=LAST_S)
            .flat_map(|end_s| {
                [
                    Record::Latency {
                        switch: S13,
                        end_s,
                        ports: vec![heard(S13_TO_S8, 8, s8_us), heard(1, 12, 550), heard(S13_PORT, S14, to_13_us(end_s))],
                    },
                    Record::Latency { switch: S14, end_s, ports: vec![heard(0, 9, 550), heard(S14_PORT, S13, to_14_us(end_s))] },
                ]
            })
            .collect()
    }

    /// LINKS at both ends every second: `to_13` and `to_14` bytes in from
    /// the other end.
    fn loads(to_13: impl Fn(u16) -> u32, to_14: impl Fn(u16) -> u32) -> Vec<Record> {
        (0..LAST_S)
            .flat_map(|sec| {
                [
                    Record::Links { switch: S13, sec, ports: vec![(0, 1_000), (1, 1_000), (S13_PORT, to_13(sec))] },
                    Record::Links { switch: S14, sec, ports: vec![(0, 1_000), (S14_PORT, to_14(sec))] },
                ]
            })
            .collect()
    }

    fn capacities() -> Vec<Record> {
        vec![
            Record::Capacity { switch: S13, ports: vec![(0, KBPS), (1, KBPS), (S13_PORT, KBPS), (100, 1_000_000)] },
            Record::Capacity { switch: S14, ports: vec![(0, KBPS), (S14_PORT, KBPS)] },
        ]
    }

    /// Nearly idle: 0.42 Mbit/s, as 14->13 carried in truth run 1.
    fn idle(_: u16) -> u32 {
        52_500
    }

    /// 9.8 Mbit/s in a second: a full link.
    fn full(_: u16) -> u32 {
        1_225_000
    }

    fn run(to_13_us: u32, to_14_us: u32) -> Vec<Record> {
        [capacities(), delays(|_| to_13_us, |_| to_14_us, 550), loads(idle, idle)].concat()
    }

    #[test]
    fn twenty_five_ms_both_ways_is_the_egg() {
        // As truth run 1 measured it.
        assert!(detect(&log(&run(25_050, 25_050))));
    }

    #[test]
    fn eight_ms_both_ways_is_the_egg() {
        assert!(detect(&log(&run(8_050, 8_050))));
    }

    #[test]
    fn a_little_slower_one_way_is_still_the_egg() {
        // 25 against 15 ms: 1.7x, under SYM_RATIO.
        assert!(detect(&log(&run(25_050, 15_000))));
        assert!(detect(&log(&run(15_000, 25_050))));
    }

    #[test]
    fn slow_one_way_only_is_not_the_egg() {
        assert!(!detect(&log(&run(25_050, 550))));
        assert!(!detect(&log(&run(550, 25_050))));
    }

    #[test]
    fn egg_14s_one_way_shape_is_not_the_egg() {
        // 30 against 2 ms, as on 1-2 in truth run 1: egg 24's yes.
        assert!(!detect(&log(&run(30_050, 2_050))));
    }

    #[test]
    fn slow_both_ways_but_over_the_ratio_is_not_the_egg() {
        // 25 against 10 ms: 2.5x.
        assert!(!detect(&log(&run(25_050, 10_000))));
    }

    #[test]
    fn mildly_slow_is_not_the_egg() {
        assert!(!detect(&log(&run(2_050, 2_050))));
        assert!(!detect(&log(&run(3_050, 3_050))));
    }

    #[test]
    fn no_delay_is_not_the_egg() {
        assert!(!detect(&log(&run(550, 550))));
    }

    #[test]
    fn slow_both_ways_on_another_link_is_not_the_egg() {
        // S8 -> S13 at 25 ms; 13-14 at the default.
        let records = [capacities(), delays(|_| 550, |_| 550, 25_050), loads(idle, idle)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_link_full_both_ways_queueing_its_keepalives_is_not_the_egg() {
        // 13-14 full both ways all run: keepalives wait ~32 ms in each queue.
        let records = [capacities(), delays(|_| 32_000, |_| 32_000, 550), loads(full, full)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_link_full_in_most_seconds_does_not_make_the_egg() {
        // Queueing makes the delay in busy seconds only; the calm ones are fast.
        let busy = |s: u16| s % 4 != 0;
        let d = |end_s: u16| if busy(end_s - 1) { 32_000 } else { 550 };
        let l = |s: u16| if busy(s) { full(s) } else { idle(s) };
        let records = [capacities(), delays(d, d, 550), loads(l, l)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn the_egg_shows_through_busy_seconds_once_they_are_left_out() {
        // 14->13 full for 20 s of the run, its delay then the queue's on top.
        let busy = |s: u16| (10..30).contains(&s);
        let to_13 = |end_s: u16| if busy(end_s - 1) { 57_000 } else { 25_050 };
        let records = [capacities(), delays(to_13, |_| 25_050, 550), loads(|s| if busy(s) { full(s) } else { idle(s) }, idle)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_down_link_is_not_the_egg() {
        // Nothing heard on 13-14 all run: no rows, or rows with count 0.
        let mut no_rows = run(25_050, 25_050);
        for r in &mut no_rows {
            if let Record::Latency { ports, .. } = r {
                ports.retain(|p| p.neighbour != S13 && p.neighbour != S14);
            }
        }
        let mut silent = run(25_050, 25_050);
        for r in &mut silent {
            if let Record::Latency { ports, .. } = r {
                for p in ports.iter_mut().filter(|p| p.neighbour == S13 || p.neighbour == S14) {
                    *p = PortLatency { count: 0, p1: 0, p50: 0, p99: 0, ..*p };
                }
            }
        }
        assert!(!detect(&log(&no_rows)));
        assert!(!detect(&log(&silent)));
    }

    #[test]
    fn one_ends_capacity_is_enough() {
        let mut records = run(25_050, 25_050);
        records.retain(|r| !matches!(r, Record::Capacity { switch: S13, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn without_load_or_capacity_nothing_is_known_calm() {
        let mut no_links = run(25_050, 25_050);
        no_links.retain(|r| !matches!(r, Record::Links { .. }));
        let mut no_capacity = run(25_050, 25_050);
        no_capacity.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert!(!detect(&log(&no_links)));
        assert!(!detect(&log(&no_capacity)));
    }

    #[test]
    fn windows_heard_at_one_end_only_do_not_count() {
        // S13's LATENCY lost after the first two windows.
        let mut records = run(25_050, 25_050);
        records.retain(|r| !matches!(r, Record::Latency { switch: S13, end_s: 3.., .. }));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn half_the_windows_are_plenty() {
        // The log kept only even windows.
        let mut records = run(25_050, 25_050);
        records.retain(|r| !matches!(r, Record::Latency { end_s, .. } if end_s % 2 == 1));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_log_cut_anywhere_does_not_break_it() {
        // Every second's records together, as the logger writes them.
        let records = run(25_050, 25_050);
        let bytes = log(&records);
        for cut in 0..bytes.len() {
            detect(&bytes[..cut]);
        }
        // Before any LINKS second, nothing is known calm.
        assert!(!detect(&bytes[..40]));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
