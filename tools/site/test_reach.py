"""Route map: route collapse, backup-to-self, Tier-1 default, alias join, next-round coverage, buy/sell."""
import unittest

from tools.site.reach import (assign_hues, classify, collapse, cross_ring_links, edge, fmt_term, graph, guess_edges,
                              hop_reach, offered, path_edges, segment_via, world_report)

US = "Us"


def row(path, rel, prefix="10.0.0.0/17"):
    return {"t_ms": "0", "switch": "51", "prefix": prefix, "border_switch": "1", "port": "1",
            "rel": rel, "med": "0", "as_path": path}


def signed(id_, links, in_force, terms=(), written=None, parties=("Us", "Carrier"), declined=None, status="signed", cap=100):
    return {"id": id_, "world": 1, "status": status, "file": f"f{id_}", "links": [list(l) for l in links],
            "parties": [{"team": p, "signed": True} for p in parties],
            "parties_as_written": list(written or parties), "in_force": in_force,
            "renewal_declined_by": declined, "terms": [list(t) for t in terms], "cap": cap, "rounds": 1,
            "reads": ["text"], "proposer": parties[0]}


def state(files, old=()):
    teams = {1: "Us", 2: "Carrier", 3: "Far", 4: "Customer", 5: "Peerpay", 6: "Lonely"}
    return {"team": US, "next_round": {"n": 9}, "agreement_files": list(files), "agreements": list(old),
            "worlds": {"1": {"seat": {"as_id": 1, "sector": 0, "slot": 0},
                             "map": [{"as_id": a, "sector": 0, "slot": a % 4, "team": t, "ai": False} for a, t in teams.items()],
                             "neighbours": [{"as_id": a} for a in (2, 4, 5)]}}}


ROWS = [row("2", "provider", "10.2.0.0/17"), row("2", "provider", "10.2.128.0/17"),
        row("2 3", "provider", "10.3.0.0/17"), row("2 3", "provider", "10.3.128.0/17"),
        row("4", "customer"), row("5", "peer"), row("5 1", "backup"), row("100", "tier1", "0.0.0.0/0")]
PRICE = ("price", "$/Mb", "0.80", 800000)


def report(files, old=(), rows=ROWS, statement=None):
    return world_report(state(files, old), "1", 8, rows, statement or {"paid_by": {"5": 12.5}, "paid_to": {"2": 40.0}, "tier1_fee": 9.0, "tier1_mb": 6.0},
                        {"tier1_fee_per_mb": 1.5})


def hop(rep, as_id):
    return next(h for h in rep["first_hops"] if h["as_id"] == as_id)


class CollapseTest(unittest.TestCase):
    def test_prefix_halves_collapse_to_one_route_per_destination(self):
        routes, _, tier1 = collapse(ROWS, our_as=1)
        by_dest = {r["dest"]: r for r in routes}
        self.assertEqual(sorted(by_dest), [2, 3, 4, 5])
        self.assertEqual(by_dest[3]["first_hop"], 2)
        self.assertEqual(by_dest[3]["as_path"], [2, 3])
        self.assertEqual(len(by_dest[2]["prefixes"]), 2)
        self.assertFalse(any(r["conflicting"] for r in routes))
        self.assertEqual(tier1, ["0.0.0.0/0"])

    def test_conflicting_selections_are_both_kept(self):
        routes, _, _ = collapse([row("2 3", "provider"), row("4 3", "customer", "10.3.128.0/17")], our_as=1)
        self.assertEqual(len(routes), 2)
        self.assertTrue(all(r["conflicting"] for r in routes))

    def test_backup_ending_at_our_as_is_not_a_route(self):
        routes, backup, _ = collapse(ROWS + [row("6 1", "backup")], our_as=1)
        self.assertNotIn(1, {r["dest"] for r in routes})
        self.assertEqual([b["as_path"] for b in backup], [[5, 1], [6, 1]])


