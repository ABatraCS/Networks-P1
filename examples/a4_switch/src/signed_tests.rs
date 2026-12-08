//! Signed transit buyers and the signed list (signed.txt -> SIGNED).
use crate::policy::{self, Tables};
use crate::policy_rules::{Buyer, PaidProvider, LAST_RESORT_PROVIDERS, PAID_PROVIDERS, PEER_SWAP_EXPORTS, SIGNED};
use crate::signed_list;
use switch_program_sdk::wire::*;

// ---------------------------------------------------------------------------
// Frozen copy of the policy as it was before signed buyers (p4-main 34f921f,
// policy.rs + policy_rules.rs), to prove an empty list changes nothing.
mod before {
    use switch_program_sdk::wire::{self, AnnounceInputW, RankInputW};
    // Synced to the Round 4 rule tables (GPT 1 added, W4 swaps gone, W2 RedBull last),
    // plus W3 123455 last (Round 7).
    const LOCAL_ONLY: &[(u32, u32)] = &[(29, 19), (29, 14), (29, 1)];
    const SWAPS: &[(u32, &[u32], &[u32])] = &[(5, &[10], &[1, 2, 3, 4]), (5, &[1, 2, 3, 4], &[10])];
    pub fn rank(input: &RankInputW) -> usize {
        let cost = |rel: u8| match rel {
            wire::A4_CUSTOMER => 1,
            wire::A4_PEER => 2,
            _ => 3,
        };
        let last = |r: &wire::PolicyRouteW| {
            [(29, 14), (13, 3)].contains(&(input.as_id, r.neighbour)) && r.rel == wire::A4_PROVIDER
        };
        (0..input.routes.len())
            .min_by_key(|&i| {
                let r = &input.routes[i];
                (r.rel == wire::A4_TIER1, cost(r.rel) + last(r) as u8, r.as_path.len(), r.as_path.clone())
            })
            .unwrap_or(0)
    }
    pub fn announce(input: &AnnounceInputW) -> bool {
        if input.route.rel != wire::A4_OWN
            && LOCAL_ONLY.iter().any(|&(our_as, n)| {
                input.as_id == our_as && (input.route.neighbour == n || input.to == n)
            })
        {
            return false;
        }
        matches!(input.route.rel, wire::A4_OWN | wire::A4_CUSTOMER)
            || input.to_rel == wire::A4_CUSTOMER
            || peer_swap(input)
    }
    fn peer_swap(input: &AnnounceInputW) -> bool {
        let r = &input.route;
        input.to_rel == wire::A4_PEER
            && r.rel == wire::A4_PEER
            && r.neighbour == input.dest
            && r.as_path == [input.dest]
            && SWAPS.iter().any(|&(our_as, to, dests)| {
                input.as_id == our_as && to.contains(&input.to) && dests.contains(&input.dest)
            })
    }
}

const EMPTY: &[Buyer] = &[];

fn tables<'a>(signed: &'a [Buyer]) -> Tables<'a> {
    Tables { providers: PAID_PROVIDERS, swaps: PEER_SWAP_EXPORTS, signed, last_resort: LAST_RESORT_PROVIDERS }
}

const SEATS: [u32; 5] = [1, 5, 13, 29, 30];
const NEIGHBOURS: [u32; 13] = [1, 3, 4, 9, 10, 11, 14, 18, 19, 20, 25, 28, 31];
const RELS: [u8; 4] = [A4_OWN, A4_CUSTOMER, A4_PEER, A4_PROVIDER];
const TO_RELS: [u8; 3] = [A4_CUSTOMER, A4_PEER, A4_PROVIDER];

