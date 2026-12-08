//! Based on the supplied A4 starter, with explicit local-only, route-swap
//! and signed-transit-buyer rules.
//! Ranking follows the usual rule, except that a signed transit buyer's
//! routes rank as a customer's; export rules are in policy_rules.
//! A switch program that leaves out `policy_program!` gets the usual rule
//! without those exceptions.
//!
//! Before a round, the platform works out every AS's routes together. Over
//! and over, until nothing changes, it asks each AS:
//! - `rank`: of the routes your neighbours announced to you for one
//!   destination AS (and the Tier-1, always last in the list), which do you
//!   use? Your switches then forward that destination's traffic to that
//!   neighbour; which of the links to it they use is up to the switch code.
//! - `announce`: do you tell this neighbour about the route you use? If
//!   you do, it may send you traffic for that destination, and you carry it.
//!
//! You are only offered routes over your signed agreements. Routes through
//! the Tier-1 are never passed on. Every call runs on a fresh copy of your
//! program: the policy keeps nothing between calls and shares nothing with
//! your running switches.
use crate::policy_rules::{Buyer, PaidProvider, PeerSwapExport, HIDE_BUYERS_FROM};
use switch_program_sdk::wire::{self, AnnounceInputW, RankInputW};

/// Every table the policy reads. `LIVE` is what ships; tests pass others.
pub struct Tables<'a> {
    pub providers: &'a [PaidProvider],
    pub swaps: &'a [PeerSwapExport],
    pub signed: &'a [Buyer],
    pub last_resort: &'a [(u32, u32)],
}

pub const LIVE: Tables<'static> = Tables {
    providers: crate::policy_rules::PAID_PROVIDERS,
    swaps: crate::policy_rules::PEER_SWAP_EXPORTS,
    signed: crate::policy_rules::SIGNED,
    last_resort: crate::policy_rules::LAST_RESORT_PROVIDERS,
};

impl Tables<'_> {
    /// `x` is a signed transit buyer of ours, under a label a buyer can
    /// have (customer, or peer when a peer file runs beside the transit).
    fn buyer(&self, me: u32, x: u32, rel: u8) -> Option<&Buyer> {
        if !matches!(rel, wire::A4_CUSTOMER | wire::A4_PEER) {
            return None;
        }
        self.signed.iter().find(|b| b.our_as == me && b.their_as == x)
    }

    fn provider(&self, me: u32, x: u32) -> Option<&PaidProvider> {
        self.providers.iter().find(|p| p.our_as == me && p.neighbour == x)
    }
}

/// May a buyer paying `buyer` per Mb get traffic to or from provider `p`?
/// Equal price and cost is allowed (the Mb breaks even).
fn profitable(buyer: &Buyer, p: &PaidProvider) -> bool {
    !p.never_resold && buyer.price_micros >= p.cost_micros
}

pub fn rank(input: &RankInputW) -> usize {
    rank_with(input, &LIVE)
}

pub fn announce(input: &AnnounceInputW) -> bool {
    announce_with(input, &LIVE)
}

/// Gao-Rexford: customer, then peer, then provider (last-resort providers
/// after the others), with the Tier-1 last; then the shortest AS path; then the lowest AS path, so
/// the choice never depends on the order of the list. A signed transit
/// buyer's routes count as a customer's whatever their label: carrying
/// traffic to it earns its price, as a customer's does.
pub fn rank_with(input: &RankInputW, t: &Tables) -> usize {
    let cost = |r: &wire::PolicyRouteW| match r.rel {
        _ if t.buyer(input.as_id, r.neighbour, r.rel).is_some() => 1,
        wire::A4_CUSTOMER => 1, // a customer pays you to carry it
        wire::A4_PEER => 2,     // free
        wire::A4_PROVIDER if t.last_resort.contains(&(input.as_id, r.neighbour)) => 4,
        _ => 3, // a provider charges you
    };
    (0..input.routes.len())
        .min_by_key(|&i| {
            let r = &input.routes[i];
            (r.rel == wire::A4_TIER1, cost(r), r.as_path.len(), r.as_path.clone())
        })
        .unwrap_or(0)
}

/// Gao-Rexford: tell everyone about your own blocks and your customers'
/// (carrying traffic to them earns money); tell your customers about
/// everything; never pass a peer's or provider's route to another peer or
/// provider, or you carry traffic between two other networks for free.
/// Signed transit buyers are handled first (`buyer_announce`); then
/// local-only providers further restrict exports in both directions; then
/// agreed peer route swaps add a few peer-to-peer exports.
pub fn announce_with(input: &AnnounceInputW, t: &Tables) -> bool {
    let me = input.as_id;
    let r = &input.route;
    if r.rel == wire::A4_OWN {
        return true;
    }
    if let Some(answer) = buyer_announce(input, t) {
        return answer;
    }
    if t.providers.iter().any(|p| {
        p.local_only && p.our_as == me && (r.neighbour == p.neighbour || input.to == p.neighbour)
    }) {
        return false;
    }
    matches!(r.rel, wire::A4_CUSTOMER) || input.to_rel == wire::A4_CUSTOMER || peer_swap(input, t)
}

/// The signed-transit-buyer rules, or `None` when no buyer is involved (so
/// an empty list leaves every other decision exactly as before).
///
/// To a buyer: what a customer gets (customers', buyers', peers' routes),
/// plus a provider's routes only if that provider is in `PAID_PROVIDERS`
/// and passes `profitable`. A provider not in that table has no known cost,
/// so its routes are withheld from buyers.
///
/// A buyer's routes: to peers and customers, as a customer's are; to a
/// provider only if it is in `PAID_PROVIDERS` and passes `profitable`
/// (traffic it sends the buyer through us costs its price and earns the
/// buyer's).
fn buyer_announce(input: &AnnounceInputW, t: &Tables) -> Option<bool> {
    let me = input.as_id;
    let r = &input.route;
    let to_provider = t.provider(me, input.to);
    let to_buyer = t.buyer(me, input.to, input.to_rel).filter(|_| to_provider.is_none());
    let from_buyer = t.buyer(me, r.neighbour, r.rel);
    if to_buyer.is_none() && from_buyer.is_none() {
        return None;
    }
    // The platform never offers these calls (src/a4/mod.rs, fixed_point);
    // refuse them here too rather than rely on it.
    if r.neighbour == input.to || r.as_path.contains(&input.to) || input.dest == input.to {
        return Some(false);
    }
    let from_provider = t.provider(me, r.neighbour);
    if let Some(b) = to_buyer {
        return Some(match from_provider {
            Some(p) => profitable(b, p),
            None if from_buyer.is_some() => true,
            None => matches!(r.rel, wire::A4_CUSTOMER | wire::A4_PEER),
        });
    }
    let b = from_buyer.unwrap();
    Some(match to_provider {
        Some(p) => profitable(b, p) && !HIDE_BUYERS_FROM.contains(&(me, p.neighbour)),
        None => matches!(input.to_rel, wire::A4_CUSTOMER | wire::A4_PEER),
    })
}

/// A route swap from `PEER_SWAP_EXPORTS`: a peer's own route, learned
/// directly from it, passed to another peer we agreed to give it to.
fn peer_swap(input: &AnnounceInputW, t: &Tables) -> bool {
    let r = &input.route;
    input.to_rel == wire::A4_PEER
        && r.rel == wire::A4_PEER
        && r.neighbour == input.dest
        && r.as_path == [input.dest]
        && t.swaps.iter().any(|rule| {
            input.as_id == rule.our_as && rule.to.contains(&input.to) && rule.dests.contains(&input.dest)
        })
}
