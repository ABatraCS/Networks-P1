//! # egg25_two_links_down — links 0-1 and 10-11 go down together
//!
//! Our own name for an egg seen in truth run 1: at 21.9 s both ends of
//! link 0-1 and both ends of link 10-11 went SILENT, in the same
//! millisecond, and all four heard their neighbour again at 30.0-30.1 s.
//! Two links that share nothing on the grid (0-1 on the top row, 10-11 on
//! the bottom) failing as one event: a shared-risk link group (SRLG), two
//! circuits in one conduit cut together. The near misses we test against:
//! one of the two links alone, the two at different times, S5 down (three
//! links of one switch at once, 0-5, 5-6 and 5-10, as in the same run's
//! background), and two other links down together.
//!
//! **What is measured.** Every switch sends a keepalive out of every port
//! every 100 ms. A port that hears none for 10 periods (1 s) makes a
//! `SILENT` record, stamped with the last keepalive it heard: a hello
//! protocol's dead interval, as BFD's. Only the `linkfail` build of
//! `our_logger` is this small: S1 logs, and only the ends of 0-1, 10-11
//! and 1-6 send, and only those links' SILENT and HEARD, sent again every
//! 2 s so a partitioned end's records still arrive (the logger writes each
//! once); and, once a second, the customer packets each such end refused
//! at its ports toward the watched link (`DROPS`), if any.
//!
//! **The rule.** A link is down when both its ends go SILENT toward each
//! other within `END_SKEW_MS` (`log_views::links::both_ends_silent`). One
//! end alone is a busy controller missing keepalives, as S7's 79 one-sided
//! silences in run 1 were, not a link. The egg is a time 0-1 went down at
//! both ends and a time 10-11 did, at most `TOGETHER_MS` apart. Neither
//! needs a HEARD: when the links come back does not matter, and a log cut
//! short still says yes.
//!
//! Choices:
//! - **[claude]** The places are fixed (0-1 and 10-11), as eggs 14 and 20
//!   were won with. That is what tells this from S5 down: its three links
//!   also go SILENT in the same millisecond (30,900 ms in run 1), so a
//!   rule over any two links would say yes to it.
//! - **[claude]** `END_SKEW_MS` = 500. Both ends of a failed link stamp the
//!   last keepalive they heard, one period (100 ms) apart at most, plus
//!   the link's delay; run 1 shows 0 ms on all five both-ends outages.
//! - **[claude]** `TOGETHER_MS` = 1,000: run 1's two links went at the
//!   same millisecond. A second covers one keepalive period of stamping on
//!   each and the drift of two controllers, and is far from a staggered
//!   near miss (tuned against the worlds below).
//! - **[claude]** No duration and no recovery is read: a link down 1 s or
//!   for the rest of the run is still down.
//! - **[claude]** A link too full to carry its keepalives also goes SILENT
//!   at both ends (world run18 does it to 1-6). Such a silence does not
//!   count when both ends refused more than `MAX_DROPS` customer packets
//!   toward each other from the second before it to two after
//!   (`log_views::links::failed_not_full`). A failed link refuses
//!   nearly nothing, since the routes move off it. Egg 26 needs this; here
//!   it is for symmetry, as two full links at the same moment is unlikely.
//!
//! Real-network analogue: correlating BFD session-down events, or SNMP
//! linkDown traps (RFC 2863), from both ends of each link, against the
//! SRLG table, as an NMS's root-cause analysis does to report one fibre
//! cut rather than two alarms.

use log_views::{Record, links};