/// Every announce question on a broad grid: our seat in each world plus a
/// stranger, neighbours that hit every rule, every label, direct and
/// two-hop paths, every recipient.
fn announce_grid() -> Vec<AnnounceInputW> {
    let mut out = Vec::new();
    for as_id in SEATS {
        for n in NEIGHBOURS {
            for rel in RELS {
                for far in [None, Some(2u32), Some(12), Some(13), Some(20)] {
                    let (dest, path, neighbour) = match (rel, far) {
                        (A4_OWN, None) => (as_id, vec![], as_id),
                        (A4_OWN, Some(_)) => continue,
                        (_, None) => (n, vec![n], n),
                        (_, Some(d)) if d == n || d == as_id => continue,
                        (_, Some(d)) => (d, vec![n, d], n),
                    };
                    for to in NEIGHBOURS {
                        if to == as_id || to == dest || path.contains(&to) {
                            continue; // the platform never asks these
                        }
                        for to_rel in TO_RELS {
                            out.push(AnnounceInputW {
                                as_id,
                                dest,
                                route: PolicyRouteW { neighbour, rel, as_path: path.clone() },
                                to,
                                to_rel,
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

fn rank_grid() -> Vec<RankInputW> {
    let mut out = Vec::new();
    let offers: Vec<PolicyRouteW> = NEIGHBOURS
        .iter()
        .flat_map(|&n| {
            [A4_CUSTOMER, A4_PEER, A4_PROVIDER].into_iter().flat_map(move |rel| {
                [vec![n, 20], vec![n, 7, 20]].into_iter().map(move |as_path| PolicyRouteW { neighbour: n, rel, as_path })
            })
        })
        .filter(|r| r.neighbour != 20 || r.as_path.len() == 2)
        .collect();
    for as_id in SEATS {
        // Every pair of offers, then the Tier-1 last, as the platform lists them.
        for i in 0..offers.len() {
            for j in i..offers.len() {
                let mut routes = vec![offers[i].clone()];
                if j != i {
                    routes.push(offers[j].clone());
                }
                routes.push(PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 20] });
                out.push(RankInputW { as_id, dest: 20, routes });
            }
        }
    }
    out
}

#[test]
fn empty_list_decides_every_grid_question_as_before() {
    let grid = announce_grid();
    assert!(grid.len() > 20_000, "{}", grid.len());
    let t = tables(EMPTY);
    for input in &grid {
        assert_eq!(policy::announce_with(input, &t), before::announce(input), "{input:?}");
    }
    let ranks = rank_grid();
    assert!(ranks.len() > 5_000, "{}", ranks.len());
    for input in &ranks {
        assert_eq!(policy::rank_with(input, &t), before::rank(input), "{input:?}");
    }
}

#[test]
fn shipped_tables_match_before_while_signed_txt_is_empty() {
    // The committed signed.txt is empty; once a person lists a file this
    // test stops checking anything (the grid test above still runs).
    if !SIGNED.is_empty() {
        return;
    }
    for input in &announce_grid() {
        assert_eq!(policy::announce(input), before::announce(input), "{input:?}");
    }
    for input in &rank_grid() {
        assert_eq!(policy::rank(input), before::rank(input), "{input:?}");
    }
}

// ---------------------------------------------------------------------------
// Buyer rules, with hand-made tables. W2: we are AS29; 19 = 123455 and
// 14 = RedBull are paid providers at $0.85; 28 (network) buys at $0.85;
// 25 (GPT 2) is an unsigned peer unless a test lists it.

const PRICE: u64 = 850_000;

fn ann(as_id: u32, dest: u32, neighbour: u32, rel: u8, path: &[u32], to: u32, to_rel: u8) -> AnnounceInputW {
    AnnounceInputW { as_id, dest, route: PolicyRouteW { neighbour, rel, as_path: path.to_vec() }, to, to_rel }
}

fn signed_with(buyers: &'static [Buyer]) -> &'static [Buyer] {
    buyers
}

const W2_NETWORK: &[Buyer] = &[Buyer { our_as: 29, their_as: 28, price_micros: PRICE }];

#[test]
fn a_buyer_gets_the_customer_export_set_whether_labelled_peer_or_customer() {
    let s = signed_with(W2_NETWORK);
    let t = tables(s);
    for label in [A4_PEER, A4_CUSTOMER] {
        // Our own blocks, a customer's, a peer's, a direct peer's, another
        // world's ordinary provider's (not local-only) on another seat.
        assert!(policy::announce_with(&ann(29, 29, 29, A4_OWN, &[], 28, label), &t));
        assert!(policy::announce_with(&ann(29, 30, 30, A4_CUSTOMER, &[30], 28, label), &t));
        assert!(policy::announce_with(&ann(29, 3, 3, A4_PEER, &[3], 28, label), &t));
        assert!(policy::announce_with(&ann(29, 12, 31, A4_PEER, &[31, 12], 28, label), &t));
        // 123455's routes at price == cost.
        assert!(policy::announce_with(&ann(29, 19, 19, A4_PROVIDER, &[19], 28, label), &t));
        assert!(policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 28, label), &t));
        // RedBull's: never.
        assert!(!policy::announce_with(&ann(29, 13, 14, A4_PROVIDER, &[14, 13], 28, label), &t));
    }
    // The control: unlisted, the peer label gets only the usual peer set.
    let e = tables(EMPTY);
    assert!(!policy::announce_with(&ann(29, 3, 3, A4_PEER, &[3], 28, A4_PEER), &e));
    assert!(!policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 28, A4_CUSTOMER), &e));
}

#[test]
fn a_buyers_routes_go_out_like_a_customers() {
    let s = signed_with(W2_NETWORK);
    let t = tables(s);
    for label in [A4_PEER, A4_CUSTOMER] {
        for path in [vec![28], vec![28, 27]] {
            let dest = *path.last().unwrap();
            for (to, to_rel) in [(3, A4_PEER), (31, A4_PEER), (30, A4_CUSTOMER)] {
                assert!(policy::announce_with(&ann(29, dest, 28, label, &path, to, to_rel), &t), "{path:?} to {to}");
            }
            // 123455 at equal price: yes; RedBull: no.
            assert!(policy::announce_with(&ann(29, dest, 28, label, &path, 19, A4_PROVIDER), &t));
            assert!(!policy::announce_with(&ann(29, dest, 28, label, &path, 14, A4_PROVIDER), &t));
            // A provider with no cost in the table: unknown, so withheld.
            assert!(!policy::announce_with(&ann(29, dest, 28, label, &path, 7, A4_PROVIDER), &t));
        }
    }
    // Never back to the buyer itself or into a path it is already on.
    assert!(!policy::announce_with(&ann(29, 27, 3, A4_PEER, &[3, 28, 27], 28, A4_PEER), &t));
}

#[test]
fn a_signed_buyer_ranks_as_a_customer() {
    let s = signed_with(W2_NETWORK);
    let t = tables(s);
    // Peer-labelled buyer's direct route vs a customer's two-hop route.
    let input = RankInputW {
        as_id: 29,
        dest: 28,
        routes: vec![
            PolicyRouteW { neighbour: 30, rel: A4_CUSTOMER, as_path: vec![30, 28] },
            PolicyRouteW { neighbour: 28, rel: A4_PEER, as_path: vec![28] },
            PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 28] },
        ],
    };
    assert_eq!(policy::rank_with(&input, &tables(EMPTY)), 0);
    assert_eq!(policy::rank_with(&input, &t), 1);
    // Its route to a far AS beats a peer's equally long one.
    let far = RankInputW {
        as_id: 29,
        dest: 27,
        routes: vec![
            PolicyRouteW { neighbour: 3, rel: A4_PEER, as_path: vec![3, 27] },
            PolicyRouteW { neighbour: 28, rel: A4_PEER, as_path: vec![28, 27] },
        ],
    };
    assert_eq!(policy::rank_with(&far, &t), 1);
}

#[test]
fn w2_redbull_ranks_after_every_other_provider() {
    // TODO.md: prefer GPT 1's transit (AS1) over RedBull's (AS14); 123455 (AS19) too.
    let prov = |n: u32, path: &[u32]| PolicyRouteW { neighbour: n, rel: A4_PROVIDER, as_path: path.to_vec() };
    let tier1 = PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 20] };
    let pick = |as_id: u32, routes: Vec<PolicyRouteW>| policy::rank(&RankInputW { as_id, dest: 20, routes });
    assert_eq!(pick(29, vec![prov(14, &[14, 20]), prov(1, &[1, 7, 9, 20]), tier1.clone()]), 1);
    assert_eq!(pick(29, vec![prov(14, &[14, 20]), prov(19, &[19, 7, 20]), tier1.clone()]), 1);
    // Still above the Tier-1, still below a peer.
    assert_eq!(pick(29, vec![prov(14, &[14, 20]), tier1.clone()]), 0);
    let peer = PolicyRouteW { neighbour: 3, rel: A4_PEER, as_path: vec![3, 7, 9, 20] };
    assert_eq!(pick(29, vec![prov(14, &[14, 20]), peer]), 1);
    // AS14 at our W3/W4 seat (AS13) is another team: shortest path as usual.
    assert_eq!(pick(13, vec![prov(14, &[14, 20]), prov(1, &[1, 7, 20]), tier1]), 0);
}

