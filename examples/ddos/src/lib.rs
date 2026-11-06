//! A bounded S2 measurement of distributed, destination-concentrated UDP bursts.
use std::collections::{BTreeMap, BTreeSet};
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);

pub const SECONDS: usize = 39;
pub const MAX_DESTINATIONS: usize = 16;
pub const SLOTS: usize = 256;
pub const MIN_SOURCE_PPS: u32 = 5;
pub const MAX_LOG: usize = SECONDS * (8 + MAX_DESTINATIONS * 20);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub packets: u32,
    pub bytes: u32,
    pub active_sources: u32,
    pub largest_source: u32,
}
pub type Snapshot = BTreeMap<u32, Stats>;

pub fn encode(second: u8, snapshot: &Snapshot) -> Vec<u8> {
    assert!(snapshot.len() <= MAX_DESTINATIONS);
    let mut out = vec![0xd6, 1, 1, second, snapshot.len() as u8, 0, 0, 0];
    for (&dst, s) in snapshot {
        for n in [dst, s.packets, s.bytes, s.active_sources, s.largest_source] {
            out.extend(n.to_le_bytes());
        }
    }
    out
}
pub fn invalid_record() -> Vec<u8> {
    vec![0xd6, 1, 2, 0, 0, 0, 0, 0]
}

/// Missing snapshots stay unknown. Absence of a destination in a complete
/// snapshot means zero: the logger enumerates all occupied exact pair slots.
pub fn decode(log: &[u8]) -> Option<BTreeMap<u8, Snapshot>> {
    // Allow one duplicate copy of the entire maximum log, but bound parser work.
    if log.len() > 2 * MAX_LOG {
        return None;
    }
    let mut snapshots = BTreeMap::new();
    let mut destinations = BTreeSet::new();
    let mut at = 0;
    while at < log.len() {
        let h = log.get(at..at + 8)?;
        if h[..3] != [0xd6, 1, 1]
            || h[3] >= SECONDS as u8
            || h[4] as usize > MAX_DESTINATIONS
            || h[5..] != [0, 0, 0]
        {
            return None;
        }
        let end = at + 8 + h[4] as usize * 20;
        let data = log.get(at + 8..end)?;
        let mut snapshot = Snapshot::new();
        for row in data.chunks_exact(20) {
            let n: [u32; 5] = std::array::from_fn(|i| {
                u32::from_le_bytes(row[i * 4..i * 4 + 4].try_into().unwrap())
            });
            let s = Stats {
                packets: n[1],
                bytes: n[2],
                active_sources: n[3],
                largest_source: n[4],
            };
            if s.active_sources > SLOTS as u32
                || s.active_sources > s.packets / MIN_SOURCE_PPS
                || s.largest_source > s.packets
                || s.bytes < s.packets
                || (s.packets == 0 && (s.bytes != 0 || s.largest_source != 0))
                || (s.packets > 0 && s.largest_source == 0)
                || snapshot.insert(n[0], s).is_some()
            {
                return None;
            }
            destinations.insert(n[0]);
        }
        if destinations.len() > MAX_DESTINATIONS {
            return None;
        }
        if let Some(old) = snapshots.insert(h[3], snapshot.clone()) {
            if old != snapshot {
                return None;
            }
        }
        at = end;
    }
    Some(snapshots)
}

/// The lower quartile is learned from all 38 post-startup seconds. The chosen
/// thresholds describe this local hypothesis, not a published egg definition.
pub fn qualifying(s: Stats, baseline: u32) -> bool {
    s.packets as u64 >= baseline as u64 + 500
        && s.packets as u64 >= 4 * baseline as u64
        && s.active_sources >= 8
        && 2 * s.largest_source as u64 <= s.packets as u64
        && s.bytes as u64 <= 256 * s.packets as u64
}

pub fn detect(log: &[u8]) -> bool {
    let Some(snapshots) = decode(log) else {
        return false;
    };
    if !(1..SECONDS as u8).all(|s| snapshots.contains_key(&s)) {
        return false;
    }
    let destinations: BTreeSet<_> = snapshots.values().flat_map(|s| s.keys().copied()).collect();
    destinations.into_iter().any(|dst| {
        let series: Vec<_> = (1..SECONDS as u8)
            .map(|s| snapshots[&s].get(&dst).copied().unwrap_or_default())
            .collect();
        let mut counts: Vec<_> = series.iter().map(|s| s.packets).collect();
        counts.sort_unstable();
        let baseline = counts[counts.len() / 4];
        series
            .windows(5)
            .any(|w| w.iter().all(|&s| qualifying(s, baseline)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn log(burst: std::ops::Range<usize>, sources: u32, largest: u32) -> Vec<u8> {
        (0..SECONDS)
            .flat_map(|i| {
                let s = if burst.contains(&i) {
                    Stats {
                        packets: 1000,
                        bytes: 64000,
                        active_sources: sources,
                        largest_source: largest,
                    }
                } else {
                    Stats::default()
                };
                encode(i as u8, &BTreeMap::from([(123, s)]))
            })
            .collect()
    }
    #[test]
    fn distribution_and_duration() {
        assert!(detect(&log(15..30, 20, 50)));
        assert!(!detect(&log(15..30, 1, 1000)));
        assert!(!detect(&log(15..30, 20, 900)));
        assert!(!detect(&log(15..19, 20, 50)));
        assert!(!detect(&log(0..39, 20, 50)));
    }
    #[test]
    fn strict_measurement_and_duplicates() {
        let data = log(15..30, 20, 50);
        assert!(detect(&[data.clone(), data.clone()].concat()));
        assert!(!detect(&data[..data.len() - 1]));
        let mut rows: Vec<_> = data.chunks_exact(28).collect();
        rows.remove(20);
        assert!(!detect(&rows.concat()));
        assert!(!detect(&[data, invalid_record()].concat()));
    }
}
