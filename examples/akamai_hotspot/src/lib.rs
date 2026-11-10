//! A dominant request destination alongside a broad tail in the same /24.
use std::collections::{BTreeMap, BTreeSet};
#[cfg(feature = "switch")]
mod stage;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const SLOTS: usize = 128;
pub const HOSTS: usize = 16;
pub const HEADER: usize = 16 + HOSTS * 16;
pub const MIN_PACKETS: u64 = 100;
pub const MIN_DESTINATIONS: usize = 16;
#[derive(Clone, Debug)]
pub struct Row {
    pub port: u16,
    pub dst: u32,
    pub packets: u64,
}
#[derive(Clone, Debug)]
pub struct Capture {
    pub cutoff_ns: u64,
    pub totals: [u64; HOSTS],
    pub unknown: [u64; HOSTS],
    pub rows: Vec<Row>,
}
impl Capture {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = b"AKH1".to_vec();
        b.extend(self.cutoff_ns.to_le_bytes());
        b.extend((self.rows.len() as u16).to_le_bytes());
        b.extend([0; 2]);
        for a in [&self.totals, &self.unknown] {
            for n in a {
                b.extend(n.to_le_bytes());
            }
        }
        for r in &self.rows {
            b.extend(r.port.to_le_bytes());
            b.extend(r.dst.to_le_bytes());
            b.extend(r.packets.to_le_bytes());
        }
        b
    }
}
pub fn parse(b: &[u8]) -> Option<Capture> {
    if b.len() < HEADER || &b[..4] != b"AKH1" {
        return None;
    }
    let u64at = |i| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    let n = u16::from_le_bytes(b[12..14].try_into().unwrap()) as usize;
    let cutoff_ns = u64at(4);
    if n > SLOTS
        || b.len() != HEADER + n * 14
        || b[14..16] != [0; 2]
        || !(32_000_000_000..39_000_000_000).contains(&cutoff_ns)
    {
        return None;
    }
    let totals = std::array::from_fn(|i| u64at(16 + 8 * i));
    let unknown = std::array::from_fn(|i| u64at(16 + 8 * HOSTS + 8 * i));
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    let mut sums = [0u64; HOSTS];
    for j in 0..n {
        let at = HEADER + 14 * j;
        let port = u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let dst = u32::from_le_bytes(b[at + 2..at + 6].try_into().unwrap());
        let packets = u64at(at + 6);
        if !(100..116).contains(&port) || packets == 0 || !seen.insert((port, dst)) {
            return None;
        }
        let h = (port - 100) as usize;
        sums[h] = sums[h].checked_add(packets)?;
        rows.push(Row { port, dst, packets });
    }
    for h in 0..HOSTS {
        if sums[h].checked_add(unknown[h])? != totals[h] {
            return None;
        }
    }
    Some(Capture {
        cutoff_ns,
        totals,
        unknown,
        rows,
    })
}
#[derive(Debug)]
pub struct Match {
    pub port: u16,
    pub prefix: u32,
    pub dst: u32,
    pub hot: u64,
    pub total: u64,
    pub destinations: usize,
}
pub fn analyze(c: &Capture) -> Vec<Match> {
    let mut groups: BTreeMap<(u16, u32), Vec<&Row>> = BTreeMap::new();
    for r in &c.rows {
        if c.unknown[(r.port - 100) as usize] == 0 {
            groups
                .entry((r.port, r.dst & 0xffffff00))
                .or_default()
                .push(r);
        }
    }
    groups
        .into_iter()
        .filter_map(|((port, prefix), rs)| {
            let total: u64 = rs.iter().map(|r| r.packets).sum();
            let hot = rs.iter().max_by_key(|r| r.packets)?;
            (total >= MIN_PACKETS
                && rs.len() >= MIN_DESTINATIONS
                && (hot.packets as u128) * 100 >= (total as u128) * 60
                && (hot.packets as u128) * 100 <= (total as u128) * 90)
                .then_some(Match {
                    port,
                    prefix,
                    dst: hot.dst,
                    hot: hot.packets,
                    total,
                    destinations: rs.len(),
                })
        })
        .collect()
}
pub fn detect(b: &[u8]) -> bool {
    parse(b).is_some_and(|c| !analyze(&c).is_empty())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(hot: u64, total: u64, n: usize) -> Capture {
        let mut c = Capture {
            cutoff_ns: 32_002_000_000,
            totals: [0; HOSTS],
            unknown: [0; HOSTS],
            rows: vec![Row {
                port: 100,
                dst: 0x0a123401,
                packets: hot,
            }],
        };
        for i in 1..n {
            c.rows.push(Row {
                port: 100,
                dst: 0x0a123401 + i as u32,
                packets: (total - hot) / (n as u64 - 1)
                    + u64::from((i as u64) <= (total - hot) % (n as u64 - 1)),
            });
        }
        c.totals[0] = total;
        c
    }
    #[test]
    fn exact_boundaries() {
        for (hot, total, n, want) in [
            (60, 100, 16, true),
            (59, 100, 16, false),
            (70, 99, 16, false),
            (70, 100, 15, false),
            (180, 200, 16, true),
            (181, 200, 16, false),
        ] {
            assert_eq!(detect(&sample(hot, total, n).encode()), want);
        }
    }
    #[test]
    fn grouping_and_unknown() {
        let mut c = sample(70, 100, 16);
        c.unknown[0] = 1;
        c.totals[0] += 1;
        assert!(!detect(&c.encode()));
        let mut c = sample(70, 100, 16);
        c.rows[1].dst += 256;
        assert!(!detect(&c.encode()));
        let mut c = sample(70, 100, 16);
        let n = c.rows[1].packets;
        c.rows[1].port = 101;
        c.totals[0] -= n;
        c.totals[1] = n;
        assert!(!detect(&c.encode()));
    }
    #[test]
    fn malformed() {
        let b = sample(70, 100, 16).encode();
        for n in [0, 3, HEADER, b.len() - 1] {
            assert!(!detect(&b[..n]));
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(!detect(&extra));
        let mut c = sample(70, 100, 16);
        c.rows[1].dst = c.rows[0].dst;
        assert!(!detect(&c.encode()));
        let mut c = sample(70, 100, 16);
        c.totals[0] += 1;
        assert!(!detect(&c.encode()));
    }
}