#[test]
fn redbull_is_never_exported_to_or_from_anyone_at_any_price() {
    const RICH: &[Buyer] = &[
        Buyer { our_as: 29, their_as: 28, price_micros: PRICE },
        Buyer { our_as: 29, their_as: 25, price_micros: 5_000_000 },
    ];
    let s = signed_with(RICH);
    for signed in [EMPTY, s] {
        let t = tables(signed);
        for to in [3, 19, 25, 28, 30, 31] {
            for to_rel in TO_RELS {
                for rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
                    for path in [vec![14], vec![14, 13]] {
                        let d = *path.last().unwrap();
                        assert!(!policy::announce_with(&ann(29, d, 14, rel, &path, to, to_rel), &t), "to {to}");
                    }
                }
            }
        }
        for n in [3, 19, 25, 28, 30] {
            for rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
                assert!(!policy::announce_with(&ann(29, n, n, rel, &[n], 14, A4_PROVIDER), &t), "{n}");
            }
        }
        assert!(policy::announce_with(&ann(29, 29, 29, A4_OWN, &[], 14, A4_PROVIDER), &t));
    }
}

#[test]
fn routes_of_123455_go_only_to_buyers_and_never_to_as25_unless_listed() {
    let s = signed_with(W2_NETWORK);
    let t = tables(s);
    for path in [vec![19], vec![19, 20]] {
        let d = *path.last().unwrap();
        for rel in [A4_PROVIDER, A4_PEER] {
            for (to, to_rel) in [(25, A4_CUSTOMER), (25, A4_PEER), (3, A4_PEER), (30, A4_CUSTOMER), (14, A4_PROVIDER)] {
                assert!(!policy::announce_with(&ann(29, d, 19, rel, &path, to, to_rel), &t), "to {to}");
            }
            assert!(policy::announce_with(&ann(29, d, 19, rel, &path, 28, A4_PEER), &t));
        }
    }
    // AS25 listed at $0.85 gets them; at its old $0.50 it does not.
    const GPT2_AT_COST: &[Buyer] = &[Buyer { our_as: 29, their_as: 25, price_micros: PRICE }];
    const GPT2_OLD: &[Buyer] = &[Buyer { our_as: 29, their_as: 25, price_micros: 500_000 }];
    let ok = signed_with(GPT2_AT_COST);
    let old = signed_with(GPT2_OLD);
    assert!(policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 25, A4_CUSTOMER), &tables(ok)));
    assert!(!policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 25, A4_CUSTOMER), &tables(old)));
    // Still a buyer for everything we carry for free.
    assert!(policy::announce_with(&ann(29, 3, 3, A4_PEER, &[3], 25, A4_PEER), &tables(old)));
}