class ReportTest(unittest.TestCase):
    def test_unlogged_map_ases_use_the_tier1_default(self):
        rep = report([])
        self.assertEqual(rep["tier1_default"], [6])
        dest = next(d for d in rep["destinations"] if d["as_id"] == 6)
        self.assertEqual(dest["routes"][0]["first_hop"], 100)
        t1 = hop(rep, 100)
        self.assertEqual(t1["dests"], [6])
        self.assertIn("$1.50/Mb", t1["terms"][0])
        self.assertEqual(t1["bill"]["tier1_fee"], 9.0)
        self.assertEqual(next(d for d in rep["destinations"] if d["as_id"] == 1)["routes"], [])

    def test_alias_resolution_gives_payment_direction_and_route_match(self):
        f = signed(10, [("JAL", "Carr", "transit")], [6, 8], [PRICE], written=("JAL", "Carr"))
        h = hop(report([f]), 2)
        [a] = h["agreements_logged"]
        self.assertEqual(a["legs"][0]["flow"], "we pay")
        self.assertTrue(a["matches_route"])
        self.assertEqual(a["terms"], ["$0.80/Mb"])
        self.assertEqual(h["bill"]["we_paid_them"], 40.0)
        self.assertEqual(h["carries"], [3])

    def test_next_round_coverage_and_change_flags(self):
        old = signed(10, [("Us", "Carrier", "transit")], [6, 8], [PRICE], declined="Us")
        new = signed(11, [("Us", "Carrier", "transit")], [9, 9], [("price", "$/Mb on time", "0.5", 500000)], cap=200)
        h = hop(report([old, new]), 2)
        self.assertEqual([a["id"] for a in h["agreements_logged"]], [10])
        self.assertEqual([a["id"] for a in h["agreements_next"]], [11])
        self.assertEqual(h["changes_next"], {"ends": [10], "starts": [11]})
        self.assertTrue(any("changes in Round 9" in f and "$0.50/Mb on time" in f for f in h["flags"]))

    def test_renewal_counts_as_next_round_and_missing_file_is_flagged(self):
        renewing = signed(12, [("Customer", "Us", "transit")], [7, 8], [PRICE], parties=("Customer", "Us"))
        rep = report([renewing])
        self.assertEqual([a["id"] for a in hop(rep, 4)["agreements_next"]], [12])
        self.assertFalse(hop(rep, 4)["flags"])
        self.assertTrue(any("no signed peer/transit agreement covers Round 9" in f for f in hop(rep, 5)["flags"]))

    def test_joint_bid_without_a_leg_does_not_count_as_coverage(self):
        cache = signed(13, [], [4, 9], [("bid", "shared_cache", "75", 1)], parties=("Us", "Peerpay", "Other"))
        h = hop(report([cache]), 5)
        self.assertEqual(h["agreements_next"][0]["kind"], "shared_cache")
        self.assertTrue(any("no signed peer/transit" in f for f in h["flags"]))

    def test_old_form_agreements_join(self):
        old = {"id": 7, "world": 1, "kind": "transit", "a": "Customer", "b": "Us", "rounds": [7, 8],
               "declined": False, "ends_before": None, "terms": {"price": 0.5}, "max": 300.0}
        [a] = hop(report([], [old]), 4)["agreements_logged"]
        self.assertEqual(a["legs"][0]["flow"], "they pay")
        self.assertTrue(a["matches_route"] and a["covers_next"])
        self.assertEqual(a["terms"], ["price $0.50/Mb"])


class ClassifyTest(unittest.TestCase):
    def test_route_labels(self):
        self.assertEqual(classify({"provider"}, []), (["buy"], []))
        self.assertEqual(classify({"customer"}, []), (["sell"], []))
        self.assertEqual(classify({"peer"}, []), (["peer"], []))

    def test_peer_labelled_hop_that_pays_us_is_a_sell(self):
        peer = signed(20, [("Us", "Peerpay", "peer")], [3, 8], parties=("Us", "Peerpay"))
        transit = signed(21, [("Peerpay", "Us", "transit")], [3, 8], [PRICE], parties=("Peerpay", "Us"))
        h = hop(report([peer, transit]), 5)
        self.assertEqual(h["categories"], ["peer", "sell"])
        self.assertIn("#21", h["tags"][0])
        self.assertEqual(h["bill"]["they_paid_us"], 12.5)

    def test_backup_payments_do_not_make_a_route_a_sell(self):
        backup = signed(22, [("Peerpay", "Us", "backup")], [3, 8], [PRICE], parties=("Peerpay", "Us"))
        self.assertEqual(hop(report([backup]), 5)["categories"], ["peer"])


