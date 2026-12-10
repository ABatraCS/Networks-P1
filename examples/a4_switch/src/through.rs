//! Round 9 last-round scheme: what to do with traffic we only carry
//! (neither end is ours), by what forwarding one more Mb earns us.
//!
//! A drop entry sits in the probe table under the stage-three key
//! `cache_gate::key(src, dst) | dscp`. A dropped packet has already crossed
//! the border, so it is metered (as lost) and an every-Mb file still bills it.
use switch_program_sdk::wire::{self, A4InfoW};
use switch_program_sdk::*;
use std::collections::BTreeSet;

/// Parts to build, comma separated in `A4_THROUGH` (unset: all five, plan C;
/// `A4_THROUGH=none` builds without them):
/// `resale` capped buyers' traffic leaving through a provider we pay per Mb,
/// `trading` sector-mates' Trading, `mates` company traffic between two
/// sector-mates, `rival` GPT 1's Trading in World 1, `blackhole` per-Mb
/// buyers' traffic that leaves through no customer (every world).
const PARTS: &str = match option_env!("A4_THROUGH") {
    Some(s) => s,
    None => "queue,resale,trading,rival,mates,blackhole",
};

pub fn on(part: &str) -> bool {
    PARTS.split(',').any(|p| p == part)
}

/// (our AS, buyer at its cap or billed for every Mb, provider we pay).
const RESALE: &[(u32, u32, u32)] = &[(5, 8, 27)];
/// (our AS, buyer AS) of signed sell files billed on on-time Mb
/// (a4-notes/refund-probe-r9.md, submission/sell/README.md). Every other
/// signed buyer is billed per Mb crossed, so `blackhole` drops its traffic.
const ON_TIME_BUYERS: &[(u32, u32)] = &[
    (5, 1), (5, 2), (5, 4), (5, 7), (5, 9), (5, 10), (5, 11), (5, 12),
    (5, 23), (5, 25), (5, 28),
    (29, 26),
];
/// (our AS, rival AS) whose Trading we do not carry.
const RIVALS: &[(u32, u32)] = &[(5, 25)];
/// Third-octet quarters of the senders: west homes and companies, cache, east homes.
const QUARTERS: [u32; 3] = [0x0000, 0x4000, 0x8000];

fn drop(src: u32, quarter: u32, dst: u32, dscp: u8) -> TableEntry {
    let key = crate::cache_gate::key(0x0a00_0000 | src << 16 | quarter, 0x0a00_0000 | dst << 16) | dscp as u64;
    TableEntry { id: wire::EntryIdW(key), key, prefix_len: 64, priority: 0, action: TableAction::Drop }
}

pub fn mates(as_id: u32) -> Vec<u32> {
    let first = (as_id - 1) / 4 * 4 + 1;
    (first..first + 4).filter(|&a| a != as_id).collect()
}

/// Drops for a per-Mb buyer's packets to every other AS whose route leaves
/// through no customer of ours (a signed buyer counts, whatever its label).
pub fn blackhole(info: &A4InfoW) -> Vec<TableEntry> {
    let us = info.as_id;
    let signed = || crate::policy_rules::SIGNED.iter().filter(move |b| b.our_as == us).map(|b| b.their_as);
    let customers: BTreeSet<u32> = info
        .routes
        .iter()
        .filter(|r| r.rel == wire::A4_CUSTOMER)
        .filter_map(|r| r.as_path.first().copied())
        .chain(signed())
        .collect();
    let kept: BTreeSet<u32> = info
        .routes
        .iter()
        .filter(|r| r.as_path.first().is_some_and(|hop| customers.contains(hop)))
        .map(|r| r.addr >> 16 & 0xff)
        .collect();
    signed()
        .filter(|&b| !ON_TIME_BUYERS.contains(&(us, b)))
        .flat_map(|buyer| {
            let kept = &kept;
            (1..=32).filter(move |&d| d != us && d != buyer && !kept.contains(&d)).flat_map(move |d| {
                QUARTERS.into_iter().flat_map(move |q| {
                    [wire::A4_WEB, wire::A4_VIDEO, wire::A4_CALLS, wire::A4_TRADING].map(|dscp| drop(buyer, q, d, dscp))
                })
            })
        })
        .collect()
}

pub fn entries(info: &A4InfoW) -> Vec<TableEntry> {
    let us = info.as_id;
    let mut out = if on("blackhole") { blackhole(info) } else { Vec::new() };
    // The rest: World 1 only. W4 gained $14 a round in the sim, and its seat is also W3's.
    if us != 5 {
        out.sort_by_key(|e| e.key);
        out.dedup_by_key(|e| e.key);
        return out;
    }
    let mates = mates(us);
    let both = |a: u32, b: u32, dscp: u8| [drop(a, 0, b, dscp), drop(b, 0, a, dscp)];
    if on("trading") {
        for &m in &mates {
            for x in (1..=32).filter(|x| *x != us && !mates.contains(x)) {
                out.extend(both(m, x, wire::A4_TRADING));
            }
        }
    }
    if on("mates") {
        for &a in &mates {
            for &b in mates.iter().filter(|&&b| b != a) {
                for dscp in [wire::A4_WEB, wire::A4_VIDEO, wire::A4_CALLS] {
                    out.extend([0x0000, 0x8000].map(|q| drop(a, q, b, dscp)));
                }
            }
        }
    }
    if on("rival") {
        for &(_, r) in RIVALS.iter().filter(|r| r.0 == us) {
            for x in (1..=32).filter(|&x| x != us && x != r) {
                out.extend(both(r, x, wire::A4_TRADING));
            }
        }
    }
    if on("resale") {
        for &(_, buyer, provider) in RESALE.iter().filter(|r| r.0 == us) {
            let mut dests: Vec<u32> = info
                .routes
                .iter()
                .filter(|r| r.as_path.first() == Some(&provider) && r.rel == wire::A4_PROVIDER)
                .map(|r| r.addr >> 16 & 0xff)
                .collect();
            dests.sort_unstable();
            dests.dedup();
            for d in dests {
                for q in QUARTERS {
                    for dscp in [wire::A4_WEB, wire::A4_VIDEO, wire::A4_CALLS, wire::A4_TRADING] {
                        out.push(drop(buyer, q, d, dscp));
                    }
                }
            }
        }
    }
    out.sort_by_key(|e| e.key);
    out.dedup_by_key(|e| e.key);
    out
}
