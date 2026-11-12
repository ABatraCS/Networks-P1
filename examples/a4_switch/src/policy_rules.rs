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