/// Link 0-1 (top row of the grid) and link 10-11 (bottom row).
const LINK_A: (u8, u8) = (0, 1);
const LINK_B: (u8, u8) = (10, 11);
/// The two ends of one link go SILENT at most this far apart [claude].
const END_SKEW_MS: u32 = 500;
/// The two links go down at most this far apart [claude].
const TOGETHER_MS: u32 = 1_000;
/// A link whose ends refused more customer packets than this toward each
/// other, from the second before the silence to two after, was full, not
/// failed [claude].
const DROPS_BEFORE_S: u16 = 1;
const DROPS_AFTER_S: u16 = 2;
const MAX_DROPS: u64 = 1_000;

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let failed = |(a, b): (u8, u8)| links::failed_not_full(&records, a, b, END_SKEW_MS, DROPS_BEFORE_S, DROPS_AFTER_S, MAX_DROPS);
    let (a, b) = (failed(LINK_A), failed(LINK_B));
    a.iter().any(|x| b.iter().any(|y| x.abs_diff(*y) <= TOGETHER_MS))
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn link(silent: bool, switch: u8, neighbour: u8, at_ms: u32) -> Record {
        Record::Link { silent, switch, neighbour, port: 1, at_ms }
    }

    /// Both ends of `a`-`b` SILENT at `down_ms`, and HEARD at `up_ms` if any.
    fn down(a: u8, b: u8, down_ms: u32, up_ms: Option<u32>) -> Vec<Record> {
        let mut r = vec![link(true, a, b, down_ms), link(true, b, a, down_ms)];
        if let Some(up) = up_ms {
            r.extend([link(false, a, b, up), link(false, b, a, up)]);
        }
        r
    }

    /// Run 1's flapping 1-6, which the same log carries.
    fn flap_1_6() -> Vec<Record> {
        [5_900, 9_900, 13_900, 17_900].into_iter().flat_map(|t| down(1, 6, t, Some(t + 1_702))).collect()
    }

    #[test]
    fn run_1_as_seen_is_the_egg() {
        let records = [flap_1_6(), down(0, 1, 21_900, Some(30_002)), down(10, 11, 21_900, Some(30_102))].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn down_for_good_with_no_heard_is_the_egg() {
        let records = [down(10, 11, 21_950, None), down(0, 1, 21_900, None)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn records_repeated_and_out_of_order_still_read() {
        // Restated records arrive late and twice.
        let records = [down(0, 1, 21_900, Some(30_002)), down(10, 11, 21_900, Some(30_102)), down(0, 1, 21_900, None)].concat();
        let mut shuffled = records.clone();
        shuffled.reverse();
        assert!(detect(&log(&shuffled)));
    }

    #[test]
    fn one_link_alone_is_not_the_egg() {
        assert!(!detect(&log(&down(0, 1, 21_900, Some(30_002)))));
        assert!(!detect(&log(&down(10, 11, 21_900, Some(30_102)))));
    }

    #[test]
    fn the_two_at_different_times_are_not_the_egg() {
        let records = [down(0, 1, 12_000, Some(18_000)), down(10, 11, 21_900, Some(30_102))].concat();
        assert!(!detect(&log(&records)));
        // Overlapping, but the second goes 3 s after the first.
        let records = [down(0, 1, 18_900, Some(30_002)), down(10, 11, 21_900, Some(30_102))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn s5_down_is_not_the_egg() {
        // All of S5's links at once, at both ends; 0-1 and 10-11 untouched.
        let records = [down(0, 5, 30_900, Some(36_002)), down(5, 6, 30_900, Some(36_102)), down(5, 10, 30_900, Some(36_002))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn two_other_links_together_are_not_the_egg() {
        let records = [down(1, 2, 21_900, Some(30_002)), down(11, 12, 21_900, Some(30_102))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn one_sided_silences_are_not_a_link_down() {
        // A busy controller at S1 and S11 misses keepalives on every port;
        // S0 and S10 hear them fine.
        let records = [link(true, 1, 0, 21_900), link(true, 11, 10, 21_900), link(false, 1, 0, 23_002), link(false, 11, 10, 23_002)];
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn the_ends_of_a_link_far_apart_are_not_a_link_down() {
        let records = [down(10, 11, 21_900, None), vec![link(true, 0, 1, 21_900), link(true, 1, 0, 25_000)]].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn two_full_links_are_not_the_egg() {
        // Both ends of both links miss keepalives together, but each end
        // refused thousands of customer packets toward the other.
        let full = |s: u8| Record::Drops { switch: s, sec: 22, ports: vec![log_views::Dropped { port: 1, customer: 4_000, report: 0 }] };
        let records = [down(0, 1, 21_900, Some(23_602)), down(10, 11, 21_900, Some(23_602))].concat();
        assert!(detect(&log(&records)), "without drops, two links down");
        let with_drops = [records.clone(), vec![full(0), full(1), full(10), full(11)]].concat();
        assert!(!detect(&log(&with_drops)));
        // One end of each refusing is one way full: not what silences both ends.
        let one_way = [records.clone(), vec![full(0), full(11)]].concat();
        assert!(detect(&log(&one_way)));
        // Drops on a port off the watched links change nothing.
        let elsewhere = [records, vec![Record::Drops { switch: 1, sec: 22, ports: vec![log_views::Dropped { port: 2, customer: 4_000, report: 0 }] }]].concat();
        assert!(detect(&log(&elsewhere)));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let mut bytes = log(&[down(0, 1, 21_900, None), down(10, 11, 21_900, None)].concat());
        // Cut inside the last record: S11's SILENT is lost.
        bytes.truncate(bytes.len() - 3);
        assert!(!detect(&bytes));
    }
}
