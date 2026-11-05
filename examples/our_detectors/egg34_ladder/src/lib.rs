//! # egg34_ladder — a UDP sender at S4 walks a 0-7 TTL ladder all run
//!
//! Our own name for an egg seen in both truth runs: Mapper (at S4) sends
//! about 20 UDP packets a second of 64 B toward its target with starting
//! TTLs 1, 2 ... 8, 1, 2 ... 8, like `traceroute` run in a loop. S4 sees
//! them off its host port at TTL 0-7 (one taken), in order, about 2-3 at
//! each rung every second of the run.
//!
//! Egg 30's claim (C3) said yes to "a TTL of 8 or under at S4's host port
//! in 15 windows" and lost. This rule asks for the ladder itself: one
//! UDP sender stepping through every TTL 0-7 in order, at Mapper's rate,
//! for the whole run.
//!
//! **What is measured.** The `ladder` build of `our_logger` sends one
//! HOST_TTLS row a second from S4: how many UDP packets came in on its
//! host ports at each TTL 0-7, and how many of them were a *step*: their
//! sender's last such packet was the TTL just below (7 wraps to 0). Both
//! are exact data-plane counters.
//!
//! **The rule.** A *ladder second* has every TTL 0-7 lit, between
//! `MIN_PKTS` and `MAX_PKTS` packets on them, and at least
//! `MIN_STEPS_PER_4` in 4 of them steps. The egg is `TRACE_SWITCH`
//! logging at least `MIN_SECONDS` ladder seconds. A constant low TTL
//! lights one rung; a ladder 5 or 7 misses TTL 7; senders each at their
//! own TTL make no steps; a burst or a fast prober is too many packets; a
//! slow prober too few; a ladder that stops partway too few seconds.
//!
//! Real-network analogue: a NetFlow/IPFIX record keyed on source and TTL,
//! or a router's traceroute-detection ACL: one source whose TTLs climb
//! 1, 2, 3 ... is a traceroute; ordinary traffic sits at 63 or so.

use log_views::Record;
use std::collections::BTreeSet;

/// Mapper's switch, where its ladder enters [claude: the place held still
/// in every egg won so far].
const TRACE_SWITCH: u8 = 4;
/// The TTLs that must all be lit in a ladder second, from 0 up [user:
/// "a ladder from 0-7", at least; a taller one's 8 and up are not
/// counted].
const RUNGS: usize = 8;
/// Fewest and most packets on the rungs in a ladder second [claude].
/// Measured on worlds/ladder at loads 1-1.5: Mapper sends 19-30 a second,
/// the slow prober (a quarter of its rate) 4-8, the fast prober (ten
/// times) 195-294. Each bound sits near the geometric middle of its gap
/// (12 of 8-19, 80 of 30-195), since the rates scale with the load.
const MIN_PKTS: u32 = 12;
const MAX_PKTS: u32 = 80;
/// Fewest steps, per 4 packets, in a ladder second [claude]. One ladder
/// makes every packet a step but its sender's first (95-100%); senders
/// each at one TTL make none.
const MIN_STEPS_PER_4: u32 = 3;
/// Fewest ladder seconds for the egg, of the 39 a run logs [user: "as in
/// run 1", where S4 saw TTL 0 from its host port in all 39; claude: 35,
/// as a ladder all run gives 39, or 38 with a TTL-2 burst on top of it,
/// and one stopped at 30 s gives 30].
const MIN_SECONDS: usize = 35;

fn is_ladder_second(steps: u8, counts: &[u8]) -> bool {
    let Some(rungs) = counts.get(..RUNGS) else { return false };
    let packets: u32 = rungs.iter().map(|&c| u32::from(c)).sum();
    rungs.iter().all(|&c| c > 0)
        && (MIN_PKTS..=MAX_PKTS).contains(&packets)
        && u32::from(steps) * 4 >= packets * MIN_STEPS_PER_4
}

