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

// (world, our AS, seller AS, platform relation, price in micros/Mb, refund).
// Only the refund rows can identify a world without any other route context.
type BuyRate = (u32, u32, u32, u8, u64, bool);
const BUY_RATES: &[BuyRate] = include!("refund_buys.generated.rs");

fn refund_buy(rates: &[BuyRate], me: u32, other: u32, rel: u8) -> Option<&BuyRate> {
    rates.iter().find(|&&(_, us, seller, label, _, refund)| refund && (us, seller, label) == (me, other, rel))
}

impl Tables<'_> {
    /// `x` is a signed transit buyer of ours, under a label a buyer can
    /// have (customer, or peer when a peer file runs beside the transit).
    fn buyer(&self, me: u32, x: u32, rel: u8) -> Option<&Buyer> {
        if !matches!(rel, wire::A4_CUSTOMER | wire::A4_PEER) {
            return None;
        }
        self.signed.iter().find(|b| {
            // The $0.60 R9 file #2212 is W4 Rapid Otters, a customer
            // after their peering ends. W3 Lucky Comets is only a peer.
            b.our_as == me && b.their_as == x
                && (me, x, rel, b.price_micros) != (13, 18, wire::A4_PEER, 600_000)
        })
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

// W4 #509 bills crossings with 123455, but refunds up to $50 below 90%
// on time. Prefer the direct, zero-price peers we verified for R9 when
// 123455 is otherwise our next hop for their own blocks. This also lets us
// advertise those blocks to 123455 instead of learning them back from it.
// W3 shares our seat, but its AS19 is labelled peer under the parallel files.
const REFUND_CUSTOMER: (u32, u32, u8) = (13, 19, wire::A4_CUSTOMER);
const W4_FREE_PEERS: &[u32] = &[11, 12, 14, 15, 16, 20];

fn is_refund_customer(me: u32, neighbour: u32, rel: u8) -> bool {
    (me, neighbour, rel) == REFUND_CUSTOMER
}

pub fn rank(input: &RankInputW) -> usize {
    rank_priced(input, &LIVE, BUY_RATES)
}

pub fn announce(input: &AnnounceInputW) -> bool {
    if let Some(answer) = refund_announce(input, &LIVE, BUY_RATES) {
        return answer;
    }
    announce_with(input, &LIVE)
}

/// Gao-Rexford: customer, then peer, then provider (last-resort providers
/// after the others), with the Tier-1 last; then the shortest AS path; then the lowest AS path, so
/// the choice never depends on the order of the list. A signed transit
/// buyer's routes count as a customer's whatever their label: carrying
/// traffic to it earns its price, as a customer's does.
#[cfg(test)]
pub fn rank_with(input: &RankInputW, t: &Tables) -> usize {
    rank_priced(input, t, &[])
}

fn rank_priced(input: &RankInputW, t: &Tables, rates: &[BuyRate]) -> usize {
    if crate::policy_rules::PREFER_DIRECT_PEER.contains(&(input.as_id, input.dest)) {
        if let Some(i) = input.routes.iter().position(|r| r.rel == wire::A4_PEER && r.as_path.len() == 1 && r.neighbour == input.dest) {
            return i;
        }
    }
    let world = input.routes.iter().find_map(|r| refund_buy(rates, input.as_id, r.neighbour, r.rel).map(|row| row.0));
    let rate = |r: &wire::PolicyRouteW| {
        let world = world?;
        rates.iter().find(|&&(w, us, seller, label, _, _)| {
            (w, us, seller, label) == (world, input.as_id, r.neighbour, r.rel)
        })
    };
    let cost = |r: &wire::PolicyRouteW| match r.rel {
        // A parallel peer file can hide a paid provider behind a peer label.
        _ if rate(r).is_some() => 3 + u8::from(t.last_resort.contains(&(input.as_id, r.neighbour))),
        _ if t.buyer(input.as_id, r.neighbour, r.rel).is_some() => 1,
        wire::A4_CUSTOMER => 1, // a customer pays you to carry it
        wire::A4_PEER => 2,     // free
        wire::A4_PROVIDER if t.last_resort.contains(&(input.as_id, r.neighbour)) => 4,
        _ => 3, // a provider charges you
    };
    let ordinary = (0..input.routes.len())
        .min_by_key(|&i| {
            let r = &input.routes[i];
            (r.rel == wire::A4_TIER1, cost(r), r.as_path.len(), r.as_path.clone())
        })
        .unwrap_or(0);
    if W4_FREE_PEERS.contains(&input.dest)
        && input.routes.get(ordinary).is_some_and(|r| is_refund_customer(input.as_id, r.neighbour, r.rel))
    {
        if let Some(direct) = input.routes.iter().position(|r| {
            r.rel == wire::A4_PEER && r.neighbour == input.dest && r.as_path == [input.dest]
                && rate(r).is_none() && t.provider(input.as_id, r.neighbour).is_none()
        }) {
            return direct;
        }
    }
    if world.is_none() || input.routes.get(ordinary).and_then(rate).is_none() {
        return ordinary;
    }
    // Only compare providers with a known price. A customer, a free peer,
    // or an ordinary winner whose price is unknown retains precedence.
    // rank sees neither the class nor live delivery or allowance meters.
    // Price assumes successful service after the free allowance.
    input.routes.iter().enumerate()
        .filter_map(|(i, r)| {
            let &(_, _, _, _, price, refund) = rate(r)?;
            Some(((price, r.as_path.len(), !refund, &r.as_path), i))
        })
        .min_by_key(|(key, _)| *key)
        .map_or(ordinary, |(_, i)| i)
}

/// A paid provider labelled peer must not receive the routes meant for a
/// same-numbered customer in another world. Check both resale directions.
fn refund_announce(input: &AnnounceInputW, t: &Tables, rates: &[BuyRate]) -> Option<bool> {
    let me = input.as_id;
    let r = &input.route;
    let provider = |n, rel| refund_buy(rates, me, n, rel);
    let from = provider(r.neighbour, r.rel);
    let to = provider(input.to, input.to_rel);
    let (buy, customer, rel) = match (from, to) {
        (None, None) => return None,
        (_, _) if r.rel == wire::A4_OWN => return Some(true),
        (Some(_), Some(_)) => return Some(false),
        (Some(buy), None) => (buy, input.to, input.to_rel),
        (None, Some(buy)) => (buy, r.neighbour, r.rel),
    };
    // At shared seat AS13 a peer may match the other world's signed buyer.
    // A true customer label confirms this neighbour buys service here too.
    let confirmed_buyer = me != 13 || rel == wire::A4_CUSTOMER;
    let can_resell = confirmed_buyer && !t.provider(me, buy.2).is_some_and(|p| p.never_resold)
        && !is_refund_customer(me, customer, rel)
        && !(to.is_some() && HIDE_BUYERS_FROM.contains(&(me, buy.2)));
    Some(can_resell && input.to != input.dest && !r.as_path.contains(&input.to)
        && t.buyer(me, customer, rel).is_some_and(|b| b.price_micros >= buy.4))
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
            Some(p) => !is_refund_customer(me, input.to, input.to_rel) && profitable(b, p),
            None if from_buyer.is_some() => true,
            None => matches!(r.rel, wire::A4_CUSTOMER | wire::A4_PEER),
        });
    }
    let b = from_buyer.unwrap();
    Some(match to_provider {
        Some(p) => !is_refund_customer(me, r.neighbour, r.rel) && profitable(b, p)
            && !HIDE_BUYERS_FROM.contains(&(me, p.neighbour)),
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

#[cfg(test)]
mod refund_tests {
    use super::*;
    use wire::{PolicyRouteW, A4_CUSTOMER, A4_PEER, A4_PROVIDER, A4_TIER1};

    const RATES: &[BuyRate] = &[
        (3, 13, 19, A4_PEER, 500_000, true),
        (3, 13, 3, A4_PROVIDER, 850_000, false),
        (3, 13, 30, A4_PROVIDER, 200_000, false),
    ];

    fn route(neighbour: u32, rel: u8) -> PolicyRouteW {
        PolicyRouteW { neighbour, rel, as_path: vec![neighbour, 23] }
    }

    #[test]
    fn r9_rapid_otters_does_not_extend_w3_lucky_comets_peering() {
        let buyers = [Buyer { our_as: 13, their_as: 18, price_micros: 600_000 }];
        let tables = Tables { signed: &buyers, ..LIVE };
        assert!(tables.buyer(13, 18, A4_CUSTOMER).is_some());
        assert!(tables.buyer(13, 18, A4_PEER).is_none());
    }

    #[test]
    fn w4_bmobile_direct_peer_beats_customer_path() {
        let q = RankInputW { as_id: 13, dest: 10, routes: vec![
            PolicyRouteW { neighbour: 19, rel: A4_CUSTOMER, as_path: vec![19, 23, 10] },
            PolicyRouteW { neighbour: 10, rel: A4_PEER, as_path: vec![10] },
            PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 10] },
        ] };
        assert_eq!(q.routes[rank_priced(&q, &LIVE, &[])].neighbour, 10);
        assert_eq!(q.routes[rank_priced(&q, &LIVE, RATES)].neighbour, 10);
        // Other destinations keep the usual rule: the customer wins.
        let other = RankInputW { dest: 23, ..q.clone() };
        assert_eq!(other.routes[rank_priced(&other, &LIVE, &[])].neighbour, 19);
    }

    #[test]
    fn refund_customer_can_use_the_direct_peer_we_can_announce() {
        let buyers = [Buyer { our_as: 13, their_as: 19, price_micros: 500_000 }];
        let tables = Tables { signed: &buyers, ..LIVE };
        let mut q = RankInputW { as_id: 13, dest: 14, routes: vec![
            PolicyRouteW { neighbour: 19, rel: A4_CUSTOMER, as_path: vec![19, 14] },
            PolicyRouteW { neighbour: 14, rel: A4_PEER, as_path: vec![14] },
        ] };
        let chosen = rank_priced(&q, &tables, RATES);
        assert_eq!(q.routes[chosen].neighbour, 14);
        assert!(announce_with(&AnnounceInputW {
            as_id: q.as_id, dest: q.dest, route: q.routes[chosen].clone(), to: 19, to_rel: A4_CUSTOMER,
        }, &tables));

        q.routes[1].rel = A4_PROVIDER;
        assert_eq!(rank_priced(&q, &tables, RATES), 0);
        q.routes.pop();
        assert_eq!(rank_priced(&q, &tables, RATES), 0);

        q.routes = vec![
            PolicyRouteW { neighbour: 19, rel: A4_PEER, as_path: vec![19, 14] },
            PolicyRouteW { neighbour: 14, rel: A4_PEER, as_path: vec![14] },
        ];
        assert_eq!(rank_priced(&q, &tables, &[]), 0, "W3's AS19 peer is not #509");
    }

    #[test]
    fn compares_only_offered_provider_routes_in_the_identified_world() {
        let mut query = RankInputW { as_id: 13, dest: 23, routes: vec![route(3, A4_PROVIDER), route(19, A4_PEER)] };
        let chosen = |q: &RankInputW| q.routes[rank_priced(q, &LIVE, RATES)].neighbour;
        assert_eq!(chosen(&query), 19);
        query.routes.push(route(30, A4_PROVIDER));
        assert_eq!(chosen(&query), 30);
        query.routes.push(route(15, A4_PEER));
        assert_eq!(chosen(&query), 15);
        query.routes[1].rel = A4_CUSTOMER; // the W4 AS19 buyer
        assert_eq!(chosen(&query), 19);
        query.routes = vec![route(13, A4_PROVIDER), route(100, A4_TIER1)];
        assert_eq!(chosen(&query), 13);
    }

    #[test]
    fn refund_provider_is_not_a_shared_seat_customer_for_export() {
        let mut query = AnnounceInputW { as_id: 13, dest: 23, route: route(19, A4_PEER), to: 15, to_rel: A4_PEER };
        assert_eq!(refund_announce(&query, &LIVE, RATES), Some(false));
        query.route = route(15, A4_PEER);
        query.to = 19;
        assert_eq!(refund_announce(&query, &LIVE, RATES), Some(false));
        query.to_rel = A4_CUSTOMER;
        assert_eq!(refund_announce(&query, &LIVE, RATES), None);
        let buyers = [Buyer { our_as: 13, their_as: 15, price_micros: 600_000 }];
        let tables = Tables { signed: &buyers, ..LIVE };
        query.to_rel = A4_PEER;
        assert_eq!(refund_announce(&query, &tables, RATES), Some(false));
        query.route.rel = A4_CUSTOMER;
        assert_eq!(refund_announce(&query, &tables, RATES), Some(true));
    }
}