#[test]
fn price_test_against_provider_cost_both_directions() {
    const BELOW: &[Buyer] = &[Buyer { our_as: 29, their_as: 28, price_micros: PRICE - 1 }];
    const EQUAL: &[Buyer] = &[Buyer { our_as: 29, their_as: 28, price_micros: PRICE }];
    const ABOVE: &[Buyer] = &[Buyer { our_as: 29, their_as: 28, price_micros: 1_000_000 }];
    let lifted: &[PaidProvider] = &[
        PaidProvider { our_as: 29, neighbour: 19, cost_micros: PRICE, local_only: true, never_resold: false },
        PaidProvider { our_as: 29, neighbour: 14, cost_micros: PRICE, local_only: true, never_resold: false },
    ];
    for (buyers, expect) in [(BELOW, false), (EQUAL, true), (ABOVE, true)] {
        let s = signed_with(buyers);
        for (providers, redbull_ok) in [(PAID_PROVIDERS, false), (lifted, true)] {
            let t = Tables { providers, swaps: PEER_SWAP_EXPORTS, signed: s, last_resort: LAST_RESORT_PROVIDERS };
            // Provider -> buyer.
            assert_eq!(policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 28, A4_PEER), &t), expect);
            // Buyer -> provider.
            assert_eq!(policy::announce_with(&ann(29, 28, 28, A4_PEER, &[28], 19, A4_PROVIDER), &t), expect);
            // RedBull: its flag blocks at every price; lifted, the price decides.
            assert_eq!(
                policy::announce_with(&ann(29, 13, 14, A4_PROVIDER, &[14, 13], 28, A4_PEER), &t),
                expect && redbull_ok
            );
            assert_eq!(
                policy::announce_with(&ann(29, 28, 28, A4_CUSTOMER, &[28], 14, A4_PROVIDER), &t),
                expect && redbull_ok
            );
            // Free routes go to the buyer whatever it pays.
            assert!(policy::announce_with(&ann(29, 3, 3, A4_PEER, &[3], 28, A4_PEER), &t));
        }
    }
}

#[test]
fn an_unsigned_peer_gets_nothing_new() {
    let s = signed_with(W2_NETWORK);
    let t = tables(s);
    let e = tables(EMPTY);
    // Everything except what involves the buyer (28) is decided as before.
    for input in announce_grid() {
        let involves_buyer = input.as_id == 29 && (input.to == 28 || input.route.neighbour == 28);
        if !involves_buyer {
            assert_eq!(policy::announce_with(&input, &t), policy::announce_with(&input, &e), "{input:?}");
        }
    }
    // A peer gets the buyer's routes (that is the point), but no more of
    // anything else: e.g. still no peer route, provider route or 123455 route.
    assert!(!policy::announce_with(&ann(29, 4, 4, A4_PEER, &[4], 3, A4_PEER), &t));
    assert!(!policy::announce_with(&ann(29, 20, 19, A4_PROVIDER, &[19, 20], 3, A4_PEER), &t));
    assert!(policy::announce_with(&ann(29, 28, 28, A4_PEER, &[28], 3, A4_PEER), &t));
}

