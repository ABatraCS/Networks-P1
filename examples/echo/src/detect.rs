//! The rule: some host port sends whole pairs, interval after interval.

use crate::record::decode;
use std::collections::BTreeMap;

/// An interval needs this many closed runs to say anything (10 a second
/// over a 4 s report period).
pub const MIN_RUNS: u64 = 40;
/// An interval passes when at most one run in `ODD_SHARE_DENOMINATOR` is odd.
pub const ODD_SHARE_DENOMINATOR: u64 = 5;
/// Passing intervals one port needs.
pub const MIN_INTERVALS: usize = 3;

/// Whether one interval's run counts look like a port that sends every
/// data packet twice.
pub fn passes(runs: u64, odd: u64) -> bool {
    runs >= MIN_RUNS && ODD_SHARE_DENOMINATOR * odd <= runs
}

/// Passing intervals in one port's cumulative (runs, odd) readings,
/// already in time order, counted from zero.
fn passing_intervals(readings: &[(u32, u32)]) -> usize {
    // Each reading against the one before it; a reading below its
    // predecessor is not trusted, and becomes the base for the next.
    std::iter::once((0, 0))
        .chain(readings.iter().copied())
        .zip(readings.iter().copied())
        .filter(|&(before, now): &((u32, u32), (u32, u32))| {
            let delta = now.0.checked_sub(before.0).zip(now.1.checked_sub(before.1));
            delta.is_some_and(|(runs, odd)| passes(runs.into(), odd.into()))
        })
        .count()
}

pub fn detect(log: &[u8]) -> bool {
    // (switch, port) -> time -> cumulative (runs, odd); the first report at a time wins.
    let mut ports: BTreeMap<(u8, u8), BTreeMap<u16, (u32, u32)>> = BTreeMap::new();
    for report in decode(log) {
        for row in report.ports {
            ports.entry((report.switch, row.port)).or_default().entry(report.at_ds).or_insert((row.runs, row.odd));
        }
    }
    ports.values().any(|readings| passing_intervals(&readings.values().copied().collect::<Vec<_>>()) >= MIN_INTERVALS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{PortRuns, Report, encode};

    const ECHO_PORT: u8 = 4;
    const PLAIN_PORT: u8 = 0;

    /// Reports every 4 s from `switch`: a plain sender (every run odd) on
    /// PLAIN_PORT and `echo(i)` = this interval's (runs, odd) on ECHO_PORT.
    fn log(switch: u8, intervals: u16, echo: impl Fn(u16) -> (u32, u32)) -> Vec<u8> {
        let (mut runs, mut odd, mut plain) = (0, 0, 0);
        (1..=intervals)
            .flat_map(|i| {
                let (r, o) = echo(i);
                (runs, odd, plain) = (runs + r, odd + o, plain + 400);
                let mut ports = vec![PortRuns { port: PLAIN_PORT, runs: plain, odd: plain }];
                if runs > 0 {
                    ports.push(PortRuns { port: ECHO_PORT, runs, odd });
                }
                encode(&Report { switch, at_ds: i * 40, ports })
            })
            .collect()
    }

    #[test]
    fn an_interval_passes_with_enough_runs_and_at_most_a_fifth_odd() {
        assert!(passes(40, 8));
        assert!(passes(210, 0));
        assert!(!passes(39, 0), "too few runs to judge");
        assert!(!passes(40, 9), "more than a fifth odd");
        assert!(!passes(210, 105), "geometric loss leaves at least half odd");
    }

    #[test]
    fn echo_all_run_is_the_egg() {
        assert!(detect(&log(3, 10, |_| (210, 0))));
    }

    #[test]
    fn echo_with_some_odd_runs_from_impairment_is_still_the_egg() {
        assert!(detect(&log(3, 10, |_| (200, 30))));
    }

    #[test]
    fn a_plain_sender_with_retransmits_is_not() {
        assert!(!detect(&log(3, 10, |_| (0, 0))));
        assert!(!detect(&log(3, 10, |_| (420, 300))));
    }

    #[test]
    fn two_passing_intervals_are_not_enough_and_three_are() {
        assert!(!detect(&log(3, 10, |i| if i <= 2 { (210, 0) } else { (210, 200) })));
        assert!(detect(&log(3, 10, |i| if i <= 3 { (210, 0) } else { (210, 200) })));
    }

    #[test]
    fn a_slow_echo_below_ten_pairs_a_second_is_not_judged() {
        assert!(!detect(&log(3, 10, |_| (39, 0))));
    }

    #[test]
    fn the_first_report_counts_from_zero() {
        let first_three: Vec<u8> = log(3, 3, |_| (210, 0));
        assert!(detect(&first_three));
    }

    #[test]
    fn a_lost_report_merges_two_intervals_into_one() {
        let reports = decode(&log(3, 5, |_| (210, 0)));
        let without_second: Vec<u8> = reports.iter().filter(|r| r.at_ds != 80).flat_map(encode).collect();
        assert!(detect(&without_second));
        let only_two: Vec<u8> = reports.iter().filter(|r| r.at_ds == 40 || r.at_ds == 200).flat_map(encode).collect();
        assert!(!detect(&only_two));
    }

    #[test]
    fn ports_on_different_switches_do_not_add_up() {
        let s3 = decode(&log(3, 2, |_| (210, 0)));
        let s9: Vec<Report> = decode(&log(9, 4, |_| (210, 0))).into_iter().filter(|r| r.at_ds > 80).collect();
        let joined: Vec<u8> = s3.iter().chain(&s9).flat_map(encode).collect();
        assert!(!detect(&joined), "two intervals at S3 and two at S9 are not three anywhere");
    }

    #[test]
    fn a_counter_going_backwards_is_skipped_not_trusted() {
        assert_eq!(passing_intervals(&[(210, 0), (100, 0), (310, 0)]), 2);
        assert_eq!(passing_intervals(&[(210, 50), (420, 10)]), 0, "odd going backwards must not read as zero odd");
    }

    #[test]
    fn reports_out_of_order_or_repeated_are_sorted_and_deduplicated() {
        let reports = decode(&log(3, 3, |_| (210, 0)));
        let shuffled: Vec<u8> = [&reports[2], &reports[0], &reports[1], &reports[1]].into_iter().flat_map(encode).collect();
        assert!(detect(&shuffled));
    }

    #[test]
    fn empty_cut_and_foreign_logs_are_false() {
        assert!(!detect(&[]));
        let echo = log(3, 10, |_| (210, 0));
        assert!(!detect(&echo[..echo.len() / 10]));
        let mut foreign = echo.clone();
        foreign[0] = 0x51;
        assert!(!detect(&foreign));
    }
}
