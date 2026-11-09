//! Demonstrated throughput minus average throughput on a measured uncongested path.
use std::collections::BTreeMap;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const N: usize = 36;
pub const PROFILE: usize = 32 + N * 32;
pub const HALF: usize = PROFILE / 2;
pub const FRAME: usize = HALF + 8;
pub const MAX: usize = 4;
/// Shared capacity fraction for local report filtering and the paired peak test.
pub const PEAK_CAPACITY_FRACTION: f64 = 0.9;
pub const MAX_PATH_LOAD: f64 = 0.7;
pub const MAX_AVERAGE_FRACTION: f64 = 0.5;
pub const MIN_ACTIVE_INTERVALS: usize = 8;
#[derive(Clone, Debug)]
pub struct Profile {
    pub side: u8,
    pub slot: u8,
    pub src: u32,
    pub dst: u32,
    pub host: u16,
    pub link: u16,
    pub host_cap: u64,
    pub link_cap: u64,
    // Actual cutoff ms, TCP pair bytes, host RX/TX, link RX/TX, cumulative host/link drops.
    pub rows: [[u32; 8]; N],
}
impl Profile {
    pub fn encode(&self) -> Vec<Vec<u8>> {
        let mut b = Vec::new();
        b.extend(self.src.to_le_bytes());
        b.extend(self.dst.to_le_bytes());
        b.extend(self.host.to_le_bytes());
        b.extend(self.link.to_le_bytes());
        b.extend(self.host_cap.to_le_bytes());
        b.extend(self.link_cap.to_le_bytes());
        b.extend([0; 4]);
        for r in self.rows {
            for v in r {
                b.extend(v.to_le_bytes());
            }
        }
        b.chunks_exact(HALF)
            .enumerate()
            .map(|(part, c)| {
                let mut frame = b"SHC1".to_vec();
                frame.extend([self.side, self.slot, part as u8, 0]);
                frame.extend(c);
                frame
            })
            .collect()
    }
    pub fn parse(side: u8, slot: u8, b: &[u8]) -> Option<Self> {
        if b.len() != PROFILE || b[28..32] != [0; 4] {
            return None;
        }
        let u32at = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let p = Self {
            side,
            slot,
            src: u32at(0),
            dst: u32at(4),
            host: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            link: u16::from_le_bytes(b[10..12].try_into().unwrap()),
            host_cap: u64::from_le_bytes(b[12..20].try_into().unwrap()),
            link_cap: u64::from_le_bytes(b[20..28].try_into().unwrap()),
            rows: std::array::from_fn(|i| std::array::from_fn(|j| u32at(32 + i * 32 + j * 4))),
        };
        if p.host != 100 + slot as u16
            || p.link >= 100
            || p.src == p.dst
            || [p.host_cap, p.link_cap]
                .iter()
                .any(|c| *c == 0 || *c > 1_000_000_000)
        {
            return None;
        }
        for (i, r) in p.rows.iter().enumerate() {
            if r[0].abs_diff((i as u32 + 1) * 1000) > 20 {
                return None;
            }
            if i > 0 && (r[0] <= p.rows[i - 1][0] || (1..8).any(|j| r[j] < p.rows[i - 1][j])) {
                return None;
            }
        }
        Some(p)
    }
    pub fn rates(&self, i: usize) -> [f64; 5] {
        let dt = (self.rows[i + 1][0] - self.rows[i][0]) as f64 / 1000.;
        std::array::from_fn(|j| (self.rows[i + 1][j + 1] - self.rows[i][j + 1]) as f64 * 8. / dt)
    }
    pub fn no_drops(&self, i: usize) -> bool {
        (6..8).all(|j| self.rows[i + 1][j] == self.rows[i][j])
    }
    pub fn has_spare_capacity(&self, i: usize) -> bool {
        let rates = self.rates(i);
        rates[1..3]
            .iter()
            .all(|r| *r <= MAX_PATH_LOAD * self.host_cap as f64)
            && rates[3..5]
                .iter()
                .all(|r| *r <= MAX_PATH_LOAD * self.link_cap as f64)
    }
    pub fn peak(&self) -> f64 {
        (0..N - 2)
            .map(|i| {
                (self.rows[i + 2][1] - self.rows[i][1]) as f64 * 8000.
                    / (self.rows[i + 2][0] - self.rows[i][0]) as f64
            })
            .fold(0., f64::max)
    }
}
pub fn invalid(side: u8) -> Vec<u8> {
    let mut b = vec![0; FRAME];
    b[..4].copy_from_slice(b"SHC1");
    b[4] = side;
    b[7] = 1;
    b
}
pub fn profiles(log: &[u8]) -> Option<Vec<Profile>> {
    if log.is_empty() || log.len() % FRAME != 0 || log.len() > 24576 {
        return None;
    }
    let mut parts = BTreeMap::new();
    for b in log.chunks_exact(FRAME) {
        if &b[..4] != b"SHC1" || ![7, 12].contains(&b[4]) || b[5] >= 64 || b[6] > 1 || b[7] != 0 {
            return None;
        }
        if let Some(old) = parts.insert((b[4], b[5], b[6]), &b[8..]) {
            if old != &b[8..] {
                return None;
            }
        }
    }
    let mut result = Vec::new();
    for (&(side, slot, part), a) in &parts {
        if part != 0 {
            continue;
        }
        let Some(b) = parts.get(&(side, slot, 1)) else {
            continue;
        };
        let bytes = [*a, *b].concat();
        result.push(Profile::parse(side, slot, &bytes)?);
    }
    for side in [7, 12] {
        if result.iter().filter(|p| p.side == side).count() > MAX {
            return None;
        }
    }
    Some(result)
}
#[derive(Debug)]
pub struct Evidence {
    pub src: u32,
    pub dst: u32,
    pub peak_bps: f64,
    pub average_bps: f64,
    pub gap_bps: f64,
    pub active_clean_intervals: usize,
    pub matched: bool,
}
pub fn compare(a: &Profile, b: &Profile) -> Option<Evidence> {
    if a.side != 7
        || b.side != 12
        || (a.src, a.dst) != (b.src, b.dst)
        || a.rows
            .iter()
            .zip(&b.rows)
            .any(|(a, b)| a[0].abs_diff(b[0]) > 10)
    {
        return None;
    }
    let cap = a.host_cap.min(b.host_cap).min(a.link_cap).min(b.link_cap) as f64;
    // Same two-second interval at both ends; one brief spike cannot establish capability.
    let peak = (0..N - 2)
        .filter_map(|i| {
            if !(i..i + 2).all(|j| a.no_drops(j) && b.no_drops(j)) {
                return None;
            }
            let x = (a.rows[i + 2][1] - a.rows[i][1]) as f64 * 8000.
                / (a.rows[i + 2][0] - a.rows[i][0]) as f64;
            let y = (b.rows[i + 2][1] - b.rows[i][1]) as f64 * 8000.
                / (b.rows[i + 2][0] - b.rows[i][0]) as f64;
            Some(x.min(y))
        })
        .fold(0., f64::max);
    let mut count = 0;
    let mut bits = 0.;
    let mut duration = 0.;
    for i in 0..N - 1 {
        let x = a.rates(i);
        let clean = x[0] > 0.
            && a.no_drops(i)
            && b.no_drops(i)
            && a.has_spare_capacity(i)
            && b.has_spare_capacity(i);
        if clean {
            count += 1;
            let dt = (a.rows[i + 1][0] - a.rows[i][0]) as f64 / 1000.;
            bits += x[0] * dt;
            duration += dt;
        }
    }
    let avg = if duration > 0. { bits / duration } else { 0. };
    Some(Evidence {
        src: a.src,
        dst: a.dst,
        peak_bps: peak,
        average_bps: avg,
        gap_bps: peak - avg,
        active_clean_intervals: count,
        matched: peak >= PEAK_CAPACITY_FRACTION * cap
            && count >= MIN_ACTIVE_INTERVALS
            && avg <= MAX_AVERAGE_FRACTION * peak,
    })
}
pub fn analyze(log: &[u8]) -> Option<Vec<Evidence>> {
    let p = profiles(log)?;
    let mut out = vec![];
    for a in p.iter().filter(|p| p.side == 7) {
        for b in p.iter().filter(|p| p.side == 12) {
            if let Some(e) = compare(a, b) {
                out.push(e);
            }
        }
    }
    Some(out)
}
pub fn detect(log: &[u8]) -> bool {
    analyze(log).is_some_and(|v| v.iter().any(|e| e.matched))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Profile, Profile) {
        let mut p = Profile {
            side: 7,
            slot: 0,
            src: 17,
            dst: 19,
            host: 100,
            link: 0,
            host_cap: 10_000_000,
            link_cap: 10_000_000,
            rows: [[0; 8]; N],
        };
        let mut sum = 0;
        for i in 0..N {
            sum += if i % 16 >= 12 { 1_200_000 } else { 80_000 };
            p.rows[i] = [(i as u32 + 1) * 1000, sum, sum, 0, 0, sum, 0, 0];
        }
        let mut q = p.clone();
        q.side = 12;
        for r in &mut q.rows {
            r[2] = 0;
            r[3] = r[1];
            r[4] = r[1];
            r[5] = 0;
        }
        (p, q)
    }
    fn log(a: &Profile, b: &Profile) -> Vec<u8> {
        [a.encode(), b.encode()].concat().concat()
    }
    #[test]
    fn relative_gap_and_identity() {
        let (a, b) = fixture();
        let e = compare(&a, &b).unwrap();
        assert!(e.matched);
        assert_eq!(e.peak_bps, 9_600_000.);
        assert_eq!(e.average_bps, 640_000.);
        assert_eq!(e.gap_bps, 8_960_000.);
        assert!(detect(&log(&a, &b)));
        let mut b = b;
        b.src += 1;
        assert!(!detect(&log(&a, &b)));
    }
    #[test]
    fn paired_peak_requires_ninety_percent() {
        // Exercise the detector directly so local report filtering cannot hide
        // an incorrect paired peak floor. All other conditions still qualify.
        for (rate, want) in [(8_999_000u64, false), (9_000_000, true), (9_001_000, true)] {
            let (mut a, mut b) = fixture();
            for p in [&mut a, &mut b] {
                for row in &mut p.rows {
                    for value in &mut row[1..6] {
                        *value = (*value as u64 * rate / 9_600_000) as u32;
                    }
                }
            }
            assert_eq!(detect(&log(&a, &b)), want, "peak {rate}");
        }
    }
    #[test]
    fn low_rate_needs_no_floor_band_or_streak() {
        // Peaks remain 9.6 Mbps. Active clean traffic can be tiny, or above
        // the old 25% band; its mean alone determines underuse.
        for low in [1_000u32, 400_000] {
            let (mut a, mut b) = fixture();
            let mut sum = 0;
            for i in 0..N {
                sum += if i % 16 >= 12 { 1_200_000 } else { low };
                a.rows[i] = [(i as u32 + 1) * 1000, sum, sum, 0, 0, sum, 0, 0];
                b.rows[i] = [(i as u32 + 1) * 1000, sum, 0, sum, sum, 0, 0, 0];
            }
            assert!(detect(&log(&a, &b)), "low bytes/s {low}");
        }
    }
    #[test]
    fn congestion_every_path_direction_and_drops() {
        for side in [7, 12] {
            for column in 2..8 {
                let (mut a, mut b) = fixture();
                let p = if side == 7 { &mut a } else { &mut b };
                for (i, r) in p.rows.iter_mut().enumerate() {
                    r[column] = (i as u32 + 1) * if column < 6 { 1_000_000 } else { 1 };
                }
                assert!(!detect(&log(&a, &b)), "side{side} col{column}");
            }
        }
    }
    #[test]
    fn telemetry_integrity() {
        let (a, b) = fixture();
        let good = log(&a, &b);
        assert!(!detect(&good[..good.len() - 1]));
        assert!(!detect(&[]));
        assert!(detect(&[good.clone(), good.clone()].concat()));
        let mut bad = good.clone();
        bad[20] ^= 1;
        assert!(!detect(&[good.clone(), bad].concat()));
        assert!(!detect(&[good.clone(), invalid(7)].concat()));
        assert!(!detect(&good[..FRAME * 2]));
        let mut b = b;
        b.rows[9][0] += 11;
        assert!(!detect(&log(&a, &b)));
    }
    #[test]
    fn silence_and_steady_are_not_underuse() {
        for zero in [false, true] {
            let (mut a, mut b) = fixture();
            for p in [&mut a, &mut b] {
                let mut sum = 0;
                for (i, r) in p.rows.iter_mut().enumerate() {
                    sum += if zero && i % 16 < 12 { 0 } else { 800_000 };
                    r[1] = sum;
                    for j in 2..6 {
                        if r[j] != 0 {
                            r[j] = sum;
                        }
                    }
                }
            }
            assert!(!detect(&log(&a, &b)));
        }
    }
}
#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn profile_parser_rejects_bad_timing_capacity_and_resets() {
        let mut p = Profile {
            side: 7,
            slot: 0,
            src: 1,
            dst: 2,
            host: 100,
            link: 3,
            host_cap: 10_000_000,
            link_cap: 10_000_000,
            rows: std::array::from_fn(|i| {
                [(i as u32 + 1) * 1000, 100 * i as u32, 0, 0, 0, 0, 0, 0]
            }),
        };
        let valid = p.encode().concat();
        assert!(profiles(&valid).is_some());
        p.rows[9][0] += 21;
        assert!(profiles(&p.encode().concat()).is_none());
        p.rows[9][0] -= 21;
        p.rows[9][1] = 0;
        assert!(profiles(&p.encode().concat()).is_none());
        p.rows[9][1] = 900;
        p.host_cap = 0;
        assert!(profiles(&p.encode().concat()).is_none());
    }
}
