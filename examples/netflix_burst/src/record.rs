//! The log record: one source's totals and 390 exact 100 ms counts.
//! `[MAGIC, VERSION, kind, bins u16 LE, source IPv4 u32 LE, packets u32 LE,
//! bytes u32 LE, bins x count u16 LE]`, where count 65535 means unknown.

use crate::anchor::Totals;
use crate::{BINS, UNKNOWN};

pub const MAGIC: u8 = 0x4e;
/// 2 added the totals the anchor reads.
pub const VERSION: u8 = 2;
/// A source that passed the rule on the switch, or one in such a source's /24.
pub const PROFILE: u8 = 1;
/// The capture was inconsistent; the whole log is void.
pub const INVALID: u8 = 2;
const HEADER_LEN: usize = 17;
pub const RECORD_LEN: usize = HEADER_LEN + BINS * 2;
const UNKNOWN_CODE: u16 = u16::MAX;

/// `None` when a known count does not fit below 65535 or a total does not fit in 32 bits.
pub fn encode(kind: u8, ip: u32, totals: &Totals, counts: &[u32; BINS]) -> Option<Vec<u8>> {
    let codes = counts
        .iter()
        .map(|&count| match count {
            UNKNOWN => Some(UNKNOWN_CODE),
            known => u16::try_from(known).ok().filter(|&code| code != UNKNOWN_CODE),
        })
        .collect::<Option<Vec<u16>>>()?;
    let (packets, bytes) = (u32::try_from(totals.packets).ok()?, u32::try_from(totals.bytes).ok()?);
    let header = [MAGIC, VERSION, kind]
        .into_iter()
        .chain((BINS as u16).to_le_bytes())
        .chain(ip.to_le_bytes())
        .chain(packets.to_le_bytes())
        .chain(bytes.to_le_bytes());
    Some(header.chain(codes.into_iter().flat_map(u16::to_le_bytes)).collect())
}

/// `(kind, ip, totals, counts)` of one whole record, or `None` if malformed.
pub fn decode(record: &[u8]) -> Option<(u8, u32, Totals, [u32; BINS])> {
    let valid = record.len() == RECORD_LEN
        && record[..2] == [MAGIC, VERSION]
        && u16::from_le_bytes([record[3], record[4]]) == BINS as u16;
    if !valid {
        return None;
    }
    let word = |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap());
    let totals = Totals { packets: word(9) as u64, bytes: word(13) as u64 };
    let mut codes = record[HEADER_LEN..].chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
    let counts = std::array::from_fn(|_| match codes.next().unwrap() {
        UNKNOWN_CODE => UNKNOWN,
        known => known as u32,
    });
    Some((record[2], word(5), totals, counts))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOTALS: Totals = Totals { packets: 16_139, bytes: 15_945_332 };

    #[test]
    fn a_profile_round_trips_with_unknown_bins_and_totals() {
        let mut counts: [u32; BINS] = std::array::from_fn(|i| i as u32 * 100);
        counts[7] = UNKNOWN;
        let bytes = encode(PROFILE, 0x0a11_48c8, &TOTALS, &counts).unwrap();
        assert_eq!(bytes.len(), RECORD_LEN);
        assert_eq!(&bytes[..5], &[MAGIC, VERSION, PROFILE, (BINS & 0xff) as u8, (BINS >> 8) as u8]);
        assert_eq!(decode(&bytes), Some((PROFILE, 0x0a11_48c8, TOTALS, counts)));
    }

    #[test]
    fn a_count_that_does_not_fit_is_refused_not_clamped() {
        let mut counts = [0; BINS];
        counts[3] = 65_534;
        assert!(encode(PROFILE, 1, &TOTALS, &counts).is_some());
        counts[3] = 65_535;
        assert!(encode(PROFILE, 1, &TOTALS, &counts).is_none());
    }

    #[test]
    fn a_total_that_does_not_fit_in_32_bits_is_refused() {
        let most = u32::MAX as u64;
        assert!(encode(PROFILE, 1, &Totals { packets: most, bytes: most }, &[0; BINS]).is_some());
        assert!(encode(PROFILE, 1, &Totals { packets: most + 1, bytes: 0 }, &[0; BINS]).is_none());
        assert!(encode(PROFILE, 1, &Totals { packets: 0, bytes: most + 1 }, &[0; BINS]).is_none());
    }

    #[test]
    fn a_wrong_header_or_length_does_not_decode() {
        let good = encode(PROFILE, 1, &TOTALS, &[3; BINS]).unwrap();
        assert!(decode(&good[..RECORD_LEN - 1]).is_none());
        assert!(decode(&[good.as_slice(), &[0]].concat()).is_none());
        for (at, value) in [(0, 0xc5), (1, 1), (3, 0), (4, 2)] {
            let mut bad = good.clone();
            bad[at] = value;
            assert!(decode(&bad).is_none(), "byte {at} = {value}");
        }
    }
}