class HueTest(unittest.TestCase):
    def test_three_hue_slots_by_carried_count_then_other(self):
        hops = [{"as_id": a, "carries": list(range(n))} for a, n in [(9, 1), (17, 9), (30, 8), (19, 5), (4, 0), (100, 2)]]
        assign_hues(hops)
        self.assertEqual({h["as_id"]: h["hue"] for h in hops}, {17: 1, 30: 2, 19: 3, 9: "other", 4: None, 100: "tier1"})


class FormatTest(unittest.TestCase):
    def test_terms(self):
        self.assertEqual(fmt_term("price", "$/Mb on time", "0.5"), "$0.50/Mb on time")
        self.assertEqual(fmt_term("price_web", "$/Mb", "0.80"), "web $0.80/Mb")
        self.assertEqual(fmt_term("min_on_time", "fraction", "0.90"), "min on time 90%")
        self.assertEqual(fmt_term("refund", "$", "50.00"), "refund $50.00")


class ReachTest(unittest.TestCase):
    """Small world: us = 1. 2 is our provider; 2 peers 7, 7 sells transit to 8; 2 buys transit from 9.
    3 is our peer with customer 4 (and 4 has customer 5); 3 also buys transit from 6 (a provider of 3)."""
    EDGES = [edge(7, 2, "peer", "", "t"), edge(8, 7, "transit", "", "t"), edge(2, 9, "transit", "", "t"),
             edge(4, 3, "transit", "", "t"), edge(5, 4, "transit", "", "t"), edge(3, 6, "transit", "", "t"),
             edge(10, 1, "transit", "", "t")]  # 10 is our customer: we are removed, so nobody reaches 10 through us

    def g(self):
        return graph(self.EDGES, exclude={1})

    def test_provider_offers_its_whole_table(self):
        self.assertEqual(sorted(offered(self.g(), 2, {"provider"})), [2, 7, 8, 9])
        self.assertEqual(offered(self.g(), 2, {"provider"})[8], [2, 7, 8])

    def test_peer_or_customer_offers_only_its_cone(self):
        self.assertEqual(sorted(offered(self.g(), 3, {"peer"})), [3, 4, 5])  # not its provider 6
        self.assertEqual(sorted(offered(self.g(), 3, {"customer"})), [3, 4, 5])
        self.assertEqual(offered(self.g(), 3, set()), {})

    def test_no_valley_through_a_peer_of_a_peer(self):
        # 7 is 2's peer; 7's own provider (none) and 2's provider 9 do not leak back down through 7.
        g = graph(self.EDGES + [edge(7, 11, "transit", "", "t")], exclude={1})
        self.assertNotIn(11, offered(g, 2, {"provider"}))  # 11 is 7's provider: peer routes go only to customers

    def test_we_and_tier1_are_never_reached(self):
        g = graph(self.EDGES + [edge(2, 100, "transit", "", "t"), edge(1, 2, "transit", "", "t")], exclude={1})
        reach = offered(g, 2, {"provider"})
        self.assertNotIn(100, reach)
        self.assertNotIn(1, reach)
        self.assertNotIn(10, reach)

    def test_seen_inferred_and_earlier_rounds(self):
        history = {6: [row("2 12", "provider")], 8: [row("2 7", "provider"), row("3 4", "peer"), row("100", "tier1", "0.0.0.0/0")]}
        selected = {7: [{"first_hop": 2, "rel": "provider"}], 4: [{"first_hop": 3, "rel": "peer"}],
                    8: [{"first_hop": 13, "rel": "peer"}]}
        r = hop_reach(2, {"provider"}, {"provider"}, history, 1, self.g(), self.g(), selected)
        self.assertEqual(sorted(r["seen"]), ["12", "2", "7"])
        self.assertEqual(r["seen"]["12"]["round"], 6)  # only seen in an earlier round, labelled so
        self.assertEqual(sorted(r["inferred"]), ["8", "9"])  # not double-counted with seen
        self.assertNotIn("100", r["seen"])
        alts = {a["dest"]: a for a in r["alternatives"]}
        self.assertEqual(alts[8]["now"], [{"first_hop": 13, "rel": "peer"}])
        self.assertEqual(alts[9]["now"], [{"first_hop": 100, "rel": "tier1"}])
        self.assertNotIn(7, alts)  # we already use 2 for 7

    def test_segment_after_a_downstream_hop_is_seen(self):
        r = hop_reach(13, {"peer"}, {"peer"}, {8: [row("3 13 11", "peer")]}, 1, self.g(), self.g(), {})
        self.assertEqual(sorted(r["seen"]), ["11"])
        self.assertFalse(r["seen"]["11"]["first_hop"])

    def test_next_round_relationship_change(self):
        r = hop_reach(3, {"peer"}, set(), {}, 1, self.g(), self.g(), {})
        self.assertEqual(r["next"]["removed"], [3, 4, 5])
        self.assertIn("offers us nothing", r["next"]["basis"])

    def test_guess_tier_is_separate_and_off_unless_asked(self):
        known = [edge(4, 3, "transit", "", "t")]
        guesses = guess_edges([1, 2, 3, 4, 5], 1, [], known)
        self.assertTrue(all(e["tier"] == "guess" and e["kind"] == "peer" for e in guesses))
        self.assertFalse(any(1 in (e["buyer"], e["seller"]) for e in guesses))
        r = hop_reach(3, {"provider"}, {"provider"}, {}, 1, graph(known, {1}), graph(known + guesses, {1}), {})
        self.assertEqual(sorted(r["inferred"]), ["3", "4"])
        self.assertIn("2", r["guess"])  # 2 and 3 share IXP 0: only in the guess tier
        self.assertNotIn("2", r["inferred"])

    def test_path_edges_follow_cfsims_rule(self):
        es = path_edges([row("17 6 5", "provider"), row("19 3", "customer")], 13, "R8")
        kinds = {(e["buyer"], e["seller"], e["kind"]) for e in es}
        self.assertEqual(kinds, {(17, 6, "peer"), (5, 6, "transit"), (3, 19, "transit")})
        self.assertIn("3 buys transit from 19", next(e["why"] for e in es if e["buyer"] == 3))

    def test_report_attaches_reach_only_to_real_hops(self):
        rep = report([])
        self.assertIn("reach", hop(rep, 2))
        self.assertNotIn("reach", hop(rep, 100))
        self.assertEqual(sorted(hop(rep, 2)["reach"]["seen"]), ["2", "3"])