fn detect(log: &[u8]) -> bool {
    let seconds: BTreeSet<u16> = Record::decode(log)
        .into_iter()
        .filter_map(|r| match r {
            Record::HostTtls { switch, end_s, steps, counts } if switch == TRACE_SWITCH && is_ladder_second(steps, &counts) => Some(end_s),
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

    /// One HOST_TTLS row at `switch` with `counts` and `steps` in every
    /// second `secs`.
    fn rows_with_steps(switch: u8, secs: impl Iterator<Item = u16>, counts: &[u8], steps: u8) -> Vec<Record> {
        secs.map(|end_s| Record::HostTtls { switch, end_s, steps, counts: counts.to_vec() }).collect()
    }

    /// As `rows_with_steps`, every packet a step: one sender's ladder.
    fn rows(switch: u8, secs: impl Iterator<Item = u16>, counts: &[u8]) -> Vec<Record> {
        rows_with_steps(switch, secs, counts, counts.iter().sum())
    }

    /// Mapper's ladder 8 at load 1 as S4 counts it: 19-20 packets over
    /// TTL 0-7.
    const LADDER8: [u8; 8] = [3, 3, 3, 2, 2, 2, 2, 2];

    #[test]
    fn mappers_ladder_all_run_is_the_egg() {
        assert!(detect(&log(&rows(4, 1..=LAST_S, &LADDER8))));
    }

    #[test]
    fn mappers_ladder_at_load_1_5_is_the_egg() {
        assert!(detect(&log(&rows(4, 1..=LAST_S, &[4, 4, 4, 4, 4, 3, 3, 3]))));
    }

    #[test]
    fn a_taller_ladder_that_lights_every_rung_is_the_egg() {
        // A ladder 10: TTL 8 and 9 are not counted, 0-7 still in order.
        assert!(detect(&log(&rows(4, 1..=LAST_S, &[2; 8]))));
    }

    #[test]
    fn a_ladder_short_of_ttl_7_is_not_the_egg() {
        // worlds/ladder run02 and run16: ladders 5 and 7, in order.
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[4, 4, 4, 4, 4, 0, 0, 0]))));
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[3, 3, 3, 3, 3, 3, 2, 0]))));
    }

    #[test]
    fn a_row_with_fewer_than_8_ttls_is_not_a_ladder_second() {
        assert!(!detect(&log(&rows(4, 1..=LAST_S, &[3, 3, 3, 3, 3, 3, 3]))));
    }

    #[test]
    fn every_rung_lit_out_of_order_is_not_the_egg() {
        // worlds/ladder run17: eight S4 senders, each at one TTL 0-7.
        assert!(!detect(&log(&rows_with_steps(4, 1..=LAST_S, &LADDER8, 0))));
    }

    #[test]
    fn the_step_share_bound_is_inclusive() {
        let total: u8 = LADDER8.iter().sum();
        let at = |steps: u8| rows_with_steps(4, 1..=LAST_S, &LADDER8, steps);
        let least = (total as u32 * MIN_STEPS_PER_4).div_ceil(4) as u8;
        assert!(detect(&log(&at(least))));
        assert!(!detect(&log(&at(least - 1))));
    }

    #[test]
    fn a_burst_over_the_ladder_for_two_seconds_is_still_the_egg() {
        // worlds/ladder run05: ~195 TTL-2 packets at 12 s from another
        // sender, split across 2 seconds; the ladder's steps go on.
        let burst = [3, 3, 100, 2, 2, 2, 2, 2];
        let records = [rows(4, 1..=11, &LADDER8), rows_with_steps(4, 12..=13, &burst, 19), rows(4, 14..=LAST_S, &LADDER8)].concat();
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
        assert!(!detect(&log(&rows_with_steps(4, 1..=LAST_S, &[0, 0, 20, 0, 0, 0, 0, 0], 0))));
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
        let at = |total: u8| rows(4, 1..=LAST_S, &[total - 7, 1, 1, 1, 1, 1, 1, 1]);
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
