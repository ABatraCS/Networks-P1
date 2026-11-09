//! Repeated, source-attributed burst alignment exceeding 10 Mbit/s at S6 -> S7.
#[cfg(feature = "switch")]
mod stage;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
pub const BINS: usize = 380;
pub const MAX_SOURCES: usize = 8;
pub const HEADER: usize = 16 + (BINS + 1) * 4;
pub const PROFILE: usize = 8 + BINS * 4;
pub const MIN_BURSTS: usize = 8;
pub const UNKNOWN: u32 = u32::MAX;
pub const CAPACITY: u64 = 10_000_000;
#[derive(Clone, Debug)]
pub struct Source {
    pub ip: u32,
    pub host: u16,
    pub bytes: [u32; BINS],
}
#[derive(Clone, Debug)]
pub struct Capture {
    pub port: u16,
    pub capacity: u64,
    pub times_us: [u32; BINS + 1],
    pub sources: Vec<Source>,
}
impl Capture {
    pub fn records(&self) -> Vec<Vec<u8>> {
        let mut h = b"CAB2".to_vec();
        h.extend(self.port.to_le_bytes());
        h.extend((self.sources.len() as u16).to_le_bytes());
        h.extend(self.capacity.to_le_bytes());
        for t in self.times_us {
            h.extend(t.to_le_bytes());
        }
        let mut records = vec![h];
        for s in &self.sources {
            let mut b = s.ip.to_le_bytes().to_vec();
            b.extend(s.host.to_le_bytes());
            b.extend([0; 2]);
            for n in s.bytes {
                b.extend(n.to_le_bytes());
            }
            records.push(b);
        }
        records
    }
}
pub fn parse(log: &[u8]) -> Option<Capture> {
    if log.len() < HEADER || &log[..4] != b"CAB2" {
        return None;
    }
    let u16at = |i| u16::from_le_bytes(log[i..i + 2].try_into().unwrap());
    let u32at = |i| u32::from_le_bytes(log[i..i + 4].try_into().unwrap());
    let count = u16at(6) as usize;
    let port = u16at(4);
    let capacity = u64::from_le_bytes(log[8..16].try_into().unwrap());
    if count > MAX_SOURCES
        || port >= 100
        || capacity != CAPACITY
        || log.len() != HEADER + count * PROFILE
    {
        return None;
    }
    let times_us = std::array::from_fn(|i| u32at(16 + 4 * i));
    for (i, t) in times_us.iter().enumerate() {
        let nominal = 1_000_000 + i as u32 * 100_000;
        if *t != 0 && (*t < nominal || *t >= nominal + 100_000) {
            return None;
        }
    }
    let mut sources: Vec<Source> = vec![];
    for i in 0..count {
        let at = HEADER + i * PROFILE;
        let ip = u32at(at);
        let host = u16at(at + 4);
        if !(100..164).contains(&host)
            || u16at(at + 6) != 0
            || sources.iter().any(|s| s.ip == ip || s.host == host)
        {
            return None;
        }
        sources.push(Source {
            ip,
            host,
            bytes: std::array::from_fn(|j| u32at(at + 8 + 4 * j)),
        });
    }
    for source in &sources {
        for i in 0..BINS {
            let missing = times_us[i] == 0 || times_us[i + 1] == 0;
            if missing != (source.bytes[i] == UNKNOWN) {
                return None;
            }
        }
    }
    Some(Capture {
        port,
        capacity,
        times_us,
        sources,
    })
}
/// Complete observed activity runs, with measured zero bins on both sides.
/// Unknown intervals never supply silence or split a burst into usable pieces.
pub fn bursts(bytes: &[u32; BINS]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut i = 0;
    while i < BINS {
        if bytes[i] == 0 || bytes[i] == UNKNOWN {
            i += 1;
            continue;
        }
        let start = i;
        while i < BINS && bytes[i] > 0 && bytes[i] != UNKNOWN {
            i += 1;
        }
        if start > 0 && i < BINS && bytes[start - 1] == 0 && bytes[i] == 0 {
            out.push((start, i));
        }
    }
    out
}
#[derive(Debug)]
pub struct Evidence {
    pub a: u32,
    pub b: u32,
    pub aligned_overloaded_bursts: usize,
    pub max_shared_bps: u64,
}
pub fn analyze(c: &Capture) -> Vec<Evidence> {
    let runs: Vec<_> = c.sources.iter().map(|s| bursts(&s.bytes)).collect();
    let mut out = vec![];
    for a in 0..c.sources.len() {
        for b in a + 1..c.sources.len() {
            let mut n = 0;
            let mut peak = 0;
            let mut used = vec![false; runs[b].len()];
            for &(sa, ea) in &runs[a] {
                for (j, &(sb, eb)) in runs[b].iter().enumerate() {
                    if used[j] || sa.abs_diff(sb) > 1 {
                        continue;
                    }
                    let mut overloaded = false;
                    for i in sa.max(sb)..ea.min(eb) {
                        let bytes = c.sources[a].bytes[i] as u64 + c.sources[b].bytes[i] as u64;
                        let dt = (c.times_us[i + 1] - c.times_us[i]) as u64;
                        peak = peak.max(bytes * 8_000_000 / dt);
                        // Strictly greater than 10 Mbit/s, using the actual interval length.
                        overloaded |= bytes * 8_000_000 > CAPACITY * dt;
                    }
                    if overloaded {
                        n += 1;
                        used[j] = true;
                        break;
                    }
                }
            }
            out.push(Evidence {
                a: c.sources[a].ip,
                b: c.sources[b].ip,
                aligned_overloaded_bursts: n,
                max_shared_bps: peak,
            });
        }
    }
    out
}
pub fn detect(log: &[u8]) -> bool {
    parse(log).is_some_and(|c| {
        analyze(&c)
            .iter()
            .any(|e| e.aligned_overloaded_bursts >= MIN_BURSTS)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    pub fn fixture(n: usize, offset: usize, amount: u32) -> Capture {
        let mut c = Capture {
            port: 2,
            capacity: CAPACITY,
            times_us: std::array::from_fn(|i| 1_002_000 + i as u32 * 100_000),
            sources: vec![],
        };
        for (ip, phase) in [(1, 0), (2, offset)] {
            let mut bytes = [0; BINS];
            for j in 0..n {
                for i in 0..2 {
                    bytes[5 + j * 10 + phase + i] = amount;
                }
            }
            c.sources.push(Source {
                ip,
                host: 99 + ip as u16,
                bytes,
            });
        }
        c
    }
    fn test(c: &Capture) -> bool {
        detect(&c.records().concat())
    }
    #[test]
    fn rate_and_repetition_boundaries() {
        assert!(!test(&fixture(7, 0, 70_000)));
        assert!(test(&fixture(8, 0, 70_000)));
        assert!(!test(&fixture(8, 0, 62_500)));
        assert!(test(&fixture(8, 0, 62_501)));
        assert!(!test(&fixture(8, 0, 62_499)));
    }
    #[test]
    fn alignment_and_individual_bursts() {
        assert!(test(&fixture(8, 1, 70_000)));
        assert!(!test(&fixture(8, 2, 70_000)));
        assert!(!test(&fixture(8, 5, 200_000)));
        let mut c = fixture(8, 0, 70_000);
        c.sources[1].bytes.fill(70_000);
        assert!(!test(&c)); // steady source cannot borrow the other's bursts
        c.sources.truncate(1);
        assert!(!test(&c));
    }
    #[test]
    fn actual_elapsed_time_and_cutoffs() {
        let mut c = fixture(8, 0, 62_501);
        for t in c.times_us.iter_mut().skip(7).step_by(10) {
            *t += 1000;
        }
        // Other common bin still overloads: stretch both active bins instead.
        for j in 0..8 {
            c.times_us[6 + j * 10] += 500;
        }
        assert!(!test(&c));
        let mut c = fixture(7, 0, 70_000);
        for s in &mut c.sources {
            s.bytes[0] = 100_000;
            s.bytes[BINS - 1] = 100_000;
        }
        assert!(!test(&c));
    }
    fn missing(c: &mut Capture, snapshot: usize) {
        c.times_us[snapshot] = 0;
        for s in &mut c.sources {
            if snapshot > 0 {
                s.bytes[snapshot - 1] = UNKNOWN;
            }
            if snapshot < BINS {
                s.bytes[snapshot] = UNKNOWN;
            }
        }
    }
    #[test]
    fn gaps_are_local_and_cannot_manufacture_bursts() {
        let mut c = fixture(8, 0, 70_000);
        missing(&mut c, 200);
        assert!(test(&c)); // quiet far from evidence
        missing(&mut c, 0);
        missing(&mut c, BINS);
        assert!(test(&c));
        missing(&mut c, 6);
        assert!(!test(&c)); // removes one of exactly eight
        let mut c = fixture(9, 0, 70_000);
        missing(&mut c, 6);
        assert!(test(&c)); // eight complete remain
        let mut c = fixture(8, 0, 70_000);
        missing(&mut c, 4);
        assert!(!test(&c)); // unknown preceding silence
        let mut c = fixture(8, 0, 70_000);
        for s in &mut c.sources {
            s.bytes.fill(70_000);
        }
        for i in (10..BINS).step_by(10) {
            missing(&mut c, i);
        }
        assert!(!test(&c)); // gaps cannot turn continuous overload into bursts
    }
    #[test]
    fn stable_delay_uses_actual_times_and_unknown_requires_marker() {
        let mut c = fixture(8, 0, 70_000);
        for t in &mut c.times_us {
            *t += 48_000;
        }
        assert!(test(&c));
        c.times_us[200] = 0;
        assert!(!test(&c)); // unknown cannot be encoded as zero bytes
    }
    #[test]
    fn malformed_and_incomplete() {
        let c = fixture(8, 0, 70_000);
        let log = c.records().concat();
        for n in [0, 3, HEADER, log.len() - 1] {
            assert!(!detect(&log[..n]));
        }
        let mut extra = log.clone();
        extra.push(0);
        assert!(!detect(&extra));
        for at in [0, 6, 8, 18, HEADER + 6] {
            let mut b = log.clone();
            b[at] ^= 255;
            assert!(!detect(&b), "{at}");
        }
        let mut c = c;
        c.sources[1].ip = c.sources[0].ip;
        assert!(!test(&c));
    }
}