#[test]
fn a_provider_without_a_known_cost_is_not_resold() {
    // W1-style: AS5 buys from AS9 (label provider), not in PAID_PROVIDERS.
    const W1: &[Buyer] = &[Buyer { our_as: 5, their_as: 11, price_micros: PRICE }];
    let s = signed_with(W1);
    let t = tables(s);
    assert!(!policy::announce_with(&ann(5, 13, 9, A4_PROVIDER, &[9, 13], 11, A4_PEER), &t));
    assert!(!policy::announce_with(&ann(5, 13, 9, A4_PROVIDER, &[9, 13], 11, A4_CUSTOMER), &t));
    // An ordinary customer of AS5 (not listed) still gets it as before.
    assert!(policy::announce_with(&ann(5, 13, 9, A4_PROVIDER, &[9, 13], 12, A4_CUSTOMER), &t));
}

#[test]
fn w3_and_w4_share_one_seat_so_a_buyer_fires_in_both() {
    // The policy cannot see the world: a (13, 18) row applies in W3 (Lucky
    // Comets) exactly as in W4 (Rapid Otters). The build-time guard below is
    // what keeps that from leaking.
    const W4_RO: &[Buyer] = &[Buyer { our_as: 13, their_as: 18, price_micros: PRICE }];
    let s = signed_with(W4_RO);
    let t = tables(s);
    let input = ann(13, 3, 3, A4_PEER, &[3], 18, A4_PEER); // AS3 is W3-only (123455)
    assert!(policy::announce_with(&input, &t));
    // Other worlds' seats are untouched.
    for as_id in [5, 29] {
        let input = ann(as_id, 3, 3, A4_PEER, &[3], 18, A4_PEER);
        assert_eq!(policy::announce_with(&input, &t), policy::announce_with(&input, &tables(EMPTY)));
    }
}

// ---------------------------------------------------------------------------
// signed.txt parsing against the real README and files.

fn repo() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn parse(list: &str) -> Result<Vec<signed_list::Entry>, String> {
    let readme = std::fs::read_to_string(repo().join("submission/sell/README.md")).unwrap();
    let exists = |w: u32, n: &str| repo().join(format!("submission/sell/w{w}/{n}.rs")).is_file();
    signed_list::parse(list, &readme, &exists)
}

/// A frozen copy of README rows (Round 4 names), so the parser tests below do
/// not break when `examples/agreements/sell/build.py` regenerates the real
/// README with other names (e.g. the near/full tiers).
const FIXTURE_README: &str = "\
| World | Team | AS | Where | File | Kind | Price | Cap | Flags |
|---|---|---|---|---|---|---|---|---|
| 1 | LAN Lords | 10 | adjacent | `w1/w1_lan_lords_transit.wasm` | transit | $0.85/Mb | $600 |  |
| 1 | Silent Falcons | 11 | adjacent | `w1/w1_silent_falcons_transit.wasm` | transit | $0.85/Mb | $600 |  |
| 2 | spatulameow | 3 | adjacent | `w2/w2_spatulameow_cache_access.wasm` | cache access | $0.75/Mb up to 120 Mb | $90 |  |
| 2 | GPT 2 | 25 | adjacent | `w2/w2_gpt_2_transit.wasm` | transit | $0.85/Mb | $600 |  |
| 2 | network | 28 | adjacent | `w2/w2_network_transit.wasm` | transit | $0.85/Mb | $600 |  |
| 2 | network | 28 | adjacent | `w2/w2_network_peer.wasm` | peer | free | $0 |  |
| 3 | Lucky Comets | 18 | adjacent | `w3/w3_lucky_comets_transit.wasm` | transit | $0.85/Mb | $600 |  |
| 4 | Rapid Otters | 18 | adjacent | `w4/w4_rapid_otters_transit.wasm` | transit | $0.85/Mb | $600 |  |
";

fn parse_fixture(list: &str) -> Result<Vec<signed_list::Entry>, String> {
    let exists = |w: u32, n: &str| FIXTURE_README.contains(&format!("`w{w}/{n}.wasm`"));
    signed_list::parse(list, FIXTURE_README, &exists)
}

#[test]
fn the_committed_list_parses() {
    let list = std::fs::read_to_string(repo().join("examples/a4_switch/signed.txt")).unwrap();
    let entries = parse(&list).unwrap();
    // W3 and W4 entries for one AS share a row.
    assert_eq!(signed_list::seats(&entries), SIGNED.len());
}

