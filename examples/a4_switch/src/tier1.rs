//! Keep money-losing classes off the Tier-1.
//!
//! Every Mb on a Tier-1 link costs `tier1_fee_per_mb` ($1.50) in each
//! direction. Web and Video earn at most $1/Mb from a home and arrive late
//! about 40% of the time (PR 42, 18 timing-jittered runs per world), and
//! Trading over it was never on time. So a packet of a class in `DROP` whose
//! route leaves the AS through the Tier-1 is dropped at the first of our
//! switches that sees it, instead of being carried to a hub and paid for.
//!
//! Calls are kept by default. The Tier-1 path is 6+32+32+6 = 76 ms against
//! their 80 ms target. The practice world runs the Tier-1 at 1/10 rate
//! (4 Mb/s) with the same 12,500-byte buffer, so a full queue adds up to
//! 25 ms a hop and no Call over it is on time there; at the real 40 Mb/s it
//! is 2.5 ms, and the handout says Calls arrive over the Tier-1 "only
//! sometimes". Calls pay homes $35/Mb and Zoom is the largest contract.
//!
//! This covers our homes' and companies' traffic, and also anything a
//! neighbour hands us that would only leave over the Tier-1 (transit during
//! a failover, our own towns talking across a failed crossing with no
//! backup). Traffic arriving from the Tier-1 is untouched: dropping it
//! saves nothing, the fee is already paid.
//!
//! How: a route entry whose chosen route is the Tier-1's carries `FLAG` in
//! its entry id, which the route lookup leaves in the packet's metadata.
//! Stage four, after the trace mark, looks up `KEY | dscp` in the probe
//! table for flagged packets only; an entry there drops the packet. Marked
//! packets are dropped after the mark, so the diary's drop causes count the
//! drops (reason: policy). No stage is added.
use std::collections::BTreeSet;
use switch_program_sdk::wire::{self, A4InfoW};
use switch_program_sdk::*;

/// Bit of a route entry id set when that route leaves through the Tier-1.
pub const FLAG: u64 = 1 << 32;
/// Key space of the drop entries in the probe table (sample keys use bit
/// 32, probe keys stay below it).
pub const KEY: u64 = 1 << 33;

pub const WEB: u8 = 1;
pub const VIDEO: u8 = 2;
pub const CALLS: u8 = 3;
pub const TRADING: u8 = 4;

/// DSCP values dropped at a Tier-1 exit, as a bit mask (bit d for DSCP d).
/// `A4_TIER1_DROP=web,video,trading make program` picks the classes; `all`
/// is every DSCP, `none` turns the rule off. Unset: Web, Video and Trading.
/// On a local copy of the practice world at real rates (every rate and
/// capacity ×10, same buffers; one run, AS 1, no agreements) this delivered
/// 16.7 of 30 Mb of Calls on time for $1,108, against 7.8 Mb and $581 when
/// Calls are dropped too. On the stock 1/10-scale practice world it is about
/// $33 a run worse, since no Call over the Tier-1 is on time there.
pub const DROP: u64 = match option_env!("A4_TIER1_DROP") {
    Some(s) => parse(s.as_bytes()),
    None => bit(WEB) | bit(VIDEO) | bit(TRADING),
};

const fn bit(dscp: u8) -> u64 {
    1 << dscp
}

const fn word(s: &[u8], from: usize, to: usize) -> u64 {
    const fn is(s: &[u8], from: usize, to: usize, w: &[u8]) -> bool {
        if to - from != w.len() {
            return false;
        }
        let mut i = 0;
        while i < w.len() {
            if s[from + i] != w[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    if is(s, from, to, b"web") {
        bit(WEB)
    } else if is(s, from, to, b"video") {
        bit(VIDEO)
    } else if is(s, from, to, b"calls") {
        bit(CALLS)
    } else if is(s, from, to, b"trading") {
        bit(TRADING)
    } else if is(s, from, to, b"all") {
        u64::MAX
    } else if is(s, from, to, b"none") {
        0
    } else {
        panic!("A4_TIER1_DROP: use web, video, calls, trading, all or none, comma separated")
    }
}

const fn parse(s: &[u8]) -> u64 {
    let (mut mask, mut from, mut i) = (0, 0, 0);
    while i <= s.len() {
        if i == s.len() || s[i] == b',' {
            mask |= word(s, from, i);
            from = i + 1;
        }
        i += 1;
    }
    mask
}

/// The prefixes whose chosen route is the Tier-1's (in practice its
/// `0.0.0.0/0`). Our own blocks never are: they are delivered inside.
pub fn prefixes(info: &A4InfoW) -> BTreeSet<(u32, u8)> {
    info.routes
        .iter()
        .filter(|r| r.rel == wire::A4_TIER1)
        .map(|r| (r.addr, r.len))
        .filter(|&(a, l)| !info.own.iter().any(|p| p.addr == a && p.len == l))
        .collect()
}

/// A route entry's id: `n`, with `FLAG` if the prefix leaves via the Tier-1.
pub fn route_id(n: u64, tier1: &BTreeSet<(u32, u8)>, addr: u32, len: u8) -> u64 {
    if tier1.contains(&(addr, len)) {
        n | FLAG
    } else {
        n
    }
}

/// Drop entries for the probe table, one per DSCP in `mask`.
pub fn entries(mask: u64) -> Vec<TableEntry> {
    (0..64u64)
        .filter(|d| mask & (1 << d) != 0)
        .map(|d| TableEntry {
            id: wire::EntryIdW(KEY | d),
            key: KEY | d,
            prefix_len: 64,
            priority: 0,
            action: TableAction::Drop,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_class_lists() {
        assert_eq!(parse(b"web,video,trading"), 0b10110);
        assert_eq!(parse(b"web,video,trading,calls"), 0b11110);
        assert_eq!(parse(b"none"), 0);
        assert_eq!(parse(b"all"), u64::MAX);
    }

    #[test]
    fn default_keeps_calls_and_drops_the_other_classes() {
        if option_env!("A4_TIER1_DROP").is_none() {
            assert_eq!(DROP, 0b10110);
        }
    }

    #[test]
    fn drop_keys_stay_apart_from_sample_and_probe_keys() {
        for e in entries(u64::MAX) {
            assert!(e.key >= KEY && e.key < KEY + 64);
            assert_eq!(e.key & FLAG, 0, "sample keys carry bit 32");
        }
    }
}
