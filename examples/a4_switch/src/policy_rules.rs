//! Explicit exceptions to the usual export policy.
//!
//! Entries use our seat and the neighbour's seat, NOT team IDs. Policy input
//! has no world or round number. See a4-notes/routing-policy.md for decisions,
//! evidence, rollout status and the limits of this matching scheme.

/// A neighbour whose connectivity is reserved for our own homes/companies:
/// keep its selected routes internal and export only our own destinations to it.
pub struct LocalOnlyNeighbour {
    #[allow(dead_code)] // read by policy_rule_meta tests and a4_export_audit
    pub id: &'static str,
    pub our_as: u32,
    pub neighbour: u32,
}

pub const LOCAL_ONLY_NEIGHBOURS: &[LocalOnlyNeighbour] = &[
    // W2-EXPORT-001: W2 JalebiStreet -> 123455, ordinary cross-ring provider.
    // W4 also has neighbour AS19, but our seat there is AS13.
    LocalOnlyNeighbour { id: "W2-EXPORT-001", our_as: 29, neighbour: 19 },
    // W2-EXPORT-002: W2 JalebiStreet -> RedBull, microwave cross-ring
    // provider (file #498, $0.85/Mb). Same reason: we pay per Mb, so its
    // routes serve only our own homes/companies. W3/W4 also have an AS14,
    // but our seat there is AS13.
    LocalOnlyNeighbour { id: "W2-EXPORT-002", our_as: 29, neighbour: 14 },
];

/// A route swap with a peer: an export the usual rule forbids (a peer's
/// route to another peer), limited to one direct peer route per destination.
/// Fires only when we are `our_as`, announce to a peer in `to`, and the route
/// we use to a destination in `dests` was learned directly from that
/// destination as a peer (`as_path == [dest]`). Anything it learned from that
/// AS for third parties is still not passed on. `LOCAL_ONLY_NEIGHBOURS`
/// takes precedence. Delete an entry to remove that direction.
pub struct PeerSwapExport {
    #[allow(dead_code)] // read by policy_rule_meta tests and a4_export_audit
    pub id: &'static str,
    pub our_as: u32,
    pub to: &'static [u32],
    pub dests: &'static [u32],
}

const W1_SECTOR_0: &[u32] = &[1, 2, 3, 4];

pub const PEER_SWAP_EXPORTS: &[PeerSwapExport] = &[
    // W1-EXPORT-001 (agreed with AS10, LAN Lords; paid-peering template,
    // label "peer"): tell AS10 our direct peer routes to sector 0, so AS10
    // reaches ASes 1-4 through us. 1 and 2 matter only once we peer with them.
    PeerSwapExport { id: "W1-EXPORT-001", our_as: 5, to: &[10], dests: W1_SECTOR_0 },
    // W1-EXPORT-002, return direction: PROPOSED to AS10, NOT YET CONFIRMED.
    // Tell our sector-0 peers our direct peer route to AS10, so they reach
    // AS10 through us. If AS10 declines, delete this one entry; the forward
    // entry above stands on its own.
    PeerSwapExport { id: "W1-EXPORT-002", our_as: 5, to: W1_SECTOR_0, dests: &[10] },
    // ROUND 3 ONLY. Policy input has no round number, so this cannot expire
    // itself: delete both W4 entries before the Round 4 cutoff unless a
    // transit file with Rapid Otters is in force for that round.
    // W4-EXPORT-001 (Rapid Otters, AS18, buys transit from us in file #876,
    // Round 3 only, beside peering #636, Rounds 3-5): tell AS18 our direct
    // peer routes to sectors 2 and 3, so it reaches them through us even if
    // the platform labels it a peer. If it is labelled our customer, the
    // usual rule already does this.
    // Our seat is AS13 in W3 too, where AS18 is Lucky Comets: this fires
    // there only if W3 peering #809 with Lucky Comets is signed.
    PeerSwapExport { id: "W4-EXPORT-001", our_as: 13, to: &[18], dests: W4_RAPID_OTTERS_REACH },
    // W4-EXPORT-002, return direction: tell those peers our direct route to
    // AS18, so they reach Rapid Otters through us.
    PeerSwapExport { id: "W4-EXPORT-002", our_as: 13, to: W4_RAPID_OTTERS_REACH, dests: &[18] },
];

/// W4: our sector-2 peers (GPT 2, Bmobile, Network Champions, Stray Otters)
/// and sector-3 sector-mates (Lucky Comets, Anycast Owls, boneless).
const W4_RAPID_OTTERS_REACH: &[u32] = &[9, 10, 11, 12, 14, 15, 16];