#[test]
fn names_resolve_to_seat_as_and_price() {
    let e = parse_fixture("w2_network_transit  # #1234\n\ntransit w2 AS25 $0.50/Mb # #894\n").unwrap();
    assert_eq!((e[0].world, e[0].our_as, e[0].their_as, e[0].price_micros), (2, 29, 28, 850_000));
    assert_eq!((e[1].world, e[1].our_as, e[1].their_as, e[1].price_micros), (2, 29, 25, 500_000));
    let w1 = parse_fixture("w1_silent_falcons_transit").unwrap();
    assert_eq!((w1[0].our_as, w1[0].their_as), (5, 11));
    let text = signed_list::render(&e);
    assert!(text.contains("Buyer { our_as: 29, their_as: 28, price_micros: 850000 }"), "{text}");
    assert!(text.contains("Buyer { our_as: 29, their_as: 25, price_micros: 500000 }"), "{text}");
    assert_eq!(signed_list::price_micros("$0.85/Mb"), Some(850_000));
    assert_eq!(signed_list::price_micros("$1/Mb"), Some(1_000_000));
    assert_eq!(signed_list::price_micros("$0.5/Mb"), Some(500_000));
    assert_eq!(signed_list::price_micros("free"), None);
}

#[test]
fn unknown_misspelled_or_wrong_kind_names_fail() {
    for bad in [
        "w2_netwrok_transit",
        "w2_network_transit.rs",
        "w2/w2_network_transit",
        "w2_network_peer",
        "w2_network_transit\nw2_network_transit",
        "w2_spatulameow_cache_access",
        "w2_gpt_2_transit\ntransit w2 AS25 $0.50/Mb",
        "w2_network_transit extra",
        "shared-seat-ok w2_network_transit\nw2_network_transit",
        "transit w2 AS19 $1.00/Mb", // 123455 is our provider there: no README row
        "transit w2 AS25 0.50",
        "transit w5 AS25 $0.50/Mb",
        "transit w2 AS29 $0.50/Mb",
    ] {
        assert!(parse_fixture(bad).is_err(), "{bad:?} must fail");
    }
}

#[test]
fn w3_w4_transit_needs_the_other_worlds_team_or_an_explicit_ok() {
    let err = parse_fixture("w4_rapid_otters_transit").unwrap_err();
    assert!(err.contains("World 3") && err.contains("Lucky Comets"), "{err}");
    let err = parse_fixture("w3_lucky_comets_transit").unwrap_err();
    assert!(err.contains("World 4") && err.contains("Rapid Otters"), "{err}");
    // Both listed at the same price: one shared row.
    let both = parse_fixture("w4_rapid_otters_transit\nw3_lucky_comets_transit").unwrap();
    assert!(signed_list::render(&both).matches("Buyer {").count() == 1);
    // Or an explicit acknowledgement.
    assert!(parse_fixture("w4_rapid_otters_transit\nshared-seat-ok w4_rapid_otters_transit").is_ok());
    // Explicit-price lines get the same guard.
    assert!(parse_fixture("transit w4 AS18 $0.85/Mb").is_err());
    assert!(parse_fixture("w4_rapid_otters_transit\ntransit w3 AS18 $0.70/Mb").is_err());
    assert!(parse_fixture("transit w4 AS18 $0.85/Mb\nshared-seat-ok w4:AS18").is_ok());
    assert!(parse_fixture("w4_rapid_otters_transit\ntransit w3 AS18 $0.85/Mb").is_ok());
    // W1 and W2 seats are unique.
    assert!(parse_fixture("w2_network_transit\nw1_lan_lords_transit").is_ok());
}

// ---------------------------------------------------------------------------
// Coordinator updates, 2026-11-20 02:28Z state.

#[test]
fn w1_network_champions_routes_go_to_buyers_paying_at_least_its_cost() {
    // NC is AS27 in W1, cost $0.80 (#1139, assumed signed [user, 21:44 CT]).
    const AT_85: &[Buyer] = &[Buyer { our_as: 5, their_as: 11, price_micros: 850_000 }];
    const AT_79: &[Buyer] = &[Buyer { our_as: 5, their_as: 11, price_micros: 790_000 }];
    for label in [A4_PEER, A4_CUSTOMER] {
        assert!(policy::announce_with(&ann(5, 27, 27, A4_PROVIDER, &[27], 11, label), &tables(AT_85)));
        assert!(policy::announce_with(&ann(5, 25, 27, A4_PROVIDER, &[27, 25], 11, label), &tables(AT_85)));
        // W1 Round 8: NC is told about no buyer (HIDE_BUYERS_FROM).
        assert!(!policy::announce_with(&ann(5, 11, 11, label, &[11], 27, A4_PROVIDER), &tables(AT_85)));
        assert!(!policy::announce_with(&ann(5, 25, 27, A4_PROVIDER, &[27, 25], 11, label), &tables(AT_79)));
        assert!(!policy::announce_with(&ann(5, 11, 11, label, &[11], 27, A4_PROVIDER), &tables(AT_79)));
    }
    // Not local-only: with no buyers, AS27 is handled by the usual rule.
    let usual = ann(5, 25, 27, A4_PROVIDER, &[27, 25], 12, A4_CUSTOMER);
    assert_eq!(policy::announce_with(&usual, &tables(EMPTY)), usual_announce(&usual));
}

