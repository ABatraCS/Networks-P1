//! The rule: one source's 100 ms packet counts show repeated ~2 s bursts
//! separated by ~2 s of silence.

use crate::{BINS, UNKNOWN};
use std::ops::RangeInclusive;

/// Below 5 packets a bin, one stray packet would read as a quarter of the level.
pub const MIN_LEVEL: u32 = 5;
/// A bin is on at a quarter of the level or more.
pub const ON_SHARE: u64 = 4;
pub const BURST_BINS: RangeInclusive<usize> = 15..=25;
pub const GAP_BINS: RangeInclusive<usize> = 15..=25;
/// About 26 s of bursting. A carve-out runs all run (9 bursts from 0 s);
/// C19's 3 (10 s) lost, likely to a near miss that bursts for part of it.
pub const MIN_BURSTS: usize = 7;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bin {
    On,
    Off,
    Unknown,
}

/// The median nonzero known bin, if it is at least `MIN_LEVEL`.
fn level(counts: &[u32; BINS]) -> Option<u32> {
    let mut busy: Vec<u32> = counts.iter().copied().filter(|&c| c != 0 && c != UNKNOWN).collect();
    busy.sort_unstable();
    busy.get(busy.len() / 2).copied().filter(|&level| level >= MIN_LEVEL)
}

pub fn matches(counts: &[u32; BINS]) -> bool {
    longest_chain(counts) >= MIN_BURSTS
}