class CrossRingTest(unittest.TestCase):
    LINKS = [{"as": 19, "key": "cross_ring.ordinary", "ixp": 4, "far": 0}]

    def test_shared_ixp_needs_no_chord(self):
        self.assertEqual(segment_via(13, 19, self.LINKS)["shared_ixps"], [4])  # 13 at IXPs 3,4; 19 at 4,5

    def test_cross_ring_segment_uses_the_owners_link(self):
        s = segment_via(19, 3, self.LINKS)  # 3 sits at IXPs 0,1: only AS19's chord 4->0 joins them
        self.assertEqual(s["via"]["as"], 19)
        self.assertEqual(segment_via(3, 19, self.LINKS)["via"]["as"], 19)  # either direction

    def test_every_link_that_fits_is_listed(self):
        links = [{"as": 27, "key": "cross_ring.ordinary", "ixp": 6, "far": 2}, {"as": 5, "key": "cross_ring.microwave", "ixp": 2, "far": 6}]
        s = segment_via(5, 27, links)  # 5 at IXPs 1,2; 27 at 6,7: either link joins them
        self.assertEqual(sorted([s["via"]["as"]] + [l["as"] for l in s["also"]]), [5, 27])

    def test_unexplained_segment_is_unknown(self):
        self.assertTrue(segment_via(19, 11, self.LINKS)["unknown"])  # 11 at IXPs 2,3
        self.assertTrue(segment_via(13, 100, self.LINKS)["tier1"])

    def test_links_from_assumptions_and_our_state(self):
        assumptions = {"hardware": [{"as": 19, "key": "cross_ring.ordinary", "ixp": 4, "far": 0, "source": "x"},
                                    {"as": 2, "key": "repair_crew", "source": "x"}]}
        world = {"hardware": [{"id": 203, "key": "cross_ring.microwave", "state": "installed: Hub 52 · IXP 2 · across to IXP 6 · 7 teams"},
                              {"id": 9, "key": "cross_ring.ordinary", "state": "in inventory, not installed"}]}
        links = cross_ring_links(assumptions, world, 5)
        self.assertEqual(sorted((l["as"], l["ixp"], l["far"]) for l in links), [(5, 2, 6), (19, 4, 0)])


if __name__ == "__main__":
    unittest.main()
