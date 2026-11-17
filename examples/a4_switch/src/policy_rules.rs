//! Explicit exceptions to the usual export policy.
//!
//! Entries use our seat and the neighbour's seat, NOT team IDs. Policy input
//! has no world or round number. See a4-notes/routing-policy.md for decisions,
//! evidence, rollout status and the limits of this matching scheme.

/// A neighbour whose connectivity is reserved for our own homes/companies:
/// keep its selected routes internal and export only our own destinations to it.
pub struct LocalOnlyNeighbour {
    pub our_as: u32,
    pub neighbour: u32,
}

pub const LOCAL_ONLY_NEIGHBOURS: &[LocalOnlyNeighbour] = &[
    // W2-EXPORT-001: W2 JalebiStreet -> 123455, ordinary cross-ring provider.
    // W4 also has neighbour AS19, but our seat there is AS13.
    LocalOnlyNeighbour { our_as: 29, neighbour: 19 },
];

/// A route swap with a peer: an export the usual rule forbids (a peer's
/// route to another peer), limited to one direct peer route per destination.
/// Fires only when we are `our_as`, announce to a peer in `to`, and the route
/// we use to a destination in `dests` was learned directly from that
/// destination as a peer (`as_path == [dest]`). Anything it learned from that
/// AS for third parties is still not passed on. `LOCAL_ONLY_NEIGHBOURS`
/// takes precedence. Delete an entry to remove that direction.
pub struct PeerSwapExport {
    pub our_as: u32,
    pub to: &'static [u32],
    pub dests: &'static [u32],
}

const W1_SECTOR_0: &[u32] = &[1, 2, 3, 4];

pub const PEER_SWAP_EXPORTS: &[PeerSwapExport] = &[
    // W1-EXPORT-001 (agreed with AS10, LAN Lords; paid-peering template,
    // label "peer"): tell AS10 our direct peer routes to sector 0, so AS10
    // reaches ASes 1-4 through us. 1 and 2 matter only once we peer with them.
    PeerSwapExport { our_as: 5, to: &[10], dests: W1_SECTOR_0 },
    // W1-EXPORT-002, return direction: PROPOSED to AS10, NOT YET CONFIRMED.
    // Tell our sector-0 peers our direct peer route to AS10, so they reach
    // AS10 through us. If AS10 declines, delete this one entry; the forward
    // entry above stands on its own.
    PeerSwapExport { our_as: 5, to: W1_SECTOR_0, dests: &[10] },
];

/// A mutual transit partner (examples/agreements/mutual_transit): we sell it
/// transit as well as buy it, so we announce every route we use to it, not
/// only our own and our customers'. The game keeps one relationship per pair
/// (the first peer/transit link listed), and with us listed first as buyer
/// the partner is labelled our provider, so without this entry the usual
/// rule would give it only our own and our customers' routes.
/// `LOCAL_ONLY_NEIGHBOURS` takes precedence. Routes the partner gives us
/// stay provider routes: we do not pass them to our peers or providers.
pub struct MutualTransit {
    pub our_as: u32,
    pub partner: u32,
}

/// Agreed partners, in source. None is agreed yet. For local experiments,
/// `A4_MUTUAL_TRANSIT=1:3,5:10 make program` adds pairs (our_as:partner) to
/// a build without touching this table.
pub const MUTUAL_TRANSIT: &[MutualTransit] = &[];

const MUTUAL_TRANSIT_ENV: Option<&str> = option_env!("A4_MUTUAL_TRANSIT");

/// Whether `partner` is a mutual transit partner of `our_as`, in the table
/// or in the build's `A4_MUTUAL_TRANSIT` list.
pub fn mutual_transit(our_as: u32, partner: u32) -> bool {
    MUTUAL_TRANSIT.iter().any(|m| m.our_as == our_as && m.partner == partner)
        || MUTUAL_TRANSIT_ENV.is_some_and(|s| pairs_contain(s, our_as, partner))
}

/// Whether the list `"a:b,c:d"` holds the pair (our_as, partner). A
/// malformed entry matches nothing.
pub fn pairs_contain(list: &str, our_as: u32, partner: u32) -> bool {
    list.split(',').any(|pair| {
        let mut it = pair.trim().split(':').map(|n| n.trim().parse::<u32>());
        matches!((it.next(), it.next(), it.next()), (Some(Ok(a)), Some(Ok(b)), None) if a == our_as && b == partner)
    })
}
