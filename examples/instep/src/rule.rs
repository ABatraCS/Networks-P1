//! The rule: two sources burst in step on the port, and their bursts are
//! where the port drops.

use crate::record::{BINS, Second, decode};
use std::collections::BTreeSet;
use std::ops::{Range, RangeInclusive};

/// A source is bursting in a bin with at least this many packets.
const ACTIVE: u32 = 10;
/// Packets each source of the pair sends in one shared burst. Truth: 120
/// to 169.
const BURST_PACKETS: RangeInclusive<u32> = 105..=195;
/// A shared burst needs the port to refuse at least 1/10 of its packets.
const BURST_DROP_DENOMINATOR: u32 = 10;
/// Shares of each source's packets, and of the port's drops, that fall in
/// shared bursts: at least 4/5.
const SHARE: (u32, u32) = (4, 5);
/// Shared bursts per valid second: 3/4 to 5/4.
const RATE: (usize, usize, usize) = (3, 4, 5);
const MIN_SECONDS: usize = 20;

#[derive(Clone, Copy, Default)]
struct Bin {
    a: u32,
    b: u32,
    drops: u32,
}

/// The egg: some pair of sources passes `in_step`.
pub fn detect(log: &[u8]) -> bool {
    let Some(seconds) = decode(log) else {
        return false;
    };
    let ips: BTreeSet<u32> =
        seconds.iter().filter(|s| !s.invalid).flat_map(|s| s.sources.iter().map(|r| r.ip)).collect();
    ips.iter().any(|&a| ips.iter().filter(|&&b| b > a).any(|&b| in_step(&seconds, a, b)))
}

fn counts(second: &Second, ip: u32) -> [u8; BINS] {
    second.sources.iter().find(|r| r.ip == ip).map_or([0; BINS], |r| r.counts)
}

/// Valid seconds, as stretches of consecutive bins; an invalid or missing
/// second ends a stretch.
fn segments(seconds: &[Second], a: u32, b: u32) -> Vec<Vec<Bin>> {
    let valid: Vec<&Second> = seconds.iter().filter(|s| !s.invalid).collect();
    valid
        .chunk_by(|x, y| y.sec == x.sec + 1)
        .map(|run| {
            run.iter()
                .flat_map(|s| {
                    let (ca, cb) = (counts(s, a), counts(s, b));
                    (0..BINS).map(move |i| Bin { a: ca[i] as u32, b: cb[i] as u32, drops: s.drops[i] as u32 })
                })
                .collect()
        })
        .collect()
}

/// Maximal stretches of bins where either source is active.
fn union_runs(bins: &[Bin]) -> Vec<Range<usize>> {
    let active = |bin: &Bin| bin.a >= ACTIVE || bin.b >= ACTIVE;
    let mut runs = Vec::new();
    let mut from = 0;
    while let Some(start) = (from..bins.len()).find(|&i| active(&bins[i])) {
        let end = (start..bins.len()).find(|&i| !active(&bins[i])).unwrap_or(bins.len());
        runs.push(start..end);
        from = end;
    }
    runs
}

fn sum(bins: &[Bin]) -> Bin {
    bins.iter().fold(Bin::default(), |t, x| Bin { a: t.a + x.a, b: t.b + x.b, drops: t.drops + x.drops })
}

/// A shared burst's packets per source, and the drops in its bins plus the
/// next one (the queue drains after the burst ends), if it qualifies.
fn shared_burst(bins: &[Bin], run: Range<usize>) -> Option<Bin> {
    let sent = sum(&bins[run.clone()]);
    let drops = sum(&bins[run.start..(run.end + 1).min(bins.len())]).drops;
    let qualifies = BURST_PACKETS.contains(&sent.a)
        && BURST_PACKETS.contains(&sent.b)
        && drops * BURST_DROP_DENOMINATOR >= sent.a + sent.b;
    qualifies.then_some(Bin { drops, ..sent })
}

/// The pair's valid seconds from its first packet to its last.
fn span(seconds: &[Second], a: u32, b: u32) -> usize {
    let valid: Vec<&Second> = seconds.iter().filter(|s| !s.invalid).collect();
    let sends = |s: &&Second| counts(s, a) != [0; BINS] || counts(s, b) != [0; BINS];
    match (valid.iter().position(sends), valid.iter().rposition(sends)) {
        (Some(first), Some(last)) => last + 1 - first,
        _ => 0,
    }
}

