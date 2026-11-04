//! # egg26_flap_1_6 — link 1-6 flaps
//!
//! Our own name for an egg seen in truth run 1: link 1-6 went down four
//! times, every 4 s from 5.9 s to 19.6 s, and both ends went SILENT and
//! heard each other again 1,702 ms later each time. The near misses we
//! test against: one 1-6 outage, two, a flap on another link, and the
//! one-sided false silences of a busy controller (S7, the logging switch
//! in run 1, logged 79 of them; on the grid with link 1-2 failed, the
//! harness's backup loop fills S1->S6 and S6 alone goes SILENT toward S1).
//!
//! **What is measured.** Every switch sends a keepalive out of every port
//! every 100 ms. A port that hears none for 10 periods (1 s) makes a
//! `SILENT` record, stamped with the last keepalive it heard: a hello
//! protocol's dead interval, as BFD's. Only the `linkfail` build of
//! `our_logger` is this small (shared with egg 25): S1 logs, and only the
//! ends of 0-1, 10-11 and 1-6 send, and only those links' SILENT and
//! HEARD, sent again every 2 s; the logger writes each once; and, once a
//! second, the customer packets each refused toward a watched link (DROPS).
//!
//! **The rule.** 1-6 goes down when both its ends go SILENT toward each
//! other within `END_SKEW_MS`, and not both ends refused more than
//! `MAX_DROPS` customer packets toward each other from the second before to
//! two after (`log_views::links::failed_not_full`). The egg is at least
//! `MIN_FLAPS` such times in the run.
//!
//! Choices:
//! - **[claude]** The place is fixed (1-6), as eggs 14 and 20 were won
//!   with.
//! - **[claude]** Both ends, so one end's lost keepalives never count.
//! - **[claude]** Counted from the SILENT records alone, not from
//!   SILENT-to-HEARD outages: a lost HEARD then cannot merge two flaps
//!   into one, and a record sent again counts once.
//! - **[claude]** `MIN_FLAPS` = 3: run 1 shows 4, and the near miss is 2.
//!   A flap is a link that keeps coming back and going again; two
//!   outages could be two separate faults. Neither the period (4 s) nor
//!   the length (1.7 s) is read, so another seed's timing still counts.
//! - **[claude]** A full link is not a flap. World run18 congests 1-6 in
//!   four 1.7 s bursts every 4 s, never failing it, and both ends go
//!   SILENT tick for tick as in run05's real flap. Only the drops differ:
//!   each end refused 2,102-3,926 customer packets toward the other around
//!   each silence (loads 1.0-1.5), against 0 at every real outage in the
//!   worlds and in truth run 1. Both ends must be over `MAX_DROPS` =
//!   1,000: a link full both ways is what silences both ends. One way full
//!   reaches 1,567 in 4 s (S1 toward S6, backup routes around a failed
//!   1-2 on the practice worlds) with S6 at 0, and must not hide a real
//!   flap at the same time. No world has both ends over 618 but run18.
//!   The cost: if S6's DROPS were lost crossing a full 1-6, a congested
//!   1-6 would count; in run18 they arrived at every load.
//! - **[claude]** `END_SKEW_MS` = 500. Both ends of a failed link stamp the
//!   last keepalive they heard, one period (100 ms) apart at most, plus
//!   the link's delay; run 1 shows 0 ms on all four.
//!
//! Real-network analogue: interface flap detection (Cisco's link-flap
//! err-disable, Junos `hold-time`, IS-IS/OSPF adjacency-flap counters, BGP
//! route-flap dampening), counting BFD session-down events from both ends.

use log_views::{Record, links};

