//! Explicit exceptions to the usual export policy.
//!
//! Entries use our seat and the neighbour's seat, NOT team IDs. Policy input
//! has no world or round number. See a4-notes/routing-policy.md for decisions,
//! evidence, rollout status and the limits of this matching scheme.
//!
//! Money is in millionths of a dollar per Mb (850_000 = $0.85/Mb), so a
//! price comparison is exact.

/// A provider we pay per Mb. Its cost decides what a signed transit buyer
/// may get (`policy::announce`): we pass this provider's routes to a buyer,
/// and the buyer's routes to this provider, only if the buyer's price is at
/// least `cost_micros` (equal is fine: the resold Mb then breaks even).
pub struct PaidProvider {
    pub our_as: u32,
    pub neighbour: u32,
    /// What we pay this provider per Mb crossing between us, either way.
    pub cost_micros: u64,
    /// Keep its routes for our own homes/companies only and announce it
    /// nothing beyond our own blocks: the usual rule's exports are off for
    /// every neighbour that is not a signed transit buyer.
    pub local_only: bool,
    /// Never resell, whatever a buyer pays: its routes go to no buyer and no
    /// buyer's routes go to it. Set to `false` to let the price test decide.
    pub never_resold: bool,
}

pub const PAID_PROVIDERS: &[PaidProvider] = &[
    // W2-EXPORT-001: W2 JalebiStreet -> 123455, ordinary cross-ring provider
    // (#434, $0.85/Mb). [user] its routes may be resold, only to a signed
    // buyer paying at least our cost. W4 also has neighbour AS19, but our
    // seat there is AS13.
    PaidProvider { our_as: 29, neighbour: 19, cost_micros: 850_000, local_only: true, never_resold: false },
    // W2-EXPORT-002: W2 JalebiStreet -> RedBull, microwave cross-ring
    // provider (file #498, $0.85/Mb). [user] never resold: its 50 Mb/s
    // microwave link is already full with our own traffic. Lift that here
    // (never_resold: false) to let the price test decide instead. W3/W4
    // also have an AS14, but our seat there is AS13.
    PaidProvider { our_as: 29, neighbour: 14, cost_micros: 850_000, local_only: true, never_resold: true },
    // W1 JalebiStreet -> Network Champions (AS27, sector 6, cross-ring).
    // [user] treat as signed. Two open buy files: #1233 at $0.70/Mb and
    // #1139 at $0.80/Mb (both on-time only); $0.80 assumed until a person
    // says which was signed: change cost_micros here. Not local-only, so
    // with no buyers listed nothing changes from the usual rule.
    PaidProvider { our_as: 5, neighbour: 27, cost_micros: 800_000, local_only: false, never_resold: false },
    // W2 JalebiStreet -> GPT 1 (AS1), open buy offer #1273 at $0.65/Mb.
    // READY TO ENABLE once a person sees #1273 signed: uncomment. Local-only
    // like 123455, so only signed buyers paying at least $0.65 get its routes
    // (GPT 2 on #894 at $0.50 would otherwise get them as a customer). Note:
    // local-only also stops our customers' routes going to GPT 1 under the
    // peer file #71 if that still runs beside the transit.
    // PaidProvider { our_as: 29, neighbour: 1, cost_micros: 650_000, local_only: true, never_resold: false },
];

/// A route swap with a peer: an export the usual rule forbids (a peer's
/// route to another peer), limited to one direct peer route per destination.
/// Fires only when we are `our_as`, announce to a peer in `to`, and the route
/// we use to a destination in `dests` was learned directly from that
/// destination as a peer (`as_path == [dest]`). Anything it learned from that
/// AS for third parties is still not passed on. `PAID_PROVIDERS` local-only
/// entries take precedence. Delete an entry to remove that direction.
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
    // (Superseded by listing w4_rapid_otters_transit in signed.txt.)
    PeerSwapExport { our_as: 13, to: &[18], dests: W4_RAPID_OTTERS_REACH },
    // W4-EXPORT-002, return direction: tell those peers our direct route to
    // AS18, so they reach Rapid Otters through us.
    PeerSwapExport { our_as: 13, to: W4_RAPID_OTTERS_REACH, dests: &[18] },
];

/// W4: our sector-2 peers (GPT 2, Bmobile, Network Champions, Stray Otters)
/// and sector-3 sector-mates (Lucky Comets, Anycast Owls, boneless).
const W4_RAPID_OTTERS_REACH: &[u32] = &[9, 10, 11, 12, 14, 15, 16];

/// A team holding a signed `_transit` sell file with us. Whatever label the
/// platform gives it (customer, or peer when a peer file runs beside the
/// transit file), the policy treats it as a customer, within the price test
/// against `PAID_PROVIDERS`.
pub struct Buyer {
    pub our_as: u32,
    pub their_as: u32,
    /// Its file's price per Mb, in millionths of a dollar.
    pub price_micros: u64,
}

/// Signed transit buyers, from examples/a4_switch/signed.txt, resolved by
/// build.rs (src/signed_list.rs).
pub const SIGNED: &[Buyer] = include!(concat!(env!("OUT_DIR"), "/signed.rs"));
