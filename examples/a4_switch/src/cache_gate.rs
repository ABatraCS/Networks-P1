//! Shared-cache gate: drop our caches' packets to partners that have not
//! signed a cache-access agreement (`cache_access.txt`).
//!
//! Our caches send Web and Video from `10.<our AS>.64.0/18` (third octet
//! 64-127; our homes and companies use 1-3, 17-19, 32 and 129-131) to homes
//! at `10.<partner AS>.x.x`. Stage three builds a key from those two fields
//! and stores it in metadata `META`; stage four, after the trace mark and
//! the Tier-1 drop, looks it up in the probe table. An entry there exists
//! only for a blocked (our AS, their AS) pair and drops the packet, so a
//! blocked partner's cache traffic dies at the first of our switches (the
//! access switch the cache sits on), and sampled drops show in the diary's
//! drop causes (reason: policy). No stage is added.
//!
//! The key (there is no shift instruction, so fields are masked in place and
//! the destination octet is moved up by eight doublings):
//!   KEY | (ip_dst & 0x00FF0000) << 8 | (ip_src & 0x00FFC000)
//!   bit 34 | bits 24-31 their AS | bits 16-23 source AS | bits 14-15 = 01
//! Only a packet whose source is our own cache range and whose destination
//! is a blocked partner matches. Our own homes, other ASes' caches (transit
//! through us) and every non-cache packet miss, so the entries can sit on
//! every switch. The first octet is not checked: every address in the game
//! is in 10/8.
use switch_program_sdk::wire;
use switch_program_sdk::*;

/// Key space of the gate entries in the probe table (sample keys use bit
/// 32, Tier-1 drop keys bit 33, probe keys stay below 2^32).
pub const KEY: u64 = 1 << 34;

/// Blocked (our AS, their AS) seats, from `cache_access.txt` via build.rs.
/// World 3 and World 4 rows are merged: our seat is AS13 in both.
pub const BLOCKED: &[(u32, u32)] = include!(concat!(env!("OUT_DIR"), "/cache_access.rs"));

/// The ASes whose cache traffic AS `as_id` drops (never its own).
pub fn blocked_for(blocked: &[(u32, u32)], as_id: u32) -> Vec<u32> {
    blocked.iter().filter(|&&(us, them)| us == as_id && them != as_id).map(|&(_, them)| them).collect()
}

/// The key stage three computes for a packet from `src` to `dst`.
pub fn key(src: u32, dst: u32) -> u64 {
    KEY | ((dst as u64 & 0x00FF_0000) << 8) | (src as u64 & 0x00FF_C000)
}

/// The key of a cache packet from AS `us` to a home of AS `them`.
pub fn seat_key(us: u32, them: u32) -> u64 {
    key(0x0a00_4000 | (us & 0xff) << 16, 0x0a00_0000 | (them & 0xff) << 16)
}

/// Drop entries for the probe table, one per blocked partner of `as_id`.
pub fn entries(blocked: &[(u32, u32)], as_id: u32) -> Vec<TableEntry> {
    blocked_for(blocked, as_id)
        .into_iter()
        // Stage three puts the DSCP in the key's low bits; a cache sends Web and Video.
        .flat_map(|them| [wire::A4_WEB, wire::A4_VIDEO].map(|d| (them, d)))
        .map(|(them, dscp)| {
            let key = seat_key(as_id, them) | dscp as u64;
            TableEntry { id: wire::EntryIdW(key), key, prefix_len: 64, priority: 0, action: TableAction::Drop }
        })
        .collect()
}