const S1: u8 = 1;
const S6: u8 = 6;
/// The two ends of 1-6 go SILENT at most this far apart [claude].
const END_SKEW_MS: u32 = 500;
/// At least this many times down at both ends [claude].
const MIN_FLAPS: usize = 3;
/// A silence whose ends refused more customer packets than this toward
/// each other, from the second before it to two after, was a full link,
/// not a failed one [claude].
const DROPS_BEFORE_S: u16 = 1;
const DROPS_AFTER_S: u16 = 2;
const MAX_DROPS: u64 = 1_000;

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    links::failed_not_full(&records, S1, S6, END_SKEW_MS, DROPS_BEFORE_S, DROPS_AFTER_S, MAX_DROPS).len() >= MIN_FLAPS
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn link(silent: bool, switch: u8, neighbour: u8, at_ms: u32) -> Record {
        // Each end's port toward its neighbour: S1 port 6 toward S6, S6 port 1 toward S1.
        Record::Link { silent, switch, neighbour, port: neighbour as u16, at_ms }
    }

    /// `switch` refused `customer` packets toward `neighbour` in second `sec`.
    fn refused(switch: u8, neighbour: u8, sec: u16, customer: u32) -> Record {
        Record::Drops { switch, sec, ports: vec![log_views::Dropped { port: neighbour as u16, customer, report: 0 }] }
    }

    /// Run18's congested 1-6: the observed flap's silences, with S1 and S6
    /// refusing ~1,000 and ~600 customer packets a second toward each other.
    fn congested(at: &[u32]) -> Vec<Record> {
        let drops = at.iter().flat_map(|&t| {
            let s = (t / 1_000) as u16;
            (s..s + 3).flat_map(|sec| [refused(1, 6, sec, 1_000), refused(6, 1, sec, 600)])
        });
        [flaps(1, 6, at), drops.collect()].concat()
    }

    #[test]
    fn a_congested_1_6_is_not_a_flap() {
        assert!(!detect(&log(&congested(&[5_900, 9_900, 13_900, 17_900]))));
    }

    #[test]
    fn a_real_flap_while_s1_toward_s6_is_full_one_way_still_counts() {
        // The backup routes around a failed 1-2 fill S1 toward S6 (practice
        // worlds: ~400 a second); S6 refuses nothing. Only one end over.
        let mut records = flaps(1, 6, &[5_900, 9_900, 13_900, 17_900]);
        records.extend((4..21).map(|sec| refused(1, 6, sec, 400)));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_real_flap_among_congested_bursts_still_counts_its_failures() {
        // Two bursts congested, three real outages: three flaps.
        let records = [congested(&[25_000, 30_000]), flaps(1, 6, &[5_900, 9_900, 13_900])].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn drops_elsewhere_or_far_off_do_not_hide_a_flap() {
        let mut records = flaps(1, 6, &[5_900, 9_900, 13_900, 17_900]);
        // S1 toward S2 (the backup routes around a failed 0-1), and toward
        // S6 well after the last outage.
        records.extend((4..20).map(|sec| refused(1, 2, sec, 240)));
        records.extend([refused(1, 6, 30, 5_000), refused(6, 1, 30, 5_000)]);
        assert!(detect(&log(&records)));
    }

    /// `a`-`b` down at both ends at each of `at`, for 1,702 ms.
    fn flaps(a: u8, b: u8, at: &[u32]) -> Vec<Record> {
        at.iter()
            .flat_map(|&t| [link(true, a, b, t), link(true, b, a, t), link(false, a, b, t + 1_702), link(false, b, a, t + 1_702)])
            .collect()
    }

    /// Run 1's links 0-1 and 10-11, down together, which the same log carries.
    fn egg_25() -> Vec<Record> {
        [flaps(0, 1, &[21_900]), flaps(10, 11, &[21_900])].concat()
    }

    #[test]
    fn run_1_as_seen_is_the_egg() {
        let records = [flaps(1, 6, &[5_900, 9_900, 13_900, 17_900]), egg_25()].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn three_flaps_at_another_pace_are_the_egg() {
        assert!(detect(&log(&flaps(6, 1, &[12_000, 20_000, 31_500]))));
    }

    #[test]
    fn lost_heards_and_repeated_records_still_count_each_flap_once() {
        // Only the SILENTs reached the log, S1's twice and out of order.
        let silent = |t| [link(true, 1, 6, t), link(true, 6, 1, t)];
        let records: Vec<Record> = [17_900, 5_900, 13_900, 9_900, 5_900].into_iter().flat_map(silent).collect();
        assert!(detect(&log(&records)));
        let two: Vec<Record> = [9_900, 5_900, 9_900, 5_900].into_iter().flat_map(silent).collect();
        assert!(!detect(&log(&two)));
    }

    #[test]
    fn one_or_two_outages_are_not_the_egg() {
        assert!(!detect(&log(&flaps(1, 6, &[12_000]))));
        assert!(!detect(&log(&[flaps(1, 6, &[5_900, 9_900]), egg_25()].concat())));
        // One long outage, never back.
        assert!(!detect(&log(&[link(true, 1, 6, 12_000), link(true, 6, 1, 12_000)])));
    }

    #[test]
    fn a_flap_elsewhere_is_not_the_egg() {
        assert!(!detect(&log(&flaps(1, 2, &[5_900, 9_900, 13_900, 17_900]))));
        assert!(!detect(&log(&flaps(6, 11, &[5_900, 9_900, 13_900, 17_900]))));
    }

    #[test]
    fn one_sided_silences_are_not_flaps() {
        // S6 alone misses S1's keepalives, many times (a full S1->S6, or a
        // busy controller); S1 hears S6 throughout.
        let records: Vec<Record> =
            (0..20).flat_map(|k| [link(true, 6, 1, 3_000 + k * 1_800), link(false, 6, 1, 4_200 + k * 1_800)]).collect();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn ends_far_apart_are_not_a_flap() {
        // Each end goes SILENT on its own, a second or more from the other.
        let records: Vec<Record> =
            [5_900, 9_900, 13_900, 17_900].into_iter().flat_map(|t| [link(true, 1, 6, t), link(true, 6, 1, t + 1_000)]).collect();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let records = flaps(1, 6, &[5_900, 9_900, 13_900]);
        let mut bytes = log(&records);
        // Cut inside the third flap's second SILENT: two flaps left.
        bytes.truncate(log(&records[..9]).len() + 4);
        assert!(!detect(&bytes));
    }
}
