//! UDP host-ingress pauses followed by a catch-up burst across two or three bins.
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

struct Event {
    start: usize,
    quiet: usize,
    recovery: [u64; 3],
    before: u64,
    normal: [u64; 3],
}
fn sum_known(a: &[u32]) -> Option<u64> {
    a.iter()
        .try_fold(0, |s, &v| (v != UNKNOWN).then_some(s + v as u64))
}
/// Five successive events ~5 s apart. Never skip zeros/unknowns inside recovery.
/// Each event has 9..=15 zero bins and 2 or 3 consecutive nonzero recovery bins.
/// Learn a shared packets/second baseline from the median of 15 following 1 s
/// blocks. Require each block and the preceding 1 s within 75..125% of it.
/// Recovery volume must be 75..125% of baseline * (quiet + recovery duration).
pub fn matches(n: &[u32; BINS]) -> bool {
    let mut events = Vec::new();
    let mut i = 0;
    while i < BINS {
        if n[i] != 0 {
            i += 1;
            continue;
        }
        let start = i;
        while i < BINS && n[i] == 0 {
            i += 1;
        }
        let quiet = i - start;
        if start < 10 || !(9..=15).contains(&quiet) || i + 33 > BINS {
            continue;
        }
        let recovery = &n[i..i + 3];
        if recovery[..2].contains(&0) || recovery.contains(&UNKNOWN) {
            continue;
        }
        let Some(before) = sum_known(&n[start - 10..start]) else {
            continue;
        };
        let mut normal = [0; 3];
        let mut valid = true;
        for (j, value) in normal.iter_mut().enumerate() {
            if let Some(s) = sum_known(&n[i + 3 + j * 10..i + 13 + j * 10]) {
                *value = s;
            } else {
                valid = false;
            }
        }
        if valid {
            events.push(Event {
                start,
                quiet,
                recovery: std::array::from_fn(|j| recovery[j] as u64),
                before,
                normal,
            });
        }
    }
    events.windows(5).any(|window| {
        if !window
            .windows(2)
            .all(|w| (49..=51).contains(&(w[1].start - w[0].start)))
        {
            return false;
        }
        let mut baseline = [0; 15];
        for (j, e) in window.iter().enumerate() {
            baseline[j * 3..j * 3 + 3].copy_from_slice(&e.normal);
        }
        baseline.sort_unstable();
        let base = baseline[7];
        if base < 10 {
            return false;
        }
        let normal = |v: u64| v * 4 >= base * 3 && v * 4 <= base * 5;
        window.iter().all(|e| {
            normal(e.before)
                && e.normal.iter().all(|v| normal(*v))
                && (2..=3).any(|k| {
                    if e.recovery[..k].contains(&0) {
                        return false;
                    }
                    // Do not accept a convenient two-bin prefix while a large
                    // third bin is still part of the burst. Round this one-bin
                    // upper baseline bound upward for packet quantization.
                    if k == 2 && e.recovery[2] > (base * 5).div_ceil(40) {
                        return false;
                    }
                    let actual: u64 = e.recovery[..k].iter().sum();
                    let expected = base * (e.quiet + k) as u64;
                    actual * 40 >= expected * 3 && actual * 40 <= expected * 5
                })
        })
    })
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
    #[test]
    fn phases_rates_and_two_or_three_way_splits() {
        for base in [1, 4, 6, 100, 4000] {
            for phase in 0..50 {
                for q in [9, 11, 15] {
                    for split in [1, 2, 3] {
                        assert!(
                            matches(&shape(base, phase, q, split)),
                            "{base} {phase} {q} {split}"
                        );
                    }
                }
            }
        }
    }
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
    fn two_bins_suffice_and_recovery_tolerance_is_bounded() {
        let mut a = shape(6, 0, 11, 2);
        for i in (13..BINS).step_by(50) {
            a[i] = 0;
        }
        assert!(matches(&a)); // The third bin need not be active if the first two qualify.
        // Baseline 40/bin, ten quiet bins: the two-bin lower bound is 360;
        // the three-bin upper bound is 650. Include the ordinary third bin.
        for (two_sum, want) in [(359, false), (360, true), (610, true), (611, false)] {
            let mut a = shape(40, 0, 10, 2);
            for start in (0..BINS - 13).step_by(50) {
                a[start + 10] = two_sum / 2;
                a[start + 11] = two_sum - two_sum / 2;
                // Below the two-bin lower bound the third ordinary bin would rescue
                // it; use a covered zero so that only two-bin qualification applies.
                a[start + 12] = if two_sum < 400 { 0 } else { 40 };
            }
            assert_eq!(matches(&a), want, "sum {two_sum}");
        }
    }
    #[test]
    fn cannot_ignore_an_oversized_third_recovery_bin() {
        let mut a = shape(6, 0, 11, 2);
        for i in (13..BINS).step_by(50) {
            a[i] = 100;
        }
        assert!(!matches(&a));
    }
    #[test]
    fn rejects_other_shapes_and_does_not_skip_zero_bins() {
        assert!(!matches(&[6; BINS]));
        for kind in 0..8 {
            let mut a = shape(6, 0, 11, 2);
            for (i, v) in a.iter_mut().enumerate() {
                let p = i % 50;
                match kind {
                    0 if p == 11 || p == 12 => *v = 6,   // No recovery.
                    1 if p == 11 || p == 12 => *v = 150, // Unrelated oversized burst.
                    2 if p < 11 => *v = 6,               // No pause.
                    3 if p == 12 => *v = 0, // A zero between first and later burst bins.
                    4 if p == 12 => *v = UNKNOWN,
                    5 if p >= 11 && p < 21 => *v = 12, // Old whole-second double rate.
                    6 if p < 11 => *v = UNKNOWN,
                    7 if p < 3 => *v = 6, // Only eight quiet bins.
                    _ => {}
                }
            }
            assert!(!matches(&a), "kind {kind}");
        }
    }
    #[test]
    fn five_events_and_local_gaps() {
        for count in [4, 5] {
            let mut a = [6; BINS];
            let full = shape(6, 0, 11, 3);
            a[50..50 + count * 50].copy_from_slice(&full[50..50 + count * 50]);
            assert_eq!(matches(&a), count == 5);
        }
        let mut a = shape(6, 0, 11, 3);
        a[2] = UNKNOWN;
        assert!(matches(&a));
        a[200] = UNKNOWN;
        assert!(!matches(&a));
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
