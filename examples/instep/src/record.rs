//! The log record: one second of S6's port toward S7, in ten 100 ms bins.

/// First byte of every record.
pub const TAG: u8 = 0x1e;
/// Bins per second.
pub const BINS: usize = 10;
/// At most this many sources per second, the most active ones.
pub const MAX_SOURCES: usize = 16;

const INVALID: u8 = 1;
const HEADER: usize = 5 + 2 * BINS;
const ROW: usize = 4 + BINS;

/// Data packets one source offered to the port, per bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub ip: u32,
    pub counts: [u8; BINS],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Second {
    pub sec: u16,
    /// A missed tick, a counter collision or missing counters: ignore it.
    pub invalid: bool,
    /// Packets the port refused, per bin.
    pub drops: [u16; BINS],
    /// In increasing ip order.
    pub sources: Vec<Source>,
}

/// `[TAG, sec u16 LE, flags, n, 10 x drops u16 LE]`, then n rows of
/// `[ip u32 LE, 10 x count u8]`.
pub fn encode(second: &Second) -> Vec<u8> {
    let header = [TAG]
        .into_iter()
        .chain(second.sec.to_le_bytes())
        .chain([if second.invalid { INVALID } else { 0 }, second.sources.len() as u8])
        .chain(second.drops.iter().flat_map(|d| d.to_le_bytes()));
    let rows = second.sources.iter().flat_map(|s| s.ip.to_le_bytes().into_iter().chain(s.counts));
    header.chain(rows).collect()
}

/// Every record, or None if any byte of the log is not part of a valid one.
pub fn decode(log: &[u8]) -> Option<Vec<Second>> {
    let mut seconds: Vec<Second> = Vec::new();
    let mut at = 0;
    while at < log.len() {
        let (second, len) = record(&log[at..])?;
        if seconds.last().is_some_and(|last| last.sec >= second.sec) {
            return None;
        }
        seconds.push(second);
        at += len;
    }
    Some(seconds)
}

fn record(bytes: &[u8]) -> Option<(Second, usize)> {
    let header = bytes.get(..HEADER)?;
    let (flags, n) = (header[3], header[4] as usize);
    if header[0] != TAG || flags & !INVALID != 0 || n > MAX_SOURCES {
        return None;
    }
    let len = HEADER + n * ROW;
    let sources: Vec<Source> = bytes
        .get(HEADER..len)?
        .chunks_exact(ROW)
        .map(|row| Source {
            ip: u32::from_le_bytes(row[..4].try_into().unwrap()),
            counts: row[4..].try_into().unwrap(),
        })
        .collect();
    if !sources.windows(2).all(|w| w[0].ip < w[1].ip) {
        return None;
    }
    let drops = std::array::from_fn(|bin| u16::from_le_bytes([header[5 + 2 * bin], header[6 + 2 * bin]]));
    let second = Second { sec: u16::from_le_bytes([header[1], header[2]]), invalid: flags == INVALID, drops, sources };
    Some((second, len))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn second(sec: u16, drops: [u16; BINS], sources: &[(u32, [u8; BINS])]) -> Second {
        Second {
            sec,
            invalid: false,
            drops,
            sources: sources.iter().map(|&(ip, counts)| Source { ip, counts }).collect(),
        }
    }

    fn log_of(seconds: &[Second]) -> Vec<u8> {
        seconds.iter().flat_map(encode).collect()
    }

    #[test]
    fn records_round_trip_in_order() {
        let mut flagged = second(2, [0; BINS], &[]);
        flagged.invalid = true;
        let seconds = vec![
            second(1, [u16::MAX, 0, 1, 2, 3, 4, 5, 6, 7, 8], &[(7, [1; BINS]), (u32::MAX, [255; BINS])]),
            flagged,
        ];
        let log = log_of(&seconds);
        assert_eq!(log.len(), 2 * HEADER + 2 * ROW);
        assert_eq!(decode(&log), Some(seconds));
    }

    #[test]
    fn an_empty_log_has_no_records() {
        assert_eq!(decode(&[]), Some(vec![]));
    }

    #[test]
    fn a_log_cut_mid_record_is_rejected() {
        let log = log_of(&[second(1, [0; BINS], &[(7, [1; BINS])])]);
        assert_eq!(decode(&log[..log.len() - 1]), None);
        assert_eq!(decode(&log[..HEADER - 1]), None);
    }

    #[test]
    fn a_foreign_tag_is_rejected() {
        let mut log = log_of(&[second(1, [0; BINS], &[]), second(2, [0; BINS], &[])]);
        log[HEADER] = 0;
        assert_eq!(decode(&log), None);
    }

    #[test]
    fn unknown_flags_are_rejected() {
        let mut log = log_of(&[second(1, [0; BINS], &[])]);
        log[3] = 2;
        assert_eq!(decode(&log), None);
    }

    #[test]
    fn unordered_sources_or_seconds_are_rejected() {
        let repeated_ip = log_of(&[second(1, [0; BINS], &[(7, [1; BINS]), (7, [1; BINS])])]);
        let falling_ip = log_of(&[second(1, [0; BINS], &[(8, [1; BINS]), (7, [1; BINS])])]);
        let repeated_sec = log_of(&[second(1, [0; BINS], &[]), second(1, [0; BINS], &[])]);
        for log in [repeated_ip, falling_ip, repeated_sec] {
            assert_eq!(decode(&log), None);
        }
    }

    #[test]
    fn too_many_sources_are_rejected() {
        let mut log = vec![TAG, 1, 0, 0, MAX_SOURCES as u8 + 1];
        log.extend(vec![0; 2 * BINS]);
        log.extend((0..=MAX_SOURCES as u32).flat_map(|ip| ip.to_le_bytes().into_iter().chain([0; BINS])));
        assert_eq!(decode(&log), None);
    }
}
