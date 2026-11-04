//! # egg34_ladder — Mapper walks a repeating TTL ladder from S4 all run
//!
//! Our own name for an egg seen in both truth runs: Mapper (at S4) sends
//! about 20 UDP packets a second of 64 B toward its target with starting
//! TTLs 1, 2 ... 8, 1, 2 ... 8, like `traceroute` run in a loop. S4 counts
//! them off its host port at TTL 0-7 (one taken), about 2-3 at each rung
//! every second of the run.
//!
//! Egg 30's claim (C3) said yes to "a TTL of 8 or under at S4's host port
//! in 15 windows" and lost. This rule asks for the shape of a ladder
//! instead: many rungs lit at once, at Mapper's rate, for the whole run.
//!
//! **What is measured.** The `ladder` build of `our_logger` sends one
//! HOST_TTLS row a second from S4: how many customer packets came in on
//! its host ports at each TTL 0-7, from the exact data-plane TTL counters.
//!
//! **The rule.** A *ladder second* has at least `MIN_RUNGS` of the rungs
//! lit and between `MIN_PKTS` and `MAX_PKTS` packets on them. The egg is
//! `TRACE_SWITCH` logging at least `MIN_SECONDS` ladder seconds. A
//! constant low TTL lights one rung; a burst or a fast prober is too many
//! packets; a slow prober too few; a ladder that stops partway too few
//! seconds.
//!
//! Real-network analogue: an IP TTL histogram on an edge interface, as
//! sFlow/IPFIX collectors keep one. One host's traceroute fills the low
//! buckets evenly, rung by rung; ordinary traffic sits at 63 or so.

use log_views::Record;
use std::collections::BTreeSet;

/// Mapper's switch, where its ladder enters [claude: the place held still
/// in every egg won so far].
const TRACE_SWITCH: u8 = 4;
/// Fewest rungs (TTLs 0-7) lit in a ladder second [claude]. Mapper's
/// ladder 8 lights all 8 every second (2-3 packets each); a ladder 5
/// lights 5; a constant low TTL lights 1.
const MIN_RUNGS: usize = 4;
/// Fewest and most packets on the rungs in a ladder second [claude].
/// Measured on worlds/ladder at loads 1-1.5: Mapper sends 19-30 a second,
/// the slow prober (a quarter of its rate) 4-8, the fast prober (ten
/// times) 195-294. Each bound sits near the geometric middle of its gap
/// (12 of 8-19, 80 of 30-195), since the rates scale with the load.
const MIN_PKTS: u32 = 12;
const MAX_PKTS: u32 = 80;
/// Fewest ladder seconds for the egg, of the 39 a run logs [claude]. A
/// ladder all run gives 39, or 38 with a TTL-2 burst on top of it; one
/// stopped at 30 s gives 30.
const MIN_SECONDS: usize = 35;

fn is_ladder_second(counts: &[u8]) -> bool {
    let rungs = counts.iter().filter(|&&c| c > 0).count();
    let packets: u32 = counts.iter().map(|&c| u32::from(c)).sum();
    rungs >= MIN_RUNGS && (MIN_PKTS..=MAX_PKTS).contains(&packets)
}

fn detect(log: &[u8]) -> bool {
    let seconds: BTreeSet<u16> = Record::decode(log)
        .into_iter()
        .filter_map(|r| match r {
            Record::HostTtls { switch, end_s, counts } if switch == TRACE_SWITCH && is_ladder_second(&counts) => Some(end_s),
            _ => None,
        })
        .collect();
    seconds.len() >= MIN_SECONDS
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;

    const LAST_S: u16 = 39;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One HOST_TTLS row at `switch` with `counts` in every second `secs`.
    fn rows(switch: u8, secs: impl Iterator<Item = u16>, counts: &[u8]) -> Vec<Record> {
        secs.map(|end_s| Record::HostTtls { switch, end_s, counts: counts.to_vec() }).collect()
    }

    /// Mapper's ladder 8 at load 1 as S4 counts it: 19-20 packets over
    /// TTL 0-7.
    const LADDER8: [u8; 8] = [3, 3, 3, 2, 2, 2, 2, 2];

    #[test]
    fn mappers_ladder_all_run_is_the_egg() {
        assert!(detect(&log(&rows(4, 1..=LAST_S, &LADDER8))));
    }

    #[test]
    fn a_ladder_5_is_the_egg() {
        assert!(detect(&log(&rows(4, 1..=LAST_S, &[4, 4, 4, 4, 4, 0, 0, 0]))));
    }

    #[test]
    fn mappers_ladder_at_load_1_5_is_the_egg() {
        assert!(detect(&log(&rows(4, 1..=LAST_S, &[4, 4, 4, 4, 4, 3, 3, 3]))));
    }

    #[test]
    fn a_burst_over_the_ladder_for_two_seconds_is_still_the_egg() {
        // worlds/ladder run05: ~195 TTL-2 packets at 12 s, split across 2.
        let burst = [3, 3, 100, 2, 2, 2, 2, 2];
        let records = [rows(4, 1..=11, &LADDER8), rows(4, 12..=13, &burst), rows(4, 14..=LAST_S, &LADDER8)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_ladder_that_stops_at_30_s_is_not_the_egg() {
        assert!(!detect(&log(&rows(4, 1..=30, &LADDER8))));
    }

    #[test]
    fn exactly_min_seconds_is_the_egg() {
        let n = MIN_SECONDS as u16;
        assert!(detect(&log(&rows(4, 1..=n, &LADDER8))));
        assert!(!detect(&log(&rows(4, 1..n, &LADDER8))));
    }

    #[test]
    fn a_constant_low_ttl_is_not_the_egg() {
        // worlds/ladder run08: Mapper at ttl_start 3, so S4 sees 2 only.
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[0, 0, 20, 0, 0, 0, 0, 0]))));
    }

    #[test]
    fn three_rungs_are_not_a_ladder() {
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[7, 7, 6, 0, 0, 0, 0, 0]))));
    }

    #[test]
    fn a_fast_prober_at_s4_is_not_the_egg() {
        // worlds/ladder run11: ladder 8 at ten times Mapper's rate.
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[25, 25, 25, 24, 24, 24, 24, 24]))));
    }

    #[test]
    fn a_slow_prober_at_s4_is_not_the_egg() {
        // worlds/ladder run12: ladder 8 at a quarter of Mapper's rate, at
        // most 8 a second (load 1.5).
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[1, 1, 1, 1, 1, 1, 1, 1]))));
    }

    #[test]
    fn the_packet_bounds_are_inclusive() {
        let at = |total: u8| rows(4, 1..=LAST_S, &[total - 3, 1, 1, 1, 0, 0, 0, 0]);
        assert!(detect(&log(&at(MIN_PKTS as u8))));
        assert!(!detect(&log(&at(MIN_PKTS as u8 - 1))));
        assert!(detect(&log(&at(MAX_PKTS as u8))));
        assert!(!detect(&log(&at(MAX_PKTS as u8 + 1))));
    }

    #[test]
    fn a_ladder_at_another_switch_is_not_the_egg() {
        assert!(!detect(&log(&rows(10, 1..=LAST_S, &LADDER8))));
    }

    #[test]
    fn a_second_logged_twice_counts_once() {
        let records = [rows(4, 1..=20, &LADDER8), rows(4, 1..=20, &LADDER8)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let mut cut = log(&rows(4, 1..=3, &LADDER8));
        cut.truncate(cut.len() - 1);
        assert!(!detect(&cut));
    }
}
