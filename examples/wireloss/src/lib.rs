//! Direct cumulative packet counters for the S11-S12 link.
use std::collections::BTreeMap;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
#[cfg(feature = "legacy")]
pub mod legacy;
pub const FRAME: usize = 56;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub side: u8,
    pub port: u8,
    pub invalid: bool,
    pub sec: u32,
    pub at_ms: u32,
    /// Offered Data, offered ACK, received Data, received ACK.
    pub counts: [u64; 4],
    pub drops: u64,
}
impl Snapshot {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = b"WLP2".to_vec();
        b.extend([self.side, self.port, self.invalid as u8, 0]);
        b.extend(self.sec.to_le_bytes());
        b.extend(self.at_ms.to_le_bytes());
        for n in self.counts {
            b.extend(n.to_le_bytes());
        }
        b.extend(self.drops.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8]) -> Option<Vec<Self>> {
        if b.len() % FRAME != 0 {
            return None;
        }
        b.chunks_exact(FRAME)
            .map(|c| {
                if &c[..4] != b"WLP2"
                    || ![11, 12].contains(&c[4])
                    || c[5] >= 8
                    || c[6] > 1
                    || c[7] != 0
                {
                    return None;
                }
                let u32at = |i| u32::from_le_bytes(c[i..i + 4].try_into().unwrap());
                let u64at = |i| u64::from_le_bytes(c[i..i + 8].try_into().unwrap());
                let sec = u32at(8);
                let at_ms = u32at(12);
                if !(1..=39).contains(&sec) || at_ms.abs_diff(sec * 1000) > 20 {
                    return None;
                }
                let counts = std::array::from_fn(|i| u64at(16 + 8 * i));
                let drops = u64at(48);
                // Impossible in a 40-second experiment; bounds arithmetic too.
                if counts.iter().chain([&drops]).any(|n| *n > 1_000_000_000) {
                    return None;
                }
                Some(Self {
                    side: c[4],
                    port: c[5],
                    invalid: c[6] != 0,
                    sec,
                    at_ms,
                    counts,
                    drops,
                })
            })
            .collect()
    }
}
#[derive(Debug)]
pub struct Interval {
    pub from: u8,
    pub start: u32,
    pub stop: u32,
    pub offered: u64,
    pub received: u64,
    pub drops: u64,
    pub missing: u64,
}
/// Three fixed disjoint ten-second intervals; no packet size or ACK ratio assumptions.
pub fn analyze(log: &[u8]) -> Option<Vec<Interval>> {
    let rows = Snapshot::decode(log)?;
    let mut map = BTreeMap::new();
    for r in rows {
        if let Some(old) = map.insert((r.side, r.sec), r.clone()) {
            if old != r {
                return None;
            }
        }
    }
    for side in [11, 12] {
        let mut prev: Option<&Snapshot> = None;
        for ((s, _), r) in &map {
            if *s != side {
                continue;
            }
            if r.invalid {
                return None;
            }
            if let Some(p) = prev {
                if r.port != p.port
                    || r.drops < p.drops
                    || r.counts.iter().zip(p.counts).any(|(n, o)| *n < o)
                {
                    return None;
                }
            }
            prev = Some(r);
        }
    }
    let mut result = vec![];
    for start in [2, 12, 22] {
        let stop = start + 10;
        let (a, b, c, d) = (
            map.get(&(11, start))?,
            map.get(&(11, stop))?,
            map.get(&(12, start))?,
            map.get(&(12, stop))?,
        );
        if a.at_ms.abs_diff(c.at_ms) > 10 || b.at_ms.abs_diff(d.at_ms) > 10 {
            return None;
        }
        for (from, near0, near1, far0, far1) in [(11, a, b, c, d), (12, c, d, a, b)] {
            let offered = (near1.counts[0] - near0.counts[0]) + (near1.counts[1] - near0.counts[1]);
            let received = (far1.counts[2] - far0.counts[2]) + (far1.counts[3] - far0.counts[3]);
            let drops = near1.drops - near0.drops;
            result.push(Interval {
                from,
                start,
                stop,
                offered,
                received,
                drops,
                missing: offered.saturating_sub(received).saturating_sub(drops),
            });
        }
    }
    Some(result)
}
pub fn detect(log: &[u8]) -> bool {
    let Some(rows) = analyze(log) else {
        return false;
    };
    for side in [11, 12] {
        let r: Vec<_> = rows.iter().filter(|r| r.from == side).collect();
        // Queue-drop telemetry includes controls, so reject any drops instead
        // of attributing that counter to a packet class it cannot identify.
        if r.iter().any(|r| {
            r.offered < 400
                || r.drops != 0
                || r.received > r.offered
                || r.missing * 100 < r.offered * 2
                || r.missing * 100 > r.offered * 10
        }) {
            return false;
        }
        // Loss fractions across intervals may differ by at most 4 percentage points.
        for a in &r {
            for b in &r {
                if (a.missing * b.offered).abs_diff(b.missing * a.offered) * 100
                    > 4 * a.offered * b.offered
                {
                    return false;
                }
            }
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(loss: [u64; 3]) -> Vec<Snapshot> {
        let mut v = vec![];
        for side in [11, 12] {
            let mut rx = 1000;
            let mut tx = 1000;
            for (i, sec) in [2, 12, 22, 32].into_iter().enumerate() {
                if i > 0 {
                    tx += 10000;
                    rx += 10000 - loss[i - 1];
                }
                v.push(Snapshot {
                    side,
                    port: 1,
                    invalid: false,
                    sec,
                    at_ms: sec * 1000,
                    counts: [tx, 0, rx, 0],
                    drops: 0,
                });
            }
        }
        v
    }
    fn bytes(v: &[Snapshot]) -> Vec<u8> {
        v.iter().flat_map(Snapshot::encode).collect()
    }
    #[test]
    fn persistent() {
        assert!(detect(&bytes(&fixture([500, 500, 500]))));
        assert!(detect(&bytes(&fixture([400, 600, 500]))));
    }
    #[test]
    fn clean_outage_intermittent() {
        for loss in [[0, 0, 0], [1500, 0, 0], [0, 1500, 0], [200, 900, 200]] {
            assert!(!detect(&bytes(&fixture(loss))));
        }
    }
    #[test]
    fn packet_classes_independent() {
        let mut v = fixture([500; 3]);
        for r in &mut v {
            r.counts[1] = r.counts[0];
            r.counts[0] = 0;
        }
        assert!(detect(&bytes(&v)));
    }
    #[test]
    fn missing_boundary() {
        let mut v = fixture([500; 3]);
        v.pop();
        assert!(!detect(&bytes(&v)));
    }
    #[test]
    fn lost_intermediate_reports_ok() {
        assert!(detect(&bytes(&fixture([500; 3]))));
    }
    #[test]
    fn truncate_and_conflict() {
        let v = fixture([500; 3]);
        let mut b = bytes(&v);
        b.pop();
        assert!(!detect(&b));
        let mut v = v;
        let mut r = v[0].clone();
        r.counts[0] += 1;
        v.push(r);
        assert!(!detect(&bytes(&v)));
    }
    #[test]
    fn duplicates_ok() {
        let mut v = fixture([500; 3]);
        v.extend(v.clone());
        assert!(detect(&bytes(&v)));
    }
    #[test]
    fn queue_drops() {
        let mut v = fixture([500; 3]);
        for r in &mut v {
            r.drops = r.sec as u64;
        }
        assert!(!detect(&bytes(&v)));
    }
    #[test]
    fn skew_and_reset() {
        let mut v = fixture([500; 3]);
        v[0].at_ms += 15;
        assert!(!detect(&bytes(&v)));
        v = fixture([500; 3]);
        v[1].counts[0] = 0;
        assert!(!detect(&bytes(&v)));
    }
    #[test]
    fn fixed_inflight_count_not_loss() {
        let mut v = fixture([0; 3]);
        for r in &mut v {
            r.counts[2] -= 500;
        }
        assert!(!detect(&bytes(&v)));
    }
    #[test]
    fn one_way_loss() {
        let mut v = fixture([500; 3]);
        for r in &mut v {
            if r.side == 11 {
                r.counts[2] = r.counts[0];
            }
        }
        assert!(!detect(&bytes(&v)));
    }
}
