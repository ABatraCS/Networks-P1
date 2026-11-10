//! Hypothesis: a TCP source at S1 starts late, then sends short periodic bursts.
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

#[derive(Debug, PartialEq, Eq)]
pub struct Evidence {
    pub first_tick: usize,
    pub bursts: Vec<(usize, usize, u64)>,
}

/// All 39 seconds must be covered: missing initial traffic is not silence.
/// The first positive bin starts at 10..=26 seconds. Thereafter require at
/// least three complete bursts, each 0.5..=1.5 seconds of consecutive nonzero
/// bins, with starts 3.5..=4.5 seconds apart and at least 2.5 seconds of quiet
/// between. Each complete burst has more than 30 packets, and all complete
/// burst volumes are within 75..125% of their upper median.
/// Ignore the final cutoff-clipped active run entirely: no width, cadence,
/// quiet-gap or volume check, and no contribution to the three complete bursts.
/// There is no recency requirement: covered silence after the final burst is fine.
pub fn analyze(n: &[u32; BINS]) -> Option<Evidence> {
    if n.contains(&UNKNOWN) {
        return None;
    }
    let first = n.iter().position(|&v| v != 0)?;
    if !(100..=260).contains(&first) {
        return None;
    }
    let mut bursts = Vec::new();
    let mut i = first;
    while i < BINS {
        if n[i] == 0 {
            i += 1;
            continue;
        }
        let start = i;
        let mut total = 0;
        while i < BINS && n[i] != 0 {
            total += n[i] as u64;
            i += 1;
        }
        if i == BINS {
            break;
        }
        if !(5..=15).contains(&(i - start)) || total <= 30 {
            return None;
        }
        bursts.push((start, i, total));
    }
    if bursts.len() < 3 {
        return None;
    }
    if !bursts
        .windows(2)
        .all(|b| (35..=45).contains(&(b[1].0 - b[0].0)) && b[1].0 - b[0].1 >= 25)
    {
        return None;
    }
    let mut volumes: Vec<_> = bursts.iter().map(|b| b.2).collect();
    volumes.sort_unstable();
    let median = volumes[volumes.len() / 2];
    if volumes
        .iter()
        .any(|&v| 4 * v < 3 * median || 4 * v > 5 * median)
    {
        return None;
    }
    Some(Evidence {
        first_tick: first,
        bursts,
    })
}
pub fn matches(n: &[u32; BINS]) -> bool {
    analyze(n).is_some()
}

