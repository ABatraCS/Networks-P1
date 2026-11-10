//! S6 -> S7: repeated queue refusals despite low one-second offered load.
pub const FRAME: usize = 44;
#[derive(Clone, Debug)]
pub struct Sample {
    pub sec: u32,
    pub port: u16,
    pub peer: u16,
    pub capacity: u64,
    pub time: u64,
    pub bytes: u64,
    pub drops: u64,
}
impl Sample {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = b"CAM1".to_vec();
        b.extend(self.sec.to_le_bytes());
        b.extend(self.port.to_le_bytes());
        b.extend(self.peer.to_le_bytes());
        for x in [self.capacity, self.time, self.bytes, self.drops] {
            b.extend(x.to_le_bytes());
        }
        b
    }
}
pub fn samples(log: &[u8]) -> Option<Vec<Sample>> {
    if log.len() > 31 * FRAME || log.len() % FRAME != 0 {
        return None;
    }
    let mut out = Vec::new();
    for b in log.chunks_exact(FRAME) {
        if &b[..4] != b"CAM1" {
            return None;
        }
        let u64at = |p| u64::from_le_bytes(b[p..p + 8].try_into().unwrap());
        let s = Sample {
            sec: u32::from_le_bytes(b[4..8].try_into().unwrap()),
            port: u16::from_le_bytes(b[8..10].try_into().unwrap()),
            peer: u16::from_le_bytes(b[10..12].try_into().unwrap()),
            capacity: u64at(12),
            time: u64at(20),
            bytes: u64at(28),
            drops: u64at(36),
        };
        if !(2..=32).contains(&s.sec)
            || s.peer != 7
            || s.port >= 256
            || s.capacity == 0
            || s.time / 1_000_000_000 != s.sec as u64
        {
            return None;
        }
        out.push(s);
    }
    for w in out.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if b.sec <= a.sec || b.time <= a.time {
            return None;
        }
    }
    Some(out)
}
pub fn qualifying(log: &[u8]) -> Option<usize> {
    let rows = samples(log)?;
    Some(
        rows.windows(2)
            .filter(|w| {
                let (a, b) = (&w[0], &w[1]);
                // Missing seconds are unknown, never bridged or counted as zero.
                // A reset or metadata change invalidates only this interval.
                if b.sec != a.sec + 1
                    || a.port != b.port
                    || a.capacity != b.capacity
                    || b.bytes < a.bytes
                    || b.drops < a.drops
                {
                    return false;
                }
                let bytes = (b.bytes - a.bytes) as u128;
                b.drops - a.drops >= 10
                    && bytes > 0
                    && bytes * 8 * 1_000_000_000 * 100
                        <= a.capacity as u128 * (b.time - a.time) as u128 * 70
            })
            .count(),
    )
}
pub fn detect(log: &[u8]) -> bool {
    qualifying(log).is_some_and(|n| n >= 20)
}
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    fn log(bytes: u64, drops: u64, active: u32) -> Vec<u8> {
        (2..=32)
            .flat_map(|sec| {
                Sample {
                    sec,
                    port: 2,
                    peer: 7,
                    capacity: 10_000_000,
                    time: sec as u64 * 1_000_000_000,
                    bytes: bytes * (sec - 2) as u64,
                    drops: drops * (sec - 2).min(active) as u64,
                }
                .encode()
            })
            .collect()
    }
    #[test]
    fn exact_boundaries() {
        assert!(detect(&log(875_000, 10, 20)));
        assert!(!detect(&log(875_001, 10, 20)));
        assert!(!detect(&log(875_000, 9, 30)));
        assert!(!detect(&log(875_000, 10, 19)));
        assert!(!detect(&log(0, 10, 30)));
    }
    #[test]
    fn malformed_records_reject() {
        let good = log(300_000, 100, 30);
        assert!(!detect(&good[..good.len() - 1]));
        for offset in [0, 4, 10, FRAME + 8] {
            let mut bad = good.clone();
            bad[offset..offset + 2].fill(255);
            assert!(!detect(&bad), "offset {offset}");
        }
        let mut bad = good.clone();
        bad[12..20].fill(0);
        assert!(!detect(&bad));
        let mut bad = good.clone();
        bad[20..28].fill(255);
        assert!(!detect(&bad));
    }
    #[test]
    fn missing_and_late_snapshots_are_allowed() {
        let good = log(300_000, 100, 30);
        // A missing interior snapshot removes two intervals, not the whole run.
        let mut gap = good.clone();
        gap.drain(10 * FRAME..11 * FRAME);
        assert_eq!(qualifying(&gap), Some(28));
        assert!(detect(&gap));
        assert!(detect(&good[..21 * FRAME])); // Exactly 20 measured intervals.
        assert!(!detect(&good[..20 * FRAME]));
        let mut late = good.clone();
        for b in late.chunks_exact_mut(FRAME) {
            let t = u64::from_le_bytes(b[20..28].try_into().unwrap()) + 250_000_000;
            b[20..28].copy_from_slice(&t.to_le_bytes());
        }
        assert!(detect(&late));
        // Actual elapsed time matters: 875 KB in 0.75 s exceeds 70%.
        let mut short = log(875_000, 10, 20);
        short[20..28].copy_from_slice(&2_250_000_000u64.to_le_bytes());
        assert!(!detect(&short));
    }
    #[test]
    fn invalid_intervals_do_not_invent_evidence() {
        let good = log(300_000, 100, 19);
        let mut gap = good.clone();
        gap.drain(10 * FRAME..11 * FRAME);
        assert!(!detect(&gap));
        for offset in [FRAME + 28, FRAME + 36] {
            let mut reset = good.clone();
            reset[offset..offset + 8].fill(255);
            assert!(!detect(&reset));
        }
    }
}