#[test]
fn cross_ring_peers_are_free_routes_for_buyers() {
    // W3 123455 (AS3) is a peer: free, so a buyer
    // gets them and their customers' routes. Seat 13 serves both worlds.
    const W34: &[Buyer] = &[Buyer { our_as: 13, their_as: 10, price_micros: PRICE }];
    // W4 LAN Lords (AS30) became a paid provider (#1438, $0.80) for Round 5: see policy_rules.rs.
    for (n, far) in [(3u32, 2u32)] {
        assert!(policy::announce_with(&ann(13, n, n, A4_PEER, &[n], 10, A4_PEER), &tables(W34)));
        assert!(policy::announce_with(&ann(13, far, n, A4_PEER, &[n, far], 10, A4_PEER), &tables(W34)));
        // And the buyer's route goes to them.
        assert!(policy::announce_with(&ann(13, 10, 10, A4_PEER, &[10], n, A4_PEER), &tables(W34)));
        // An unlisted peer does not get them.
        assert!(!policy::announce_with(&ann(13, n, n, A4_PEER, &[n], 11, A4_PEER), &tables(W34)));
    }
}

#[test]
fn w2_gpt_1_is_never_resold_whatever_the_buyer_pays() {
    // TODO.md: GPT 1's transit (#1273) goes to no transit customer, and no
    // buyer's routes go to GPT 1.
    const BUYERS: &[Buyer] = &[
        Buyer { our_as: 29, their_as: 28, price_micros: 850_000 },
        Buyer { our_as: 29, their_as: 25, price_micros: 500_000 },
        Buyer { our_as: 30, their_as: 31, price_micros: 5_000_000 },
    ];
    let t = tables(BUYERS);
    for (buyer, rel) in [(28, A4_PEER), (25, A4_PEER), (25, A4_CUSTOMER)] {
        assert!(!policy::announce_with(&ann(29, 1, 1, A4_PROVIDER, &[1], buyer, rel), &t), "to AS{buyer}");
        assert!(!policy::announce_with(&ann(29, 7, 1, A4_PROVIDER, &[1, 7], buyer, rel), &t), "to AS{buyer}");
        assert!(!policy::announce_with(&ann(29, buyer, buyer, rel, &[buyer], 1, A4_PROVIDER), &t), "from AS{buyer}");
    }
}

/// Where a team in a transit file's list has no row in the sell README.
const EXTRA_AS: &[(u32, &str, u32)] = &[
    (1, "Network Champions", 27),
    (1, "network", 8),
    (1, "LAN Lords", 10),
    (1, "Silent Falcons", 11),
    (2, "123455", 19),
    (2, "GPT 1", 1),
    (2, "network", 28),
    (2, "Silent Falcons", 27),
    (3, "123455", 3),
    (3, "Net_doesnt_work", 14),
    (3, "Lucky Comets", 18),
    (4, "LAN Lords", 30),
    (4, "123455", 19),
];

