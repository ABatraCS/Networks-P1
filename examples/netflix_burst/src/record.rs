//! The log record: one source's 390 exact 100 ms counts.
//! `[MAGIC, VERSION, kind, bins u16 LE, source IPv4 u32 LE, bins x count u16 LE]`,
//! where count 65535 means unknown.

use crate::{BINS, UNKNOWN};

pub const MAGIC: u8 = 0x4e;
pub const VERSION: u8 = 1;
/// A source that passed the rule on the switch.
pub const PROFILE: u8 = 1;
/// The capture was inconsistent; the whole log is void.
pub const INVALID: u8 = 2;
pub const RECORD_LEN: usize = 9 + BINS * 2;
const UNKNOWN_CODE: u16 = u16::MAX;

/// `None` when a known count does not fit below 65535.
pub fn encode(kind: u8, ip: u32, counts: &[u32; BINS]) -> Option<Vec<u8>> {
    let codes = counts
        .iter()
        .map(|&count| match count {
            UNKNOWN => Some(UNKNOWN_CODE),
            known => u16::try_from(known).ok().filter(|&code| code != UNKNOWN_CODE),
        })
        .collect::<Option<Vec<u16>>>()?;
    let header = [MAGIC, VERSION, kind].into_iter().chain((BINS as u16).to_le_bytes()).chain(ip.to_le_bytes());
    Some(header.chain(codes.into_iter().flat_map(u16::to_le_bytes)).collect())
}

/// `(kind, ip, counts)` of one whole record, or `None` if malformed.
pub fn decode(record: &[u8]) -> Option<(u8, u32, [u32; BINS])> {
    let valid = record.len() == RECORD_LEN
        && record[..2] == [MAGIC, VERSION]
        && u16::from_le_bytes([record[3], record[4]]) == BINS as u16;
    if !valid {
        return None;
    }
    let ip = u32::from_le_bytes(record[5..9].try_into().unwrap());
    let mut codes = record[9..].chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
    let counts = std::array::from_fn(|_| match codes.next().unwrap() {
        UNKNOWN_CODE => UNKNOWN,
        known => known as u32,
    });
    Some((record[2], ip, counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_round_trips_with_unknown_bins() {
        let mut counts: [u32; BINS] = std::array::from_fn(|i| i as u32 * 100);
        counts[7] = UNKNOWN;
        let bytes = encode(PROFILE, 0x0a11_48c8, &counts).unwrap();
        assert_eq!(bytes.len(), RECORD_LEN);
        assert_eq!(&bytes[..5], &[MAGIC, VERSION, PROFILE, (BINS & 0xff) as u8, (BINS >> 8) as u8]);
        assert_eq!(decode(&bytes), Some((PROFILE, 0x0a11_48c8, counts)));
    }

    #[test]
    fn a_count_that_does_not_fit_is_refused_not_clamped() {
        let mut counts = [0; BINS];
        counts[3] = 65_534;
        assert!(encode(PROFILE, 1, &counts).is_some());
        counts[3] = 65_535;
        assert!(encode(PROFILE, 1, &counts).is_none());
    }

    #[test]
    fn a_wrong_header_or_length_does_not_decode() {
        let good = encode(PROFILE, 1, &[3; BINS]).unwrap();
        assert!(decode(&good[..RECORD_LEN - 1]).is_none());
        assert!(decode(&[good.as_slice(), &[0]].concat()).is_none());
        for (at, value) in [(0, 0xc5), (1, 2), (3, 0), (4, 2)] {
            let mut bad = good.clone();
            bad[at] = value;
            assert!(decode(&bad).is_none(), "byte {at} = {value}");
        }
    }
}
