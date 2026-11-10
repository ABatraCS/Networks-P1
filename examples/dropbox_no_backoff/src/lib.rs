//! Periodic TCP sender with stable attempts despite persistent peer shortfall.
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
    // Actual cutoff ms, TCP pair packets, host RX/TX, link RX/TX, cumulative host/link drops.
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
                let mut frame = b"DBN1".to_vec();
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
            if r[0] / 1000 != i as u32 + 1 {
                return None;
            }
            if i > 0 && (r[0] <= p.rows[i - 1][0] || (1..8).any(|j| r[j] < p.rows[i - 1][j])) {
                return None;
            }
        }
        Some(p)
    }
}

pub fn invalid(side: u8) -> Vec<u8> {
    let mut b = vec![0; FRAME];
    b[..4].copy_from_slice(b"DBN1");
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
        if &b[..4] != b"DBN1" || ![12, 13].contains(&b[4]) || b[5] >= 64 || b[6] > 1 || b[7] != 0 {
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
    for side in [12, 13] {
        if result.iter().filter(|p| p.side == side).count() > MAX {
            return None;
        }
    }
    Some(result)
}

/// Six-second cycles wholly inside the capture; no hardcoded IP or packet rate.
pub fn compare(a: &Profile, b: &Profile) -> bool {
    if a.side != 12 || b.side != 13 || (a.src, a.dst) != (b.src, b.dst) {
        return false;
    }
    let mut cycles = Vec::new();
    let mut quiet = 0;
    for i in 5..35 {
        if a.rows[i + 1][0] - a.rows[i][0] <= 1500 && a.rows[i + 1][1] == a.rows[i][1] {
            quiet += 1;
        }
    }
    for start in [6usize, 12, 18, 24, 30] {
        let (lo, hi) = (start - 1, start + 5);
        if [lo, hi]
            .iter()
            .any(|&i| a.rows[i][0].abs_diff(b.rows[i][0]) > 100)
        {
            continue;
        }
        let elapsed = a.rows[hi][0] - a.rows[lo][0];
        if !(5500..=6500).contains(&elapsed) {
            continue;
        }
        let sent = a.rows[hi][1] - a.rows[lo][1];
        let received = b.rows[hi][1] - b.rows[lo][1];
        let drops = a.rows[hi][7] - a.rows[lo][7];
        if sent < 20 {
            continue;
        }
        let lossy = received as u64 * 100 <= sent as u64 * 95 && drops >= 10;
        cycles.push((sent as f64 / elapsed as f64, lossy));
    }
    if quiet < 2 || cycles.len() < 4 {
        return false;
    }
    let high = cycles.iter().map(|c| c.0).fold(0.0, f64::max);
    cycles.iter().all(|c| c.0 >= high * 0.9) && cycles.iter().filter(|c| c.1).count() >= 3
}
pub fn detect(log: &[u8]) -> bool {
    let Some(p) = profiles(log) else {
        return false;
    };
    p.iter()
        .filter(|a| a.side == 12)
        .any(|a| p.iter().filter(|b| b.side == 13).any(|b| compare(a, b)))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(loss: bool, backoff: bool, quiet: bool) -> Vec<u8> {
        let mut a = Profile {
            side: 12,
            slot: 0,
            src: 17,
            dst: 19,
            host: 100,
            link: 2,
            host_cap: 10_000_000,
            link_cap: 10_000_000,
            rows: [[0; 8]; N],
        };
        let mut b = a.clone();
        b.side = 13;
        let (mut sent, mut got, mut drops) = (0, 0, 0);
        for i in 0..N {
            let n = if quiet && i % 6 >= 2 {
                0
            } else if backoff && i >= 18 {
                50
            } else {
                100
            };
            sent += n;
            got += if loss { n * 8 / 10 } else { n };
            drops += if loss { 10 } else { 0 };
            a.rows[i] = [(i as u32 + 1) * 1000, sent, 0, 0, 0, 0, 0, drops];
            b.rows[i] = [(i as u32 + 1) * 1000, got, 0, 0, 0, 0, 0, 0];
        }
        [a.encode(), b.encode()].concat().concat()
    }
    #[test]
    fn sustained_loss_constant_budget() {
        assert!(detect(&fixture(true, false, true)));
    }
    #[test]
    fn clean_and_backoff_and_continuous() {
        assert!(!detect(&fixture(false, false, true)));
        assert!(!detect(&fixture(true, true, true)));
        assert!(!detect(&fixture(true, false, false)));
    }
    #[test]
    fn malformed_missing_and_conflicting() {
        let b = fixture(true, false, true);
        assert!(!detect(&b[..b.len() - 1]));
        assert!(!detect(&b[..2 * FRAME]));
        let mut altered = b.clone();
        altered[20] ^= 1;
        assert!(!detect(&[b, altered].concat()));
    }
    #[cfg(feature = "switch")]
    #[test]
    fn assembly() {
        use switch_program_sdk::SwitchProgram;
        for id in [12, 13] {
            switch::Logger::init(id, vec![0, 100]);
        }
    }
}
