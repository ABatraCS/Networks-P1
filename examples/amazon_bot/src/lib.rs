//! Hypothesis: one constant TCP host among intermittent shoppers in its /24.
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const SECONDS: usize = 39;
pub const UNKNOWN: u32 = u32::MAX;
pub const RECORD_LEN: usize = 180;
pub const MAX_PROFILES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub port: u8,
    pub ip: u32,
    pub multi: u32,
    pub mixed_network: u32,
    pub bytes: u64,
    pub counts: [u32; SECONDS],
}
impl Profile {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![0xa6, 1, 1, self.port];
        b.extend(self.ip.to_le_bytes());
        b.extend(self.multi.to_le_bytes());
        b.extend(self.mixed_network.to_le_bytes());
        b.extend(self.bytes.to_le_bytes());
        for n in self.counts {
            b.extend(n.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Option<Self> {
        if b.len() != RECORD_LEN || b[..3] != [0xa6, 1, 1] || b[3] >= 32 {
            return None;
        }
        let read = |i| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        Some(Self {
            port: b[3],
            ip: read(4),
            multi: read(8),
            mixed_network: read(12),
            bytes: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            counts: std::array::from_fn(|s| read(24 + 4 * s)),
        })
    }
}
pub fn invalid_record() -> Vec<u8> {
    let mut b = vec![0; RECORD_LEN];
    b[..3].copy_from_slice(&[0xa6, 1, 2]);
    b
}

/// All 38 post-startup seconds must be known; at least 36 consecutive seconds must be active and
/// within 5% of the learned median. No literal packet size, IP, rate, or destination.
pub fn constant(p: &Profile) -> bool {
    if p.multi != 0 || p.mixed_network != 0 || p.counts[1..].contains(&UNKNOWN) {
        return false;
    }
    let mut values = p.counts[1..].to_vec();
    values.sort_unstable();
    let median = values[values.len() / 2];
    if median < 10 {
        return false;
    }
    let tolerance = median / 20;
    p.counts[1..].windows(36).any(|window| {
        window
            .iter()
            .all(|&n| n > 0 && n.abs_diff(median) <= tolerance)
    })
}

/// A separate local population has substantial on and off intervals.
/// Require >=12 zero seconds, >=12 active seconds (>=5 packets), and an active
/// interval on each side of a >=4-second silent run. A one-time start/stop fails.
pub fn intermittent(p: &Profile) -> bool {
    let n = &p.counts[1..];
    if p.mixed_network != 0
        || n.contains(&UNKNOWN)
        || n.iter().filter(|&&v| v == 0).count() < 12
        || n.iter().filter(|&&v| v >= 5).count() < 12
    {
        return false;
    }
    (0..=n.len() - 4).any(|s| {
        n[s..s + 4].iter().all(|&v| v == 0)
            && n[..s].iter().any(|&v| v >= 5)
            && n[s + 4..].iter().any(|&v| v >= 5)
    })
}
pub fn matches(profiles: &[Profile]) -> bool {
    profiles.iter().any(|a| {
        constant(a)
            && profiles.iter().any(|b| {
                a.port != b.port && a.ip & 0xffff_ff00 == b.ip & 0xffff_ff00 && intermittent(b)
            })
    })
}
pub fn detect(log: &[u8]) -> bool {
    if log.is_empty() || log.len() % RECORD_LEN != 0 || log.len() > 24576 {
        return false;
    }
    let mut ports = std::collections::BTreeMap::new();
    for b in log.chunks_exact(RECORD_LEN) {
        let Some(p) = Profile::decode(b) else {
            return false;
        };
        if p.multi > 1 || p.mixed_network > 1 {
            return false;
        }
        if let Some(previous) = ports.insert(p.port, p.clone()) {
            if previous != p {
                return false;
            }
        }
    }
    ports.len() <= MAX_PROFILES && matches(&ports.into_values().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(port: u8, ip: u32, counts: [u32; SECONDS]) -> Profile {
        Profile {
            port,
            ip,
            multi: 0,
            mixed_network: 0,
            bytes: 0,
            counts,
        }
    }
    fn pair() -> Vec<Profile> {
        vec![
            p(0, 0x0a0101c8, [47; SECONDS]),
            p(
                1,
                0x0a010151,
                std::array::from_fn(|s| if s % 16 < 8 { 160 } else { 0 }),
            ),
        ]
    }
    fn encoded(ps: &[Profile]) -> Vec<u8> {
        ps.iter().flat_map(Profile::encode).collect()
    }
    #[test]
    fn relationships_and_identity() {
        let ps = pair();
        assert!(matches(&ps));
        let mut x = ps.clone();
        x[1].ip = 0x0a010251;
        assert!(!matches(&x));
        let mut x = ps.clone();
        x[0].multi = 1;
        assert!(!matches(&x));
        let mut x = ps.clone();
        x[1].mixed_network = 1;
        assert!(!matches(&x));
        assert!(!matches(&ps[..1]));
        let mut x = ps.clone();
        x[0].counts[12] = 0;
        assert!(!matches(&x));
        x[0].counts[13] = 0;
        assert!(!matches(&x));
        x[0].counts[14] = 0;
        assert!(!matches(&x));
        let mut x = ps.clone();
        x[1].counts = [160; SECONDS];
        assert!(!matches(&x));
    }
    #[test]
    fn constant_boundaries_and_rates() {
        for rate in [10, 37, 47, 100, 1000] {
            assert!(constant(&p(0, 1, [rate; SECONDS])));
        }
        assert!(!constant(&p(0, 1, [9; SECONDS])));
        for value in [0, 94, 95, 105, 106] {
            for bad_seconds in 1..=3 {
                let mut q = p(0, 1, [100; SECONDS]);
                q.counts[5..5 + bad_seconds].fill(value);
                assert_eq!(constant(&q), (95..=105).contains(&value));
            }
        }
        for start in 1..=3 {
            let mut q = p(0, 1, [0; SECONDS]);
            q.counts[start..start + 36].fill(100);
            assert!(constant(&q));
            q.counts[start + 35] = 0;
            assert!(!constant(&q));
        }
        let mut q = p(0, 1, [100; SECONDS]);
        q.counts[0] = UNKNOWN;
        assert!(constant(&q));
        q.counts[20] = UNKNOWN;
        assert!(!constant(&q));
    }
    #[test]
    fn start_stop_and_short_gaps_are_not_shoppers() {
        assert!(!intermittent(&p(
            0,
            1,
            std::array::from_fn(|s| if s < 20 { 100 } else { 0 })
        )));
        assert!(!intermittent(&p(
            0,
            1,
            std::array::from_fn(|s| if s >= 20 { 100 } else { 0 })
        )));
        assert!(!intermittent(&p(
            0,
            1,
            std::array::from_fn(|s| if s % 4 == 0 { 0 } else { 100 })
        )));
    }
    #[test]
    fn serialization_and_corruption() {
        let log = encoded(&pair());
        assert!(detect(&log));
        assert!(!detect(&[]));
        assert!(!detect(&log[..log.len() - 1]));
        let mut duplicated = log.clone();
        duplicated.extend(&log);
        assert!(detect(&duplicated));
        let mut reordered = pair();
        reordered.reverse();
        assert!(detect(&encoded(&reordered)));
        let mut conflict = pair()[0].clone();
        conflict.counts[5] += 1;
        let mut bad = log.clone();
        bad.extend(conflict.encode());
        assert!(!detect(&bad));
        let mut bad = log.clone();
        bad.extend(invalid_record());
        assert!(!detect(&bad));
        let mut bad = log.clone();
        bad[1] = 2;
        assert!(!detect(&bad));
    }
}
