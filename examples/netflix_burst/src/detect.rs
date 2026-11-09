//! The detector: rerun the rule and the steady anchor on every logged profile.

use crate::anchor::{Totals, anchored};
use crate::record::{PROFILE, RECORD_LEN, decode};
use crate::rule::matches;
use crate::BINS;
use std::collections::BTreeMap;

/// More logged sources than this makes the switch log an invalid marker.
pub const MAX_PROFILES: usize = 16;
pub const LOG_CAP: usize = 24_576;

/// True when the log holds a profile that passes the rule beside a steady
/// Netflix-like source in its /24, and nothing malformed, invalid or
/// contradictory.
pub fn detect(log: &[u8]) -> bool {
    if log.is_empty() || log.len() % RECORD_LEN != 0 || log.len() > LOG_CAP {
        return false;
    }
    let mut profiles = BTreeMap::<u32, (Totals, [u32; BINS])>::new();
    for record in log.chunks_exact(RECORD_LEN) {
        let Some((PROFILE, ip, totals, counts)) = decode(record) else {
            return false;
        };
        if profiles.insert(ip, (totals, counts)).is_some_and(|earlier| earlier != (totals, counts)) {
            return false;
        }
    }
    // Only a source that fails the rule anchors, so two bursters do not anchor each other.
    let steady: BTreeMap<u32, Totals> =
        profiles.iter().filter(|(_, (_, counts))| !matches(counts)).map(|(&ip, (totals, _))| (ip, *totals)).collect();
    profiles.len() <= MAX_PROFILES
        && profiles.iter().any(|(&ip, (_, counts))| matches(counts) && anchored(ip, &steady))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{INVALID, encode};
    use crate::rule::tests::on_off;

    const NETFLIX_LIVE: u32 = 0x0a11_48c8; // 10.17.72.200
    const NETFLIX: u32 = 0x0a11_4873; // 10.17.72.115
    const VAULT: u32 = 0x0a1b_3c0d; // 10.27.60.13
    const LIVE_TOTALS: Totals = Totals { packets: 5_850, bytes: 5_850_000 };
    const NETFLIX_TOTALS: Totals = Totals { packets: 16_139, bytes: 16_139 * 988 };
    const VAULT_TOTALS: Totals = Totals { packets: 5_128, bytes: 5_128 * 500 };

    fn bursty() -> [u32; BINS] {
        on_off(29.2, 2.0, 2.0, 1.3, 40.0)
    }

    fn steady() -> [u32; BINS] {
        [29; BINS]
    }

    fn profile(ip: u32, totals: Totals, counts: &[u32; BINS]) -> Vec<u8> {
        encode(PROFILE, ip, &totals, counts).unwrap()
    }

    fn live() -> Vec<u8> {
        profile(NETFLIX_LIVE, LIVE_TOTALS, &bursty())
    }

    fn netflix() -> Vec<u8> {
        profile(NETFLIX, NETFLIX_TOTALS, &steady())
    }

    #[test]
    fn a_bursty_profile_beside_netflix_is_the_egg() {
        assert!(detect(&[live(), netflix()].concat()));
        assert!(detect(&[netflix(), live()].concat()), "in either order");
    }

    #[test]
    fn a_bursty_profile_alone_is_not_the_egg() {
        assert!(!detect(&live()));
    }

    #[test]
    fn a_bursty_profile_beside_vault_is_not_the_egg() {
        let vault_live = profile(VAULT + 0x80, LIVE_TOTALS, &bursty());
        assert!(!detect(&[vault_live, profile(VAULT, VAULT_TOTALS, &steady())].concat()));
    }

    #[test]
    fn two_bursters_do_not_anchor_each_other() {
        let (first, second) = ((VAULT & !0xff) | 200, (VAULT & !0xff) | 201);
        let log = [profile(first, LIVE_TOTALS, &bursty()), profile(second, LIVE_TOTALS, &bursty())].concat();
        assert!(!detect(&[log.clone(), profile(VAULT, VAULT_TOTALS, &steady())].concat()));
        assert!(detect(&[log, profile(first + 2, NETFLIX_TOTALS, &steady())].concat()), "a steady third anchors");
    }

    #[test]
    fn netflix_bursting_beside_a_steady_netflix_live_reads_yes_a_known_limit() {
        let log = [profile(NETFLIX, NETFLIX_TOTALS, &bursty()), profile(NETFLIX_LIVE, LIVE_TOTALS, &steady())];
        assert!(detect(&log.concat()));
    }

    #[test]
    fn netflix_in_another_slash_24_does_not_anchor() {
        assert!(!detect(&[live(), profile(NETFLIX + 0x100, NETFLIX_TOTALS, &steady())].concat()));
    }

    #[test]
    fn a_steady_profile_beside_netflix_is_not_the_egg() {
        assert!(!detect(&[profile(NETFLIX_LIVE, LIVE_TOTALS, &steady()), netflix()].concat()));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let log = [live(), netflix()].concat();
        assert!(!detect(&log[..2 * RECORD_LEN - 1]));
        assert!(!detect(&[log.as_slice(), &log[..10]].concat()));
    }

    #[test]
    fn an_invalid_marker_voids_the_log() {
        let invalid = encode(INVALID, 0, &Totals::default(), &[0; BINS]).unwrap();
        assert!(!detect(&invalid));
        assert!(!detect(&[live(), netflix(), invalid].concat()));
    }

    #[test]
    fn a_repeated_profile_is_fine_unless_its_counts_or_totals_differ() {
        let log = [live(), netflix()].concat();
        assert!(detect(&log.repeat(2)));
        assert!(!detect(&[log.clone(), profile(NETFLIX_LIVE, LIVE_TOTALS, &steady())].concat()));
        let other_totals = Totals { packets: 16_139, bytes: 1 };
        assert!(!detect(&[log, profile(NETFLIX, other_totals, &steady())].concat()));
    }

    #[test]
    fn at_most_sixteen_sources_and_the_claim_cap() {
        let fifteen: Vec<u8> = (1..16).flat_map(|k| profile(NETFLIX_LIVE + k, LIVE_TOTALS, &bursty())).collect();
        let sixteen = [fifteen, netflix()].concat();
        assert!(detect(&sixteen));
        assert!(!detect(&[sixteen, live()].concat()));
        let copies = LOG_CAP / RECORD_LEN + 1;
        assert!(!detect(&[live(), netflix()].concat().repeat(copies / 2 + 1)));
    }
}
