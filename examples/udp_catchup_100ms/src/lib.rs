//! UDP host-ingress dip/catch-up pairs in aligned seconds, as in FORTNITE_EGG.md: a
//! near-silent second followed by a catch-up second, four times within seconds 1..=38.
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);

pub const TICK_NS: u64 = 100_000_000;
pub const BINS: usize = 390;
pub const UNKNOWN: u32 = u32::MAX;
pub const MAX_PROFILES: usize = 16;
pub const RECORD_LEN: usize = 9 + BINS * 2;

const MIN_MEDIAN_RATE: u64 = 20;
const SECONDS: usize = BINS / 10;
// Second 0 is partial and skipped; 38 is the last logged second.
const FIRST_SECOND: usize = 1;
const MIN_PAIRS: usize = 4;
const UNKNOWN_SUM: u64 = u64::MAX;

/// Count in each aligned second; UNKNOWN_SUM if any of its bins is unknown.
/// Plain loops and a sentinel: iterator chains and Options cost several times the fuel
/// in the switch callback, which classifies 64 sources under a 4M-instruction ceiling.
fn seconds(n: &[u32; BINS]) -> [u64; SECONDS] {
    let mut out = [0u64; SECONDS];
    for s in 0..SECONDS {
        for i in s * 10..s * 10 + 10 {
            if n[i] == UNKNOWN {
                out[s] = UNKNOWN_SUM;
                break;
            }
            out[s] += n[i] as u64;
        }
    }
    out
}
/// m is the median of the known seconds 1..=38 (mean of the middle pair) and must be at
/// least 20 packets/s. A pair is a second with <= m/5 packets followed by one with
/// >= 1.6m; four pairs anywhere match. Unknown seconds are neither dips nor catch-ups.
pub fn matches(n: &[u32; BINS]) -> bool {
    let seconds = seconds(n);
    let mut known: Vec<u64> = seconds[FIRST_SECOND..]
        .iter()
        .copied()
        .filter(|&sum| sum != UNKNOWN_SUM)
        .collect();
    if known.is_empty() {
        return false;
    }
    known.sort_unstable();
    // 2m keeps an even count's half-integer median exact.
    let twice_median = known[(known.len() - 1) / 2] + known[known.len() / 2];
    if twice_median < 2 * MIN_MEDIAN_RATE {
        return false;
    }
    let mut pairs = 0;
    for s in FIRST_SECOND..SECONDS - 1 {
        let (dip, catch_up) = (seconds[s], seconds[s + 1]);
        // x <= m/5 is 10x <= 2m; x >= 1.6m is 5x >= 4(2m).
        if dip != UNKNOWN_SUM
            && catch_up != UNKNOWN_SUM
            && dip * 10 <= twice_median
            && catch_up * 5 >= twice_median * 4
        {
            pairs += 1;
        }
    }
    pairs >= MIN_PAIRS
}

