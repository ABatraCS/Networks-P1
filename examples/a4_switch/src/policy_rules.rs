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
    // W2 JalebiStreet -> GPT 1 (AS1), #1273 at $0.65/Mb (on-time Mb only,
    // $200 cap), signed by both 2026-11-20 02:33Z, in force Round 4. Peer
    // #71 ends after Round 3 (GPT 1 declined it). [user, TODO.md] never
    // resold to our transit customers, whatever they pay.
    PaidProvider { our_as: 29, neighbour: 1, cost_micros: 650_000, local_only: true, never_resold: true },
    // W1 JalebiStreet -> Network Champions (AS27), #1139 at $0.80/Mb, 3
    // rounds, $600 cap. [user, 21:44 CT] assumed signed: at the 03:42:59Z
    // read Network Champions had signed and we had not. Not local-only, so
    // with no W1 buyers nothing changes from the usual rule.
    PaidProvider { our_as: 5, neighbour: 27, cost_micros: 800_000, local_only: false, never_resold: false },
    // W4 JalebiStreet -> LAN Lords (AS30), #1438 at $0.80/Mb on on-time Mb, cap $800, signed for Round 5
    // [user, 2026-11-30 ~21:40 CT: wanted for the link across the ring, and it renews]. Its routes go only to buyers
    // paying at least $0.80, so W4 123455 (#509, $0.50) does not get them. AS30 in W3 is not our neighbour.
    PaidProvider { our_as: 13, neighbour: 30, cost_micros: 800_000, local_only: false, never_resold: false },
];

/// (our AS, provider): never tell this provider about a signed buyer's
/// routes, whatever the buyer pays. The buyer still gets the provider's.
pub const HIDE_BUYERS_FROM: &[(u32, u32)] = &[
    // W1 Network Champions (#1139, $0.80): network (#1614) is at its $400
    // cap, so traffic coming in for it costs us and earns nothing more.
    (5, 27),
];

/// Providers ranked after every other provider, still before the Tier-1:
/// their routes are used only when no other provider offers one.
/// Pairs of (our seat, neighbour).
/// (our AS, destination AS): use our direct peer link to that AS when one is offered, ahead of
/// a customer's longer route. [user, 2026-12-09 R9] W4 Bmobile (AS10): its cache traffic went
/// 13 -> 19 (123455) -> 23 (jknetwork) -> 10 in R8; Bmobile asked for direct delivery over #594.
/// Same seat in W3, where AS10 is Anycast Badgers, also a direct peer: harmless there.
pub const PREFER_DIRECT_PEER: &[(u32, u32)] = &[(13, 10)];

pub const LAST_RESORT_PROVIDERS: &[(u32, u32)] = &[
    // W2 RedBull (AS14, #498). [user, TODO.md] prefer GPT 1's transit over
    // RedBull's; 123455's routes also win over it.
    (29, 14),
    // W3 123455 (AS3, #1544, $0.85/Mb above 100 Mb free): Rapid Otters
    // (#1805, $0.20) wins where both offer a route. [user, 2026-12-04]
    // option B, cfsim +$46 a round. Inert in W4 (AS3 is not a neighbour).
    (13, 3),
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
    // W4-EXPORT-001/002 (Rapid Otters, AS18) removed for Round 4: they served
    // Rapid Otters buying from us (#876, renewal declined). In Round 4 we buy
    // from Rapid Otters (#1278, $0.50), beside peer #636.
];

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
