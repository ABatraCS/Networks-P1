//! The detector: rerun the rule on every logged profile.

use crate::record::{PROFILE, RECORD_LEN, decode};
use crate::rule::matches;
use std::collections::BTreeMap;

/// More qualifying sources than this makes the switch log an invalid marker.
pub const MAX_PROFILES: usize = 16;
pub const LOG_CAP: usize = 24_576;

/// True when the log holds a profile that passes the rule and nothing
/// malformed, invalid or contradictory.
pub fn detect(log: &[u8]) -> bool {
    if log.is_empty() || log.len() % RECORD_LEN != 0 || log.len() > LOG_CAP {
        return false;
    }
    let mut profiles = BTreeMap::new();
    for record in log.chunks_exact(RECORD_LEN) {
        let Some((PROFILE, ip, counts)) = decode(record) else {
            return false;
        };
        if profiles.insert(ip, counts).is_some_and(|earlier| earlier != counts) {
            return false;
        }
    }
    profiles.len() <= MAX_PROFILES && profiles.values().any(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{INVALID, encode};
    use crate::rule::tests::on_off;
    use crate::BINS;

    fn bursty() -> [u32; BINS] {
        on_off(29.2, 2.0, 2.0, 1.3, 40.0)
    }

    fn profile(ip: u32, counts: &[u32; BINS]) -> Vec<u8> {
        encode(PROFILE, ip, counts).unwrap()
    }

    #[test]
    fn a_bursty_profile_is_the_egg_and_a_steady_one_is_not() {
        assert!(detect(&profile(7, &bursty())));
        assert!(!detect(&profile(7, &[29; BINS])));
        assert!(detect(&[profile(7, &[29; BINS]), profile(8, &bursty())].concat()));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let log = profile(7, &bursty());
        assert!(!detect(&log[..RECORD_LEN - 1]));
        assert!(!detect(&[log.as_slice(), &log[..10]].concat()));
    }

    #[test]
    fn an_invalid_marker_voids_the_log() {
        let invalid = encode(INVALID, 0, &[0; BINS]).unwrap();
        assert!(!detect(&invalid));
        assert!(!detect(&[profile(7, &bursty()), invalid].concat()));
    }

    #[test]
    fn a_repeated_profile_is_fine_unless_its_counts_differ() {
        let log = profile(7, &bursty());
        assert!(detect(&log.repeat(2)));
        assert!(!detect(&[log, profile(7, &[29; BINS])].concat()));
    }

    #[test]
    fn at_most_sixteen_sources_and_the_claim_cap() {
        let sixteen: Vec<u8> = (0..16).flat_map(|ip| profile(ip, &bursty())).collect();
        assert!(detect(&sixteen));
        assert!(!detect(&[sixteen, profile(16, &bursty())].concat()));
        let copies = LOG_CAP / RECORD_LEN + 1;
        assert!(!detect(&profile(7, &bursty()).repeat(copies)));
    }
}