/// The most bursts in a row, each joined to the next by one gap.
pub fn longest_chain(counts: &[u32; BINS]) -> usize {
    let Some(level) = level(counts) else {
        return 0;
    };
    let bins = counts.map(|c| match c {
        UNKNOWN => Bin::Unknown,
        c if c as u64 * ON_SHARE >= level as u64 => Bin::On,
        _ => Bin::Off,
    });
    let runs: Vec<(Bin, usize)> = bins.chunk_by(|a, b| a == b).map(|run| (run[0], run.len())).collect();
    // A run at either window edge may be cut short, so a burst needs a known off run on each side.
    let is_burst = |i: usize| {
        i > 0
            && runs[i].0 == Bin::On
            && BURST_BINS.contains(&runs[i].1)
            && runs[i - 1].0 == Bin::Off
            && runs.get(i + 1).is_some_and(|run| run.0 == Bin::Off)
    };
    let bursts: Vec<usize> = (0..runs.len()).filter(|&i| is_burst(i)).collect();
    let linked = |a: usize, b: usize| b == a + 2 && GAP_BINS.contains(&runs[a + 1].1);
    bursts.chunk_by(|&a, &b| linked(a, b)).map(<[usize]>::len).max().unwrap_or(0)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Counts per 100 ms bin for a sender at `per_bin` packets per bin, on
    /// for `on` s and off for `off` s from `start` s until `until` s. Bins
    /// that straddle an edge get their share, so phase is modelled.
    pub fn on_off(per_bin: f64, on: f64, off: f64, start: f64, until: f64) -> [u32; BINS] {
        std::array::from_fn(|i| {
            let (from, to) = (i as f64 / 10.0, (i + 1) as f64 / 10.0);
            let busy: f64 = (0..)
                .map(|k| start + k as f64 * (on + off))
                .take_while(|&burst| burst < to.min(until))
                .map(|burst| ((burst + on).min(to).min(until) - burst.max(from)).max(0.0))
                .sum();
            (per_bin * busy * 10.0).round() as u32
        })
    }

    fn truth(per_bin: f64, start: f64) -> [u32; BINS] {
        on_off(per_bin, 2.0, 2.0, start, 40.0)
    }

    #[test]
    fn the_truth_runs_capture_matches() {
        // Netflix live at S3, load 1.25: 20 bins of 29-30, 19 empty, then
        // the next burst's first packet spills across the bin edge.
        let period: Vec<u32> = [29, 29, 29, 30].repeat(5).into_iter().chain([0; 19]).chain([1]).collect();
        let counts: [u32; BINS] = std::array::from_fn(|i| period[i % 40]);
        assert!(matches(&counts));
    }

    #[test]
    fn two_on_two_off_matches_at_any_phase_and_rate() {
        for per_bin in [5.0, 8.0, 23.4, 29.2, 60.0, 400.0] {
            for phase_ms in (0..4000).step_by(130) {
                let counts = truth(per_bin, phase_ms as f64 / 1000.0);
                assert!(matches(&counts), "{per_bin}/bin from {phase_ms} ms");
            }
        }
    }

    /// `n` whole 2/2 bursts from 5.05 s, then silence.
    fn bursts(n: f64) -> [u32; BINS] {
        on_off(29.2, 2.0, 2.0, 5.05, 5.05 + 4.0 * n - 1.0)
    }

    #[test]
    fn a_late_start_matches_while_seven_bursts_fit() {
        assert!(matches(&truth(29.2, 12.5)), "bursts at 12.5-36.5 s");
        assert!(!matches(&truth(29.2, 13.5)), "only six bursts before 39 s");
        assert!(!matches(&truth(29.2, 21.1)), "four bursts from practice's latest moment");
    }

    #[test]
    fn seven_bursts_match_and_six_do_not() {
        assert!(!matches(&bursts(6.0)));
        assert!(matches(&bursts(7.0)));
    }

    #[test]
    fn bursts_for_part_of_the_run_do_not_match() {
        for until in [10.0, 14.0, 20.0, 26.0] {
            assert!(!matches(&on_off(29.2, 2.0, 2.0, 0.0, until)), "bursts until {until} s");
        }
        assert!(matches(&on_off(29.2, 2.0, 2.0, 0.0, 30.0)), "bursts at 4-28 s");
    }

    #[test]
    fn the_longest_chain_counts_linked_bursts() {
        assert_eq!([1.0, 2.0, 5.0].map(|n| longest_chain(&bursts(n))), [1, 2, 5]);
        assert_eq!(longest_chain(&truth(29.2, 0.0)), 9, "bursts at 4-36 s; the one at 0 s touches the edge");
        assert_eq!(longest_chain(&[29; BINS]), 0);
        assert_eq!(longest_chain(&on_off(29.2, 2.0, 4.0, 1.05, 40.0)), 1, "2/4 bursts are never linked");
    }

    #[test]
    fn other_burst_timings_do_not_match() {
        for (on, off) in [(1.0, 3.0), (2.0, 4.0), (4.0, 4.0), (8.0, 8.0), (4.0, 12.0), (1.0, 1.0), (3.0, 3.0), (2.0, 1.0)] {
            for phase_ms in [0, 450, 1370] {
                let counts = on_off(29.2, on, off, phase_ms as f64 / 1000.0, 40.0);
                assert!(!matches(&counts), "{on}/{off} from {phase_ms} ms");
            }
        }
    }

    #[test]
    fn burst_and_gap_lengths_are_bounded_at_one_and_a_half_to_two_and_a_half_seconds() {
        for (on, off, want) in [(1.5, 2.0, true), (2.5, 2.0, true), (2.0, 1.5, true), (2.0, 2.5, true), (1.4, 2.0, false), (2.6, 2.0, false), (2.0, 1.4, false), (2.0, 2.6, false)] {
            assert_eq!(matches(&on_off(29.0, on, off, 1.0, 40.0)), want, "{on}/{off}");
        }
    }

    #[test]
    fn a_steady_or_silent_source_does_not_match() {
        assert!(!matches(&[29; BINS]));
        assert!(!matches(&[0; BINS]));
        assert!(!matches(&[UNKNOWN; BINS]));
    }

    #[test]
    fn a_source_slower_than_five_packets_a_bin_is_not_judged() {
        assert!(matches(&truth(5.0, 1.0)));
        assert!(!matches(&truth(4.0, 1.0)));
    }

    #[test]
    fn one_packet_in_a_gap_is_spill_not_a_burst() {
        let mut counts = truth(5.0, 1.0);
        for gap_middle in [40, 80, 120, 160] {
            assert_eq!(counts[gap_middle], 0);
            counts[gap_middle] = 1;
        }
        assert!(matches(&counts));
    }

    #[test]
    fn a_dip_below_a_quarter_of_the_level_splits_a_burst() {
        let mut counts = on_off(29.2, 2.0, 2.0, 5.0, 32.0);
        assert!(matches(&counts));
        counts[100] = 7;
        assert!(!matches(&counts), "the second of seven bursts is cut in two");
        counts[100] = 8;
        assert!(matches(&counts));
    }

    #[test]
    fn an_unknown_bin_breaks_the_burst_or_gap_it_falls_in() {
        let seven = on_off(29.2, 2.0, 2.0, 5.0, 32.0);
        for unknown_at in [100, 120] {
            let mut counts = seven;
            counts[unknown_at] = UNKNOWN;
            assert!(!matches(&counts), "unknown at bin {unknown_at}");
        }
        let mut counts = seven;
        counts[2] = UNKNOWN;
        assert!(matches(&counts), "outside the bursts");
    }

    #[test]
    fn a_burst_cut_by_the_window_edge_is_not_counted() {
        assert!(matches(&on_off(29.2, 2.0, 2.0, 1.0, 27.0)));
        assert!(!matches(&on_off(29.2, 2.0, 2.0, 0.0, 26.0)), "the first of seven touches bin 0");
        assert!(matches(&on_off(29.2, 2.0, 2.0, 12.5, 40.0)));
        assert!(!matches(&on_off(29.2, 2.0, 2.0, 13.0, 40.0)), "the seventh runs off the end");
    }
}
