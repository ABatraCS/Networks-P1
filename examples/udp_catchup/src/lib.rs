//! Candidate: repeated UDP pause, catch-up, and three baseline seconds at S2.
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const SECONDS: usize = 39;
pub const UNKNOWN: u32 = u32::MAX;
/// Five complete, consecutive cycles after startup, with a learned common baseline.
pub fn matches(n: &[u32; SECONDS]) -> bool {
    (1..=SECONDS - 5 * 5).any(|start| {
        if n[start..start + 25].contains(&UNKNOWN) {
            return false;
        }
        // Cheap necessary conditions before sorting: most sources are steady or tiny.
        let probe = n[start + 2] as u64;
        if probe < 8 || n[start] as u64 * 5 > probe || (n[start + 1] as u64) < probe {
            return false;
        }
        let mut normal = [0; 15];
        for cycle in 0..5 {
            normal[cycle * 3..cycle * 3 + 3]
                .copy_from_slice(&n[start + cycle * 5 + 2..start + cycle * 5 + 5]);
        }
        normal.sort_unstable();
        let base = normal[normal.len() / 2] as u64;
        if base < 10 {
            return false;
        }
        (0..5).all(|cycle| {
            let a = &n[start + cycle * 5..start + cycle * 5 + 5];
            let a: [u64; 5] = std::array::from_fn(|i| a[i] as u64);
            a[0] * 20 <= base * 3
                && a[1] * 10 >= base * 17
                && a[1] * 10 <= base * 23
                && a[2..]
                    .iter()
                    .all(|v| v * 4 >= base * 3 && v * 4 <= base * 5)
        })
    })
}
/// Fixed 164-byte records: magic, version, kind, second, IP, 39 u32 counts.
/// Version 2: profile kind=1, invalid kind=2. No heartbeats. UNKNOWN marks missing samples.
pub fn record(kind: u8, sec: u8, ip: u32, n: &[u32; SECONDS]) -> Vec<u8> {
    let mut b = vec![0xc5, 2, kind, sec];
    b.extend(ip.to_le_bytes());
    for v in n {
        b.extend(v.to_le_bytes());
    }
    b
}
pub fn detect(log: &[u8]) -> bool {
    const LEN: usize = 8 + 4 * SECONDS;
    if log.is_empty() || log.len() % LEN != 0 || log.len() > 24576 {
        return false;
    }
    let mut profiles = std::collections::BTreeMap::new();
    for b in log.chunks_exact(LEN) {
        if b[..2] != [0xc5, 2] || !(1..=39).contains(&b[3]) {
            return false;
        }
        let ip = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let mut n = [0; SECONDS];
        for (v, c) in n.iter_mut().zip(b[8..].chunks_exact(4)) {
            *v = u32::from_le_bytes(c.try_into().unwrap());
        }
        match b[2] {
            1 if b[3] == 39 => {
                if let Some(old) = profiles.insert(ip, n) {
                    if old != n {
                        return false;
                    }
                }
            }
            _ => return false,
        }
    }
    profiles.len() <= 16 && profiles.values().any(matches)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn shape(base: u32, phase: usize) -> [u32; SECONDS] {
        std::array::from_fn(|s| match (s + phase) % 5 {
            0 => 0,
            1 => base * 2,
            _ => base,
        })
    }
    #[test]
    fn rates_phases_and_rounding() {
        for base in [10, 37, 47, 100, 1000] {
            for phase in 0..5 {
                assert!(matches(&shape(base, phase)));
            }
        }
        let mut a = shape(47, 0);
        for s in [8, 9, 16, 32] {
            a[s] -= 1;
        }
        assert!(matches(&a));
        assert!(!matches(&shape(9, 0)));
    }
    #[test]
    fn flexible_boundaries() {
        for pattern in [[15, 170, 75, 100, 125], [15, 230, 125, 100, 75]] {
            assert!(matches(&std::array::from_fn(|s| pattern[s % 5])));
        }
        for pattern in [
            [16, 200, 100, 100, 100],
            [0, 169, 100, 100, 100],
            [0, 231, 100, 100, 100],
            [0, 200, 74, 100, 100],
            [0, 200, 126, 100, 100],
        ] {
            assert!(!matches(&std::array::from_fn(|s| pattern[s % 5])));
        }
    }
    #[test]
    fn near_misses() {
        assert!(!matches(&[47; SECONDS]));
        for pattern in [
            [0, 47, 47, 47, 47],
            [0, 141, 47, 47, 47],
            [0, 47, 94, 47, 47],
            [47, 94, 47, 47, 47],
            [0, 94, 47, 47, 0],
        ] {
            assert!(!matches(&std::array::from_fn(|s| pattern[s % 5])));
        }
        let mut a = [47; SECONDS];
        a[10] = 0;
        a[11] = 94;
        assert!(!matches(&a));
        let mut a = shape(47, 0);
        a[20] = 47;
        assert!(!matches(&a));
    }
    #[test]
    fn five_cycle_duration_boundary() {
        for start in [1, 5, 14] {
            for cycles in [4, 5] {
                let mut n = [47; SECONDS];
                for i in 0..cycles * 5 {
                    n[start + i] = [0, 94, 47, 47, 47][i % 5];
                }
                assert_eq!(matches(&n), cycles == 5, "start={start} cycles={cycles}");
            }
        }
    }
    #[test]
    fn gaps_only_invalidate_overlapping_windows() {
        let mut a = shape(47, 0);
        a[1] = UNKNOWN;
        assert!(matches(&a));
        a[20] = UNKNOWN;
        assert!(!matches(&a));
    }
    #[test]
    fn no_separate_cycle_total_limit() {
        // Median baseline 100, all individual phases valid; totals 395/590.
        for high in [false, true] {
            let mut a = [47; SECONDS];
            for cycle in 0..5 {
                let pat = if cycle == 0 {
                    if high {
                        [15, 200, 125, 125, 125]
                    } else {
                        [0, 170, 75, 75, 75]
                    }
                } else {
                    [0, 200, 100, 100, 100]
                };
                a[5 + cycle * 5..10 + cycle * 5].copy_from_slice(&pat);
            }
            assert!(matches(&a));
        }
    }
    #[test]
    fn log_integrity() {
        let mut b = Vec::new();
        b.extend(record(1, 39, 123, &shape(47, 0)));
        assert!(detect(&b));
        let len = 8 + 4 * SECONDS;
        assert!(!detect(&b[len..]));
        assert!(!detect(&b[..b.len() - 1]));
        b.extend(record(1, 39, 123, &[0; SECONDS]));
        assert!(!detect(&b));
    }
}