/// v3: magic/version/kind, end tick u16, source IPv4 u32, 390 exact u16 bins.
/// 65535 on wire is unknown. Counts that cannot be represented are rejected.
pub fn record(kind: u8, ip: u32, n: &[u32; BINS]) -> Option<Vec<u8>> {
    let mut b = vec![0xc5, 3, kind];
    b.extend((BINS as u16).to_le_bytes());
    b.extend(ip.to_le_bytes());
    for &v in n {
        let code = if v == UNKNOWN {
            u16::MAX
        } else {
            u16::try_from(v).ok().filter(|v| *v != u16::MAX)?
        };
        b.extend(code.to_le_bytes());
    }
    Some(b)
}
pub fn detect(log: &[u8]) -> bool {
    if log.is_empty() || log.len() % RECORD_LEN != 0 || log.len() > 24576 {
        return false;
    }
    let mut profiles = std::collections::BTreeMap::new();
    for b in log.chunks_exact(RECORD_LEN) {
        if b[..3] != [0xc5, 3, 1] || u16::from_le_bytes([b[3], b[4]]) != BINS as u16 {
            return false;
        }
        let ip = u32::from_le_bytes(b[5..9].try_into().unwrap());
        let mut n = [UNKNOWN; BINS];
        for (v, bytes) in n.iter_mut().zip(b[9..].chunks_exact(2)) {
            let code = u16::from_le_bytes(bytes.try_into().unwrap());
            *v = if code == u16::MAX {
                UNKNOWN
            } else {
                code as u32
            };
        }
        if let Some(old) = profiles.insert(ip, n) {
            if old != n {
                return false;
            }
        }
        if profiles.len() > MAX_PROFILES {
            return false;
        }
    }
    profiles.values().any(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn shape(base: u32, phase: usize, quiet: usize, split: usize) -> [u32; BINS] {
        std::array::from_fn(|i| {
            let p = (i + 50 - phase) % 50;
            if p < quiet {
                0
            } else if p < quiet + split {
                let total = (quiet + split) as u32 * base;
                total / split as u32 + u32::from((p - quiet) < total as usize % split)
            } else {
                base
            }
        })
    }
    /// Spread whole-second counts evenly over their ten 100 ms bins.
    fn from_seconds(seconds: &[u32; BINS / 10]) -> [u32; BINS] {
        std::array::from_fn(|i| {
            let total = seconds[i / 10];
            total / 10 + u32::from(((i % 10) as u32) < total % 10)
        })
    }
    /// Steady `normal` seconds, with a dip then a rebound starting at each listed second.
    fn with_pairs(normal: u32, dip: u32, rebound: u32, dips: &[usize]) -> [u32; BINS] {
        let mut seconds = [normal; BINS / 10];
        for &s in dips {
            seconds[s] = dip;
            seconds[s + 1] = rebound;
        }
        from_seconds(&seconds)
    }
    /// Second 0 is 0; seconds 1..=38 hold 0 dips at 5..=35, a `catch_up` after each,
    /// and 24 ordinary seconds alternating `low` and `high` from second 1.
    fn alternating(low: u32, high: u32, catch_up: u32) -> [u32; BINS] {
        let mut seconds = [0; BINS / 10];
        let mut ordinary = 0;
        for s in 1..BINS / 10 {
            seconds[s] = if s % 5 == 0 {
                0
            } else if s % 5 == 1 && s > 1 {
                catch_up
            } else {
                ordinary += 1;
                if ordinary % 2 == 1 { low } else { high }
            };
        }
        from_seconds(&seconds)
    }
    const EVERY_FIVE: [usize; 8] = [0, 5, 10, 15, 20, 25, 30, 35];
    #[test]
    fn observed_run3_shape_and_quantization() {
        let a = std::array::from_fn(|i| match i % 50 {
            0..=10 => 0,
            11 => 9,
            12 => 64,
            _ => {
                if i % 2 == 0 {
                    5
                } else {
                    6
                }
            }
        });
        assert!(matches(&a));
    }
    #[test]
    fn run2_rate_reads_as_zero_then_double_in_whole_seconds() {
        assert!(matches(&with_pairs(47, 0, 94, &EVERY_FIVE)));
    }
    #[test]
    fn needs_four_pairs_at_any_spacing_from_second_one() {
        let cases: [(&[usize], bool); 8] = [
            (&[0, 5, 10], false),
            (&[0, 5, 10, 15], false), // Second 0 is partial and skipped.
            (&[5, 10, 15, 20], true),
            (&[1, 5, 10, 15], true),
            (&[3, 11, 20, 33], true),
            (&[0, 4, 8, 12, 16], true),
            (&[0, 6, 12, 18], false),
            (&[25, 29, 33, 37], true), // The last catch-up is second 38.
        ];
        for (dips, want) in cases {
            assert_eq!(matches(&with_pairs(50, 0, 100, dips)), want, "{dips:?}");
        }
    }
    #[test]
    fn median_rate_must_reach_twenty_packets_per_second() {
        assert!(!matches(&with_pairs(19, 0, 38, &EVERY_FIVE)));
        assert!(matches(&with_pairs(20, 0, 40, &EVERY_FIVE)));
    }
    #[test]
    fn median_averages_the_middle_known_seconds_from_one_to_thirty_eight() {
        // The middle pair is (low, 21); counting the 0 in second 0 would make it (low, low).
        assert!(matches(&alternating(19, 21, 60)));
        assert!(!matches(&alternating(18, 21, 60))); // 19.5
        // With 37 known seconds the median is the middle one.
        for (second, want) in [(2, false), (1, true)] {
            let mut n = alternating(19, 21, 60);
            n[second * 10] = UNKNOWN; // Second 2 is a 21, second 1 a 19.
            assert_eq!(matches(&n), want, "second {second}");
        }
    }
    #[test]
    fn dip_at_most_a_fifth_and_catch_up_at_least_eight_fifths_of_the_median() {
        for (dip, catch_up, want) in [
            (10, 100, true),
            (11, 100, false),
            (0, 80, true),
            (0, 79, false),
        ] {
            let n = with_pairs(50, dip, catch_up, &EVERY_FIVE);
            assert_eq!(matches(&n), want, "dip {dip} catch-up {catch_up}");
        }
        // N = 50.5 is not rounded: 1.6N = 80.8.
        assert!(matches(&alternating(50, 51, 81)));
        assert!(!matches(&alternating(50, 51, 80)));
    }
    #[test]
    fn seconds_outside_the_pairs_are_unconstrained() {
        for third in [20, 100] {
            let mut seconds = [40; BINS / 10];
            for s in EVERY_FIVE {
                seconds[s] = 0;
                seconds[s + 1] = 80;
                seconds[s + 2] = third;
            }
            assert!(matches(&from_seconds(&seconds)), "third {third}");
        }
    }
    #[test]
    fn rejects_steady_traffic_pauses_without_catch_up_and_bursts_without_pauses() {
        assert!(!matches(&[6; BINS]));
        assert!(!matches(&[0; BINS]));
        assert!(!matches(&[UNKNOWN; BINS]));
        assert!(!matches(&with_pairs(50, 0, 50, &EVERY_FIVE)));
        assert!(!matches(&with_pairs(50, 50, 100, &EVERY_FIVE)));
    }
    #[test]
    fn aligned_holds_of_one_to_two_and_a_half_seconds_pass() {
        // N = 60. A 0.9 s hold leaves a 24-packet catch-up bin in the dip second;
        // a 2 s hold pairs its second silent second with the catch-up.
        for (quiet, want) in [
            (7, false),
            (9, false),
            (10, true),
            (16, true),
            (20, true),
            (25, true),
        ] {
            assert_eq!(matches(&shape(6, 0, quiet, 3)), want, "quiet {quiet}");
        }
    }
    #[test]
    fn holds_match_only_near_a_second_boundary() {
        // A hold starting r bins into a second leaves r ordinary 6s in the dip second,
        // and N/5 = 12; one starting a bin early silences the whole next second.
        let want_by_offset = [true, true, true, false, false, false, false, false, false, true];
        for phase in 0..50 {
            for split in 1..=3 {
                let n = shape(6, phase, 11, split);
                assert_eq!(matches(&n), want_by_offset[phase % 10], "{phase} {split}");
            }
        }
    }
    #[test]
    fn unknown_seconds_remove_only_their_own_pairs() {
        let four = with_pairs(50, 0, 100, &[5, 10, 15, 20]);
        assert!(matches(&four));
        // Seconds 4 and 24 are outside every pair; 5 is a dip, 6 and 11 catch-ups.
        for (bin, want) in [(49, true), (52, false), (61, false), (113, false), (245, true)] {
            let mut gap = four;
            gap[bin] = UNKNOWN;
            assert_eq!(matches(&gap), want, "bin {bin}");
        }
        // Missing reports are not silence.
        let mut missing_pauses = with_pairs(50, 0, 100, &EVERY_FIVE);
        for s in EVERY_FIVE {
            missing_pauses[s * 10..s * 10 + 10].fill(UNKNOWN);
        }
        assert!(!matches(&missing_pauses));
    }
    #[test]
    fn record_integrity_and_limits() {
        let a = shape(6, 0, 11, 3);
        let good = record(1, 123, &a).unwrap();
        assert_eq!(good.len(), 789);
        assert!(detect(&good));
        assert!(!detect(&good[..788]));
        assert!(!detect(&[]));
        let mut both = good.clone();
        both.extend(&good);
        assert!(detect(&both));
        both.extend(record(1, 123, &[6; BINS]).unwrap());
        assert!(!detect(&both));
        let mut b = good.clone();
        b[1] = 2;
        assert!(!detect(&b));
        let mut b = good.clone();
        b[3] = 0;
        assert!(!detect(&b));
        let mut b = good.clone();
        b.extend(record(2, 0, &[0; BINS]).unwrap());
        assert!(!detect(&b));
        let mut b = Vec::new();
        for ip in 0..16 {
            b.extend(record(1, ip, &a).unwrap());
        }
        assert!(detect(&b));
        b.extend(record(1, 16, &a).unwrap());
        assert!(!detect(&b));
        let mut a = a;
        a[0] = 65535;
        assert!(record(1, 1, &a).is_none());
        a[0] = UNKNOWN;
        assert!(detect(&record(1, 1, &a).unwrap()));
    }
}
