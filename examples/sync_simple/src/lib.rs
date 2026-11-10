//! Initial near-silence followed by traffic, independently for each S1 source.
use std::collections::BTreeSet;
#[cfg(feature = "switch")]
mod stage;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const SLOTS: usize = 128;
pub const BUCKETS: usize = 32;
pub const HEADER: usize = 24;
pub const MAX_EARLY: u64 = 3;
pub const MIN_LATE: u64 = 150;
#[derive(Clone, Debug)]
pub struct Source {
    pub ip: u32,
    pub early: u64,
    pub late: u64,
}
#[derive(Clone, Debug)]
pub struct Capture {
    pub split_ns: u64,
    pub end_ns: u64,
    pub sources: Vec<Source>,
}
pub fn qualifies(s: &Source) -> bool {
    s.early <= MAX_EARLY && s.late >= MIN_LATE
}
impl Capture {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = b"SYS1".to_vec();
        b.extend(self.split_ns.to_le_bytes());
        b.extend(self.end_ns.to_le_bytes());
        b.extend((self.sources.len() as u16).to_le_bytes());
        b.extend([0; 2]);
        for s in &self.sources {
            b.extend(s.ip.to_le_bytes());
            b.extend(s.early.to_le_bytes());
            b.extend(s.late.to_le_bytes());
        }
        b
    }
}
pub fn parse(b: &[u8]) -> Option<Capture> {
    if b.len() < HEADER || &b[..4] != b"SYS1" {
        return None;
    }
    let u64at = |i| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    let split_ns = u64at(4);
    let end_ns = u64at(12);
    let n = u16::from_le_bytes(b[20..22].try_into().unwrap()) as usize;
    if n > SLOTS
        || b.len() != HEADER + 20 * n
        || b[22..24] != [0; 2]
        || !(15_000_000_000..17_000_000_000).contains(&split_ns)
        || !(35_000_000_000..39_000_000_000).contains(&end_ns)
    {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut sources = vec![];
    for j in 0..n {
        let at = HEADER + 20 * j;
        let ip = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if !seen.insert(ip) {
            return None;
        }
        sources.push(Source {
            ip,
            early: u64at(at + 4),
            late: u64at(at + 12),
        });
    }
    Some(Capture {
        split_ns,
        end_ns,
        sources,
    })
}
pub fn detect(b: &[u8]) -> bool {
    parse(b).is_some_and(|c| c.sources.iter().any(qualifies))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn capture(a: u64, b: u64) -> Capture {
        Capture {
            split_ns: 15_002_000_000,
            end_ns: 35_002_000_000,
            sources: vec![Source {
                ip: 1,
                early: a,
                late: b,
            }],
        }
    }
    #[test]
    fn thresholds() {
        for (a, b, want) in [
            (0, 150, true),
            (3, 150, true),
            (4, 150, false),
            (0, 149, false),
            (0, 0, false),
        ] {
            assert_eq!(detect(&capture(a, b).encode()), want);
        }
    }
    #[test]
    fn both_sources_are_independent() {
        let mut c = capture(100, 150);
        c.sources.push(Source {
            ip: 2,
            early: 0,
            late: 150,
        });
        assert!(detect(&c.encode()));
        c.sources[0].early = 0;
        assert_eq!(c.sources.iter().filter(|s| qualifies(s)).count(), 2);
        c.sources[0].late = 149;
        c.sources[1].late = 149;
        assert!(!detect(&c.encode()));
    }
    #[test]
    fn malformed() {
        let c = capture(0, 100);
        let b = c.encode();
        for n in [0, 3, HEADER, b.len() - 1] {
            assert!(!detect(&b[..n]));
        }
        let mut b = b;
        b.push(0);
        assert!(!detect(&b));
        let mut c = c;
        c.sources.push(c.sources[0].clone());
        assert!(!detect(&c.encode()));
    }
}
