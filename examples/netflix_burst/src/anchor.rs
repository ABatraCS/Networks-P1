//! The anchor: a burster counts only beside a Netflix-like sender, another
//! source in its /24 whose TCP data averages Netflix's big packets.

use std::collections::BTreeMap;

/// Netflix main averaged 988 B with egg 1 on; Vault, S3's other customer, 500 B.
pub const MIN_MEAN_BYTES: u64 = 750;
/// Ten packets a second over the 39 s window, so a stray packet is not a sender.
pub const MIN_PACKETS: u64 = 390;

/// One source's TCP data from S3's host ports over the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Totals {
    pub packets: u64,
    pub bytes: u64,
}

pub fn is_netflix_like(totals: &Totals) -> bool {
    totals.packets >= MIN_PACKETS && totals.bytes >= MIN_MEAN_BYTES * totals.packets
}

pub fn same_slash_24(a: u32, b: u32) -> bool {
    a >> 8 == b >> 8
}

/// Whether some other source in `burster`'s /24 is Netflix-like.
pub fn anchored(burster: u32, sources: &BTreeMap<u32, Totals>) -> bool {
    sources.iter().any(|(&ip, totals)| ip != burster && same_slash_24(ip, burster) && is_netflix_like(totals))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NETFLIX_LIVE: u32 = 0x0a11_48c8; // 10.17.72.200
    const NETFLIX: u32 = 0x0a11_4873; // 10.17.72.115
    const VAULT: u32 = 0x0a1b_3c0d; // 10.27.60.13

    /// Truth run 2's totals: Netflix 16,139 packets of 988 B, Vault 5,128 of 500 B.
    fn netflix() -> Totals {
        Totals { packets: 16_139, bytes: 16_139 * 988 }
    }

    fn vault() -> Totals {
        Totals { packets: 5_128, bytes: 5_128 * 500 }
    }

    fn live() -> Totals {
        Totals { packets: 5_850, bytes: 5_850 * 1000 }
    }

    #[test]
    fn netflix_is_netflix_like_and_vault_is_not() {
        assert!(is_netflix_like(&netflix()));
        assert!(!is_netflix_like(&vault()));
    }

    #[test]
    fn the_mean_packet_bound_is_inclusive_at_750_bytes() {
        assert!(is_netflix_like(&Totals { packets: 1000, bytes: 750_000 }));
        assert!(!is_netflix_like(&Totals { packets: 1000, bytes: 749_999 }));
    }

    #[test]
    fn fewer_than_390_packets_is_not_a_sender() {
        assert!(is_netflix_like(&Totals { packets: 390, bytes: 390 * 1000 }));
        assert!(!is_netflix_like(&Totals { packets: 389, bytes: 389 * 1000 }));
        assert!(!is_netflix_like(&Totals::default()));
    }

    #[test]
    fn netflix_live_is_anchored_by_netflix_in_its_slash_24() {
        let sources = BTreeMap::from([(NETFLIX_LIVE, live()), (NETFLIX, netflix()), (VAULT, vault())]);
        assert!(anchored(NETFLIX_LIVE, &sources));
    }

    #[test]
    fn a_burster_beside_vault_alone_is_not_anchored() {
        let vault_live = VAULT + 0x80;
        let sources = BTreeMap::from([(vault_live, live()), (VAULT, vault()), (NETFLIX, netflix())]);
        assert!(!anchored(vault_live, &sources));
    }

    #[test]
    fn a_netflix_like_sender_in_another_slash_24_does_not_anchor() {
        let next_door = NETFLIX + 0x100; // 10.17.73.115
        let sources = BTreeMap::from([(NETFLIX_LIVE, live()), (next_door, netflix())]);
        assert!(!anchored(NETFLIX_LIVE, &sources));
    }

    #[test]
    fn a_burster_does_not_anchor_itself() {
        let sources = BTreeMap::from([(NETFLIX_LIVE, live())]);
        assert!(is_netflix_like(&live()));
        assert!(!anchored(NETFLIX_LIVE, &sources));
    }
}