fn in_step(seconds: &[Second], a: u32, b: u32) -> bool {
    let span = span(seconds, a, b);
    if span < MIN_SECONDS {
        return false;
    }
    let segments = segments(seconds, a, b);
    let total = sum(&segments.iter().map(|bins| sum(bins)).collect::<Vec<_>>());
    let bursts: Vec<Bin> = segments
        .iter()
        .flat_map(|bins| union_runs(bins).into_iter().filter_map(|run| shared_burst(bins, run)))
        .collect();
    let inside = sum(&bursts);
    let (share_num, share_den) = SHARE;
    let mostly_inside = |part: u32, whole: u32| part * share_den >= whole * share_num;
    let (rate_low, rate_den, rate_high) = RATE;
    let rate_ok = bursts.len() * rate_den >= span * rate_low && bursts.len() * rate_den <= span * rate_high;
    rate_ok
        && mostly_inside(inside.a, total.a)
        && mostly_inside(inside.b, total.b)
        && mostly_inside(inside.drops, total.drops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{BINS, Source, encode};

    const CAM_A: u32 = 0x0a1f_1b2c; // 10.31.27.44
    const CAM_B: u32 = 0x0a13_fb77; // 10.19.251.119
    const STEADY: u32 = 0x0a00_0007;

    type Bins<'a> = &'a dyn Fn(usize) -> u32;

    /// `secs` seconds; every bin's counts and drops come from closures of
    /// the bin's index since the start. A source silent all second is left
    /// out, as the switch does.
    fn timeline(secs: u16, sources: &[(u32, Bins)], drops: Bins) -> Vec<Second> {
        (0..secs)
            .map(|sec| {
                let bin = |b: usize| sec as usize * BINS + b;
                let mut rows: Vec<Source> = sources
                    .iter()
                    .map(|(ip, f)| Source { ip: *ip, counts: std::array::from_fn(|b| f(bin(b)).min(255) as u8) })
                    .filter(|s| s.counts.iter().any(|&c| c > 0))
                    .collect();
                rows.sort_by_key(|s| s.ip);
                Second { sec, invalid: false, drops: std::array::from_fn(|b| drops(bin(b)) as u16), sources: rows }
            })
            .collect()
    }

    fn says(seconds: &[Second]) -> bool {
        detect(&seconds.iter().flat_map(encode).collect::<Vec<u8>>())
    }

    /// Run 3, S6 ingress: both cameras alike, starts ~0.95 / 1.05 s apart.
    fn truth_burst(bin: usize) -> u32 {
        match bin % 20 {
            1 => 1,
            2 => 123,
            3 => 36,
            11 => 66,
            12 => 103,
            _ => 0,
        }
    }

    fn truth_drops(bin: usize) -> u32 {
        match bin % 20 {
            2 => 50,
            3 => 34,
            7 => 2,
            11 => 20,
            12 => 64,
            _ => 0,
        }
    }

    fn steady(bin: usize) -> u32 {
        5 + (bin % 3 == 0) as u32
    }

    fn truth_like(secs: u16) -> Vec<Second> {
        timeline(secs, &[(CAM_A, &truth_burst), (CAM_B, &truth_burst), (STEADY, &steady)], &truth_drops)
    }

    #[test]
    fn truth_like_in_step_bursts_say_yes() {
        assert!(says(&truth_like(39)));
    }

    #[test]
    fn low_dealt_rates_say_yes() {
        let low = |b: usize| [0, 0, 85, 20, 0, 0, 0, 0, 0, 0][b % 10];
        let drops = |b: usize| [0, 0, 15, 10, 0, 0, 0, 0, 0, 0][b % 10];
        assert!(says(&timeline(39, &[(CAM_A, &low), (CAM_B, &low), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn high_dealt_rates_say_yes() {
        let high = |b: usize| [0, 0, 125, 70, 0, 0, 0, 0, 0, 0][b % 10];
        let drops = |b: usize| [0, 0, 60, 30, 0, 0, 0, 0, 0, 0][b % 10];
        assert!(says(&timeline(39, &[(CAM_A, &high), (CAM_B, &high), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn unequal_rates_with_a_one_bin_lag_say_yes() {
        let slow = |b: usize| [0, 0, 90, 47, 0, 0, 0, 0, 0, 0][b % 10];
        let fast = |b: usize| [0, 0, 0, 110, 77, 0, 0, 0, 0, 0][b % 10];
        let drops = |b: usize| [0, 0, 0, 40, 30, 0, 0, 0, 0, 0][b % 10];
        assert!(says(&timeline(39, &[(CAM_A, &slow), (CAM_B, &fast), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn cameras_starting_late_say_yes() {
        let late = |b: usize| if b >= 150 { truth_burst(b) } else { 0 };
        let drops = |b: usize| if b >= 150 { truth_drops(b) } else { 0 };
        assert!(says(&timeline(39, &[(CAM_A, &late), (CAM_B, &late), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn a_few_invalid_seconds_still_say_yes() {
        let mut seconds = truth_like(39);
        for sec in [5, 17, 30] {
            seconds[sec].invalid = true;
            seconds[sec].sources.clear();
        }
        assert!(says(&seconds));
    }

    #[test]
    fn out_of_step_bursts_say_no() {
        let behind = |b: usize| if b >= 5 { truth_burst(b - 5) } else { 0 };
        let drops = |b: usize| truth_drops(b) + if b >= 5 { truth_drops(b - 5) } else { 0 };
        assert!(!says(&timeline(39, &[(CAM_A, &truth_burst), (CAM_B, &behind), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn one_bursting_one_steady_says_no() {
        let busy = |_| 15;
        assert!(!says(&timeline(39, &[(CAM_A, &truth_burst), (CAM_B, &busy), (STEADY, &steady)], &truth_drops)));
    }

    #[test]
    fn both_steady_with_drops_says_no() {
        let busy = |_| 15;
        let drops = |_| 10;
        assert!(!says(&timeline(39, &[(CAM_A, &busy), (CAM_B, &busy), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn small_in_step_bursts_say_no() {
        let small = |b: usize| [0, 0, 84, 20, 0, 0, 0, 0, 0, 0][b % 10];
        let drops = |b: usize| [0, 0, 15, 10, 0, 0, 0, 0, 0, 0][b % 10];
        assert!(!says(&timeline(39, &[(CAM_A, &small), (CAM_B, &small), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn oversized_in_step_bursts_say_no() {
        let big = |b: usize| [0, 0, 125, 71, 0, 0, 0, 0, 0, 0][b % 10];
        let drops = |b: usize| [0, 0, 60, 30, 0, 0, 0, 0, 0, 0][b % 10];
        assert!(!says(&timeline(39, &[(CAM_A, &big), (CAM_B, &big), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn invalid_or_missing_seconds_split_the_timeline() {
        let mut seconds = truth_like(6);
        seconds[2].invalid = true;
        seconds.remove(4);
        let lengths: Vec<usize> = segments(&seconds, CAM_A, CAM_B).iter().map(Vec::len).collect();
        assert_eq!(lengths, [2 * BINS, BINS, BINS]);
    }

    #[test]
    fn three_bursts_a_second_say_no() {
        let triple = |b: usize| [0, 150, 0, 0, 150, 0, 0, 150, 0, 0][b % 10];
        let drops = |b: usize| [0, 50, 0, 0, 50, 0, 0, 50, 0, 0][b % 10];
        assert!(!says(&timeline(39, &[(CAM_A, &triple), (CAM_B, &triple), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn one_burst_every_two_seconds_says_no() {
        let rare = |b: usize| if b % 20 < 10 { truth_burst(b) } else { 0 };
        let drops = |b: usize| if b % 20 < 10 { truth_drops(b) } else { 0 };
        assert!(!says(&timeline(39, &[(CAM_A, &rare), (CAM_B, &rare), (STEADY, &steady)], &drops)));
    }

    #[test]
    fn in_step_without_drops_says_no() {
        let none = |_| 0;
        assert!(!says(&timeline(39, &[(CAM_A, &truth_burst), (CAM_B, &truth_burst), (STEADY, &steady)], &none)));
    }

    #[test]
    fn drops_mostly_outside_bursts_say_no() {
        let spread = |b: usize| truth_drops(b) + 20;
        assert!(!says(&timeline(39, &[(CAM_A, &truth_burst), (CAM_B, &truth_burst), (STEADY, &steady)], &spread)));
    }

    #[test]
    fn bursts_on_top_of_steady_streams_say_no() {
        let streaming = |b: usize| truth_burst(b) + 9;
        assert!(!says(&timeline(39, &[(CAM_A, &streaming), (CAM_B, &streaming), (STEADY, &steady)], &truth_drops)));
    }

    #[test]
    fn too_few_valid_seconds_say_no() {
        assert!(!says(&truth_like(19)));
        let mut seconds = truth_like(39);
        seconds[19..].iter_mut().for_each(|s| s.invalid = true);
        assert!(!says(&seconds));
    }

    #[test]
    fn the_answer_does_not_depend_on_addresses() {
        for (a, b, other) in [(1, 2, u32::MAX), (u32::MAX, 0, 9), (CAM_B, STEADY, CAM_A)] {
            let seconds = timeline(39, &[(a, &truth_burst), (b, &truth_burst), (other, &steady)], &truth_drops);
            assert!(says(&seconds), "{a} {b}");
        }
    }

    #[test]
    fn a_malformed_log_says_no() {
        let mut log: Vec<u8> = truth_like(39).iter().flat_map(encode).collect();
        log.push(0);
        assert!(!detect(&log));
    }
}