/// SL v4: same layout, revised burst rule. Older version pairs are incompatible.
pub fn record(kind: u8, ip: u32, n: &[u32; BINS]) -> Option<Vec<u8>> {
    let mut b = vec![0x53, 4, kind];
    b.extend((BINS as u16).to_le_bytes());
    b.extend(ip.to_le_bytes());
    for &v in n {
        let code = if v == UNKNOWN {
            u16::MAX
        } else {
            u16::try_from(v).ok().filter(|&c| c != u16::MAX)?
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
        if b[..3] != [0x53, 4, 1] || u16::from_le_bytes([b[3], b[4]]) != BINS as u16 {
            return false;
        }
        let ip = u32::from_le_bytes(b[5..9].try_into().unwrap());
        let mut n = [UNKNOWN; BINS];
        for (v, c) in n.iter_mut().zip(b[9..].chunks_exact(2)) {
            let code = u16::from_le_bytes(c.try_into().unwrap());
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
pub(crate) mod tests {
    use super::*;
    pub fn shape(start: usize, width: usize, period: usize, rate: u32) -> [u32; BINS] {
        std::array::from_fn(|i| {
            if i >= start && (i - start) % period < width {
                rate
            } else {
                0
            }
        })
    }
    #[test]
    fn late_periodic_sources_and_rates() {
        for start in [100, 120, 160, 195, 199, 200, 201, 240, 260] {
            for rate in [4, 5, 50, 5000] {
                assert!(matches(&shape(start, 10, 40, rate)), "start={start}");
            }
        }
    }
    #[test]
    fn negatives_and_missing_evidence() {
        for start in [0, 50, 99, 270, 300] {
            assert!(!matches(&shape(start, 10, 40, 6)));
        }
        for period in [20, 30, 50, 80] {
            assert!(!matches(&shape(200, 10, period, 6)));
        }
        for width in [1, 4, 16, 30, 40] {
            assert!(!matches(&shape(200, width, 40, 6)));
        }
        for tick in [0, 50, 200, 389] {
            let mut n = shape(200, 10, 40, 6);
            n[tick] = UNKNOWN;
            assert!(!matches(&n));
        }
        let mut n = shape(200, 10, 40, 6);
        n[20] = 1;
        assert!(!matches(&n));
        let mut n = shape(200, 10, 40, 6);
        n[320..].fill(0);
        assert!(matches(&n));
        assert!(!matches(&[0; BINS]));
    }
    #[test]
    fn volume_bounds() {
        for (rate, want) in [(2, false), (3, false), (5, true), (6, false)] {
            let mut n = shape(200, 10, 40, 4);
            n[240..250].fill(rate);
            assert_eq!(matches(&n), want);
        }
    }
    #[test]
    fn strict_minimum_volume_and_ignored_final_run() {
        for (total, want) in [(29, false), (30, false), (31, true), (32, true)] {
            let mut n = shape(200, 10, 40, 3);
            for start in (200..380).step_by(40) {
                for i in 0..10 {
                    n[start + i] = total / 10 + u32::from(i < (total % 10) as usize);
                }
            }
            assert_eq!(matches(&n), want, "{total} packets");
        }
        for (start, rate) in [(311, 1), (330, 5000), (389, 1)] {
            let mut n = shape(200, 10, 40, 6);
            n[310..].fill(0);
            n[start..].fill(rate);
            assert!(matches(&n), "ignored tail at {start}");
        }
        let mut n = shape(200, 10, 40, 6);
        n[270..].fill(5000);
        assert!(!matches(&n)); // Only two complete bursts remain.
    }
    #[test]
    fn minimum_quiet_gap_is_twenty_five_bins() {
        for (gap, want) in [(24, false), (25, true), (26, true)] {
            assert_eq!(matches(&shape(200, 35 - gap, 35, 40)), want, "gap {gap}");
        }
        let mut n = shape(200, 10, 35, 40);
        n[210] = 40; // Only the first quiet gap shrinks from 25 to 24.
        assert!(!matches(&n));
    }
    #[test]
    fn early_terminal_silence_is_allowed_after_three_bursts() {
        for count in [2, 3, 4] {
            let mut n = shape(100, 10, 40, 6);
            let end = 100 + (count - 1) * 40 + 10;
            n[end..].fill(0);
            assert_eq!(matches(&n), count >= 3, "{count} complete bursts");
        }
    }
    #[test]
    fn wire_integrity_and_limits() {
        let n = shape(200, 10, 40, 6);
        let good = record(1, 123, &n).unwrap();
        assert_eq!(good.len(), 789);
        assert!(detect(&good));
        assert!(!detect(&good[..788]));
        assert!(!detect(&[]));
        assert!(detect(&[good.clone(), good.clone()].concat()));
        assert!(!detect(
            &[good.clone(), record(1, 123, &[0; BINS]).unwrap()].concat()
        ));
        assert!(!detect(
            &[good.clone(), record(2, 0, &[0; BINS]).unwrap()].concat()
        ));
        let mut bad = good;
        bad[0] = 0xc5;
        assert!(!detect(&bad));
        let profiles: Vec<u8> = (0..16).flat_map(|ip| record(1, ip, &n).unwrap()).collect();
        assert!(detect(&profiles));
        assert!(!detect(&[profiles, record(1, 17, &n).unwrap()].concat()));
        let mut n = n;
        n[0] = 65535;
        assert!(record(1, 0, &n).is_none());
    }
}