/// The transit files give only the number of networks we hold agreements
/// with, not their names, so the check covers every neighbour this test can
/// name: each team with a row in the sell README for that world, plus
/// `EXTRA_AS`. RedBull has no row in either and is never resold.
fn neighbours(readme: &str, world: u32) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = readme
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.trim().trim_matches('|').split('|').map(str::trim).collect();
            (c.len() >= 9 && c[0] == world.to_string()).then(|| Some((c[1].to_string(), c[2].parse::<u32>().ok()?)))?
        })
        .chain(EXTRA_AS.iter().filter(|e| e.0 == world).map(|e| (e.1.to_string(), e.2)))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn a_buyer_gets_every_network_its_transit_file_names() {
    let readme = std::fs::read_to_string(repo().join("submission/sell/README.md")).unwrap();
    let mut checked = 0;
    for world in 1..=4u32 {
        let our = signed_list::OUR_AS[world as usize - 1].1;
        let dir = repo().join(format!("submission/sell/w{world}"));
        for f in std::fs::read_dir(&dir).unwrap() {
            let path = f.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            // The built .wasm sits beside the .rs in a full checkout (it is gitignored).
            if !name.ends_with("_transit") || path.extension().is_none_or(|x| x != "rs") {
                continue;
            }
            let entries = parse(&name).or_else(|_| parse(&format!("{name}\nshared-seat-ok {name}"))).unwrap();
            let buyer = &entries[0];
            // A team we buy transit from is never sold transit (W4 LAN Lords, #1438): skip its sell file.
            if PAID_PROVIDERS.iter().any(|p| p.our_as == our && p.neighbour == buyer.their_as) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(!text.contains("RedBull"), "{name} names RedBull");
            let buyers = [Buyer { our_as: our, their_as: buyer.their_as, price_micros: buyer.price_micros }];
            let t = tables(&buyers);
            // Round 5 wording: "... holds agreements in this world with N other networks and announces their routes to <buyer>".
            assert!(text.contains("and announces their routes to"), "{name}");
            for (team, as_id) in neighbours(&readme, world) {
                // Never-resold providers (RedBull, GPT 1 per TODO.md) are withheld.
                let never_resold = PAID_PROVIDERS.iter().any(|p| p.our_as == our && p.neighbour == as_id && p.never_resold);
                // A provider that costs us more than the buyer pays is withheld: the near tier ($0.50) does not get
                // the routes we buy across the ring ($0.80-0.85); the full tier ($0.90) does. The file says so.
                let above_price = PAID_PROVIDERS
                    .iter()
                    .any(|p| p.our_as == our && p.neighbour == as_id && p.cost_micros > buyer.price_micros);
                if above_price {
                    // W4 files built before #1438 say we buy nothing across the ring there; near buyers never get it either way.
                    assert!(name.ends_with("_near_transit") && (text.contains("Near tier: not the routes") || text.contains("buys no routes across the ring in this world")), "{name}: withholds AS{as_id} without saying so");
                }
                if as_id == buyer.their_as || never_resold || above_price {
                    continue;
                }
                // Its label to us: provider if we pay it, else peer (or
                // customer: a buyer is told both alike).
                let rel = if PAID_PROVIDERS.iter().any(|p| p.our_as == our && p.neighbour == as_id) {
                    A4_PROVIDER
                } else {
                    A4_PEER
                };
                let input = ann(our, as_id, as_id, rel, &[as_id], buyer.their_as, A4_PEER);
                assert!(policy::announce_with(&input, &t), "{name}: buyer would not get {team} (AS{as_id})");
                checked += 1;
            }
        }
    }
    assert!(checked > 100, "{checked}");
}

#[test]
fn near_and_full_tier_names_resolve_at_their_readme_price() {
    // The README the sell generator writes from Round 5 on: two transit tiers,
    // a peer file, a cache-access file (tools/sync_sales.py lists tier files).
    let readme = "\
| World | Team | AS | Where | File | Kind | Price | Cap | Flags |
|---|---|---|---|---|---|---|---|---|
| 3 | Lucky Comets | 18 | adjacent | `w3/w3_lucky_comets_near_transit.wasm` | transit | $0.50/Mb | $100 |  |
| 3 | Lucky Comets | 18 | adjacent | `w3/w3_lucky_comets_full_transit.wasm` | transit | $0.90/Mb | $300 |  |
| 3 | Lucky Comets | 18 | adjacent | `w3/w3_lucky_comets_peer.wasm` | peer | free | $0 |  |
| 3 | spatulameow | 19 | adjacent | `w3/w3_spatulameow_cache_access.wasm` | cache access | $0.75/Mb up to 120 Mb | $90 |  |
";
    let exists = |_: u32, _: &str| true;
    let near = signed_list::parse("w3_lucky_comets_near_transit\nshared-seat-ok w3_lucky_comets_near_transit", readme, &exists).unwrap();
    assert_eq!((near[0].our_as, near[0].their_as, near[0].price_micros), (13, 18, 500_000));
    let full = signed_list::parse("w3_lucky_comets_full_transit # #1500\nshared-seat-ok w3_lucky_comets_full_transit", readme, &exists).unwrap();
    assert_eq!(full[0].price_micros, 900_000);
    let both = "w3_lucky_comets_near_transit\nw3_lucky_comets_full_transit";
    assert!(signed_list::parse(both, readme, &exists).unwrap_err().contains("same buyer"));
    for not_transit in ["w3_lucky_comets_peer", "w3_spatulameow_cache_access"] {
        assert!(signed_list::parse(not_transit, readme, &exists).is_err(), "{not_transit}");
    }
}
