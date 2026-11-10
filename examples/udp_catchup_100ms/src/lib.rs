//! UDP host-ingress dip/rebound seconds: a near-silent second, then a catch-up second.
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
const MIN_PAIRS: usize = 4;
const WINDOWS: usize = BINS - 9;
const UNKNOWN_SUM: u64 = u64::MAX;

/// Count in the one-second window starting at each bin; UNKNOWN_SUM if any bin in it is unknown.
/// Plain loops and a sentinel: iterator chains and Options cost several times the fuel
/// in the switch callback, which classifies 64 sources under a 4M-instruction ceiling.
fn windows(n: &[u32; BINS]) -> [u64; WINDOWS] {
    let mut out = [UNKNOWN_SUM; WINDOWS];
    let (mut sum, mut unknown) = (0u64, 0u32);
    for i in 0..BINS {
        if n[i] == UNKNOWN {
            unknown += 1;
        } else {
            sum += n[i] as u64;
        }
        if i >= 10 {
            if n[i - 10] == UNKNOWN {
                unknown -= 1;
            } else {
                sum -= n[i - 10] as u64;
            }
        }
        if i >= 9 && unknown == 0 {
            out[i - 9] = sum;
        }
    }
    out
}
/// N is the median of the known aligned seconds and must be at least 20 packets/s.
/// At one 100 ms phase, at least four times, a second carries <= N/5 and the next
/// carries >= 1.5N. Pairs may be anywhere, at any spacing; unknown seconds count as neither.
pub fn matches(n: &[u32; BINS]) -> bool {
    let windows = windows(n);
    let mut known: Vec<u64> = windows
        .iter()
        .step_by(10)
        .copied()
        .filter(|&sum| sum != UNKNOWN_SUM)
        .collect();
    known.sort_unstable();
    let Some(&median) = known.get(known.len() / 2) else {
        return false;
    };
    if median < MIN_MEDIAN_RATE {
        return false;
    }
    // A pair starting at bin b belongs to phase b % 10; the dip test fails fast.
    let mut pairs = [0; 10];
    for b in 0..WINDOWS - 10 {
        let (dip, rebound) = (windows[b], windows[b + 10]);
        if dip != UNKNOWN_SUM
            && dip * 5 <= median
            && rebound != UNKNOWN_SUM
            && rebound * 2 >= median * 3
        {
            pairs[b % 10] += 1;
        }
    }
    pairs.iter().any(|&count| count >= MIN_PAIRS)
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
    fn needs_four_pairs_at_any_spacing_or_start() {
        assert!(!matches(&with_pairs(50, 0, 100, &[3, 11, 20])));
        assert!(matches(&with_pairs(50, 0, 100, &[3, 11, 20, 33])));
        assert!(matches(&with_pairs(50, 0, 100, &[20, 25, 30, 35]))); // Lag starting at 20 s.
    }
    #[test]
    fn median_rate_must_reach_twenty_packets_per_second() {
        assert!(!matches(&with_pairs(19, 0, 38, &EVERY_FIVE)));
        assert!(matches(&with_pairs(20, 0, 40, &EVERY_FIVE)));
    }
    #[test]
    fn dip_at_most_a_fifth_and_rebound_at_least_one_and_a_half_times_the_median() {
        for (dip, rebound, want) in [
            (10, 100, true),
            (11, 100, false),
            (0, 75, true),
            (0, 74, false),
        ] {
            let n = with_pairs(50, dip, rebound, &EVERY_FIVE);
            assert_eq!(matches(&n), want, "dip {dip} rebound {rebound}");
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
    fn hold_must_silence_most_of_a_second() {
        // A 0.7 s hold leaves three ordinary bins (> N/5) in every one-second window.
        for (quiet, want) in [(7, false), (9, true), (10, true), (16, true), (20, true)] {
            assert_eq!(matches(&shape(6, 0, quiet, 3)), want, "quiet {quiet}");
        }
    }
    #[test]
    fn holds_match_at_any_100ms_phase() {
        for phase in 0..50 {
            for split in 1..=3 {
                assert!(matches(&shape(6, phase, 11, split)), "{phase} {split}");
            }
        }
    }
    #[test]
    fn all_four_pairs_must_share_one_phase() {
        // Holds alternating half a second apart in phase give each offset only two pairs.
        for (starts, want) in [([50, 100, 150, 200], true), ([50, 105, 150, 205], false)] {
            let mut n = [6; BINS];
            for start in starts {
                n[start..start + 11].fill(0);
                n[start + 11..start + 14].fill(28);
            }
            assert_eq!(matches(&n), want, "{starts:?}");
        }
    }
    #[test]
    fn unknown_seconds_are_neither_dips_nor_rebounds() {
        let four = with_pairs(50, 0, 100, &[5, 10, 15, 20]);
        assert!(matches(&four));
        for (bin, want) in [(52, false), (113, false), (300, true)] {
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
