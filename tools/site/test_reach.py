"""Route map: route collapse, backup-to-self, Tier-1 default, alias join, next-round coverage, buy/sell, ledger."""
import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from unittest import mock

from tools.site.reach import (assign_hues, buy_options, classify, collapse, cross_ring_links, edge, fmt_term, graph, guess_edges,
                              hop_reach, ledger_world, load_ledger, offered, parse_ledger_line, path_edges, segment_via,
                              world_report)

PAGE = Path(__file__).with_name("reach.html")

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


OLD_PAGE = """# Ledger page, saved 2026-12-07 ~15:10 CT.
# Older entries were not saved.
When\tWorld\tKind\tWhat
Mon Dec 7 12:01\tW1\tagreement signed\tFar ↔ Carrier · agreement No. 30 · Rounds 8–10
Fri Dec 4 22:07\tW1\tpayment\tCustomer → Us · $1,212.60 · Round 7
Fri Dec 4 22:00\tW1\tagreement renewed\tUs ↔ Carrier · agreement No. 10 · Rounds 7–7
Fri Dec 4 22:00\tW1\tagreement renewed\tCarrier ↔ Net_doesn't work · agreement No. 31 · Rounds 7–7
Fri Dec 4 22:00\t—\tcutoff\tRound 7 snapshot · sha256 9fa2
Fri Dec 4 21:00\tW1\tagreement signed\tsomething we do not know
"""
NEW_PAGE = """# Ledger page, saved 2026-12-09.
When\tWorld\tKind\tWhat
Wed Dec 9 12:01\tW2\tagreement signed\tFar ↔ Carrier · agreement No. 30 · Rounds 9–9
Mon Dec 7 22:07\tW1\tpayment\tUs → Carrier · $186.44 · Round 8
Mon Dec 7 22:00\tW1\tagreement renewed\tUs ↔ Carrier · agreement No. 10 · Rounds 8–8
Mon Dec 7 22:00\tW1\tagreement renewed\tFar ↔ Carrier · agreement No. 30 · Rounds 8–10
"""


class LedgerTest(unittest.TestCase):
    def ledger(self):
        d = Path(tempfile.mkdtemp())
        (d / "ledger-2026-12-07.tsv").write_text(OLD_PAGE, encoding="utf-8")
        (d / "ledger-2026-12-09.tsv").write_text(NEW_PAGE, encoding="utf-8")
        return load_ledger(sorted(d.glob("ledger-*.tsv")))

    def test_line_formats(self):
        a = parse_ledger_line("Wed Dec 9 12:01\tW4\tagreement signed\tLucky Comets ↔ GPT 2 · agreement No. 2151 · Rounds 9–9", 2026)
        self.assertEqual((a["kind"], a["event"], a["world"], a["a"], a["b"], a["no"], a["rounds"], a["when"]),
                         ("agreement", "signed", 4, "Lucky Comets", "GPT 2", 2151, [9, 9], "2026-12-09T12:01"))
        r = parse_ledger_line("Fri Dec 4 22:00\tW1\tagreement renewed\tRapid Otters ↔ 123455 · agreement No. 1650 · Rounds 7–7", 2026)
        self.assertEqual((r["event"], r["b"], r["rounds"]), ("renewed", "123455", [7, 7]))
        p = parse_ledger_line("Mon Dec 7 22:07\tW4\tpayment\tJalebiStreet → GPT 1 · $186.44 · Round 8", 2026)
        self.assertEqual((p["from"], p["to"], p["amount"], p["round"]), ("JalebiStreet", "GPT 1", 186.44, 8))
        self.assertEqual(parse_ledger_line("# saved", 2026), "comment")
        self.assertEqual(parse_ledger_line("When\tWorld\tKind\tWhat", 2026), "header")
        self.assertIsNone(parse_ledger_line("Mon Dec 7 22:07\tW4\tpayment\tnonsense", 2026))

    def test_dedupe_across_files(self):
        L = self.ledger()
        self.assertEqual(len(L["unparsed"]), 1)
        self.assertEqual([f["saved"] for f in L["files"]], ["Ledger page, saved 2026-12-07 ~15:10 CT.", "Ledger page, saved 2026-12-09."])
        by = {(a["world"], a["no"]): a for a in L["agreements"]}
        self.assertEqual(sorted(by), [(1, 10), (1, 30), (1, 31), (2, 30)])  # same No. in another world is another agreement
        self.assertEqual(by[(1, 10)]["rounds"], [8, 8])  # latest entry's range
        self.assertEqual((by[(1, 10)]["signed"], by[(1, 10)]["renewed"]), (None, "2026-12-07T22:00"))
        self.assertEqual((by[(1, 30)]["signed"], by[(1, 30)]["renewed"], by[(1, 30)]["rounds"]),
                         ("2026-12-07T12:01", "2026-12-07T22:00", [8, 10]))
        self.assertEqual(by[(1, 31)]["b"], "Net_doesn't work")
        self.assertEqual([(p["from"], p["amount"]) for p in L["payments"]], [("Customer", 1212.6), ("Us", 186.44)])
        self.assertEqual([c["round"] for c in L["cutoffs"]], [7])

    def test_world_mapping_flags_and_gaps(self):
        st = state([signed(10, [("Us", "Carrier", "transit")], [6, 8], [PRICE])])
        known = [edge(3, 2, "transit", "3 buys transit from 2", "t"), edge(4, 5, "peer", "4–5 peer", "t")]
        L = ledger_world(self.ledger(), "1", st["worlds"]["1"]["map"], 1, 8, 9, st, known, [2, 4, 100])
        rows = {a["no"]: a for a in L["agreements"]}
        self.assertEqual((rows[10]["a_as"], rows[10]["b_as"]), (1, 2))
        self.assertTrue(rows[10]["active_logged"])
        self.assertFalse(rows[10]["active_next"])
        self.assertEqual(rows[10]["renews_next"], "yes")  # ours: state.json says nobody declined
        self.assertEqual(rows[10]["state"]["id"], 10)
        self.assertTrue(rows[30]["active_logged"] and rows[30]["active_next"])
        self.assertIsNone(rows[31]["b_as"])
        self.assertEqual(L["unknown_teams"], ["Net_doesn't work"])
        self.assertEqual([(p["from_as"], p["to_as"]) for p in L["payments"]], [(4, 1), (1, 2)])
        gaps = {(g["a"], g["b"]): g for g in L["gaps"]}
        self.assertNotIn((3, 2), gaps)  # Far ↔ Carrier is on the ledger
        self.assertEqual(gaps[(4, 5)]["issue"], "none")
        self.assertIn((1, 4), gaps)  # we route via 4 with no signed file and no ledger entry
        self.assertNotIn((1, 2), gaps)  # our file #10 covers Round 8

    def test_renewal_unknown_for_other_teams(self):
        L = self.ledger()
        L["agreements"].append({"world": 1, "no": 40, "a": "Far", "b": "Customer", "rounds": [8, 8],
                                "signed": None, "renewed": "x", "latest": "x", "entries": 1})
        st = state([])
        rows = {a["no"]: a for a in ledger_world(L, "1", st["worlds"]["1"]["map"], 1, 8, 9, st)["agreements"]}
        self.assertEqual(rows[40]["renews_next"], "unknown")
        self.assertIsNone(rows[30]["renews_next"])

    def test_report_carries_ledger(self):
        rep = world_report(state([]), "1", 8, ROWS, {}, {}, ledger=self.ledger())
        self.assertEqual(rep["ledger"]["counts"], {"agreements": 3, "payments": 2})
        self.assertIsNone(world_report(state([]), "1", 8, ROWS, {}, {})["ledger"])

    @unittest.skipUnless(shutil.which("node"), "Node needed for page tests")
    def test_page_draws_ledger_lines_only_when_ticked(self):
        script = re.search(r"<script>(.*)</script>", PAGE.read_text(), re.S)[1].rsplit("load();", 1)[0]
        checks = r"""
const assert = require('node:assert/strict');
class Node { constructor(tag) { this.tag = tag; this.children = []; this.attrs = {}; this.style = {}; this.classList = { toggle() {}, add() {}, remove() {} }; }
  append(...c) { this.children.push(...c); } prepend(...c) { this.children.unshift(...c); } replaceChildren(...c) { this.children = c; }
  setAttribute(k, v) { this.attrs[k] = v; } addEventListener() {} }
global.document = { createElement: t => new Node(t), createElementNS: (ns, t) => new Node(t), querySelectorAll: () => [] };
const ag = (no, a_as, b_as, a, b, on) => ({ no, a_as, b_as, a, b, rounds: [8, 8], active_logged: on, active_next: false, renews_next: 'unknown', signed: null, renewed: '2026-12-07T22:00' });
const w = { our_as: 13, round: 8, next_round: 9, destinations: [{ as_id: 13, sector: 3, slot: 1, team: 'Us' }, { as_id: 19, sector: 4, slot: 3, team: 'X' }, { as_id: 17, sector: 4, slot: 1, team: 'G' }],
  ledger: { agreements: [ag(509, 19, 13, 'X', 'Us', true), ag(879, 19, 17, 'X', 'G', false), ag(5, 2, 3, 'A', 'B', true)], payments: [], gaps: [], missing_ours: [], unknown_teams: [] } };
data = { ledger: { oldest: '2026-12-04T22:00', newest: '2026-12-09T12:01', files: [], unparsed: 0, note: '' } };
const v = { w, hops: new Map(), nodes: new Map(), ledgerG: new Node('g'), side: new Node('div') };
showLedger = false;
drawLedger(v, { type: 'dest', id: 19 });
assert.equal(v.ledgerG.children.length, 0);
showLedger = true;
drawLedger(v, { type: 'dest', id: 19 });
const lines = v.ledgerG.children.filter(c => c.tag === 'line');
assert.equal(lines.length, 2);
assert.ok(lines.some(l => l.attrs.class === 'ledger off'));
const labels = v.ledgerG.children.filter(c => c.tag === 'text').map(c => c.children.join(''));
assert.deepEqual(labels.sort(), ['No. 509', 'No. 879']);
drawLedger(v, { type: 'hop', id: 100 });
assert.equal(v.ledgerG.children.length, 0);
const text = n => typeof n === 'string' ? n : [n.textContent || '', ...(n.children || []).map(text)].join(' ');
const panel = text({ children: ledgerDetail(v, 19) });
for (const s of ['Ledger agreements of AS 19 X · 2', 'AS 13 Us', 'AS 17 G', '509', '879', 'only for our own pairs']) assert.ok(panel.includes(s), s);
"""
        subprocess.run(["node", "-e", script + "\n" + checks], check=True, capture_output=True, text=True)


class BuyOptionsTest(unittest.TestCase):
    """What each on-time buy would add: buy_reach's graph patched to a small world.
    Us=1 peers with 2 (#10, label trap), sells to 4 (#11), buys plain $/Mb from 5 (#12, not on time).
    3 buys from 2; 6 buys from 5; 5 peers with 3; 2 peers with 6; guess: 5 peers with 8; ledger 5-7 (and 5-6, 5-8 off)."""

    def setUp(self):
        st = state([signed(10, [("Us", "Carrier", "peer")], [8, 9]),
                    signed(11, [("Customer", "Us", "transit")], [8, 9], terms=[PRICE], parties=("Us", "Customer")),
                    signed(12, [("Us", "Peerpay", "transit")], [8, 9], terms=[PRICE], parties=("Us", "Peerpay"))])
        st["worlds"]["1"]["map"] += [{"as_id": a, "sector": 1, "slot": a % 4, "team": t, "ai": False} for a, t in ((7, "Seven"), (8, "Eight"))]
        self.state = st
        known = [edge(3, 2, "transit", "", "R8 logged path 2 3"), edge(6, 5, "transit", "", "w1-r9.json"),
                 edge(5, 3, "peer", "", "w1-r9.json"), edge(2, 6, "peer", "", "w1-r9.json")]
        self.G = {"us": 1, "round": 8, "known": known, "guesses": [edge(5, 8, "peer", "", "guess", tier="guess")],
                  "seen_paths": {}, "assumptions": None, "neighbours": [2, 4, 5],
                  "teams": {m["as_id"]: m["team"] for m in st["worlds"]["1"]["map"]}}
        lg = lambda no, a, b, on: {"no": no, "a_as": a, "b_as": b, "active_logged": on, "active_next": False}
        self.ledger = {"agreements": [lg(77, 5, 7, True), lg(78, 6, 5, True), lg(79, 5, 8, False)]}
        with mock.patch("tools.buy_reach.world_graph", return_value=self.G):
            self.bo = buy_options(st, "1", [], self.ledger)
        self.c = {c["as"]: c for c in self.bo["candidates"]}

    def gain(self, x, limit, tier):
        return {int(d) for d in self.c[x]["by_limit"][limit][tier]}

    def test_shape_and_tiers(self):
        self.assertEqual(self.bo["limits"], ["1", "2", "3", "any"])
        self.assertEqual(set(self.c), {2, 4, 5})
        self.assertEqual(self.bo["base"]["2"], [2, 3, 4])
        self.assertEqual((self.gain(5, "2", "known"), self.gain(5, "2", "ledger"), self.gain(5, "2", "guess")), ({5, 6}, {7}, {8}))
        self.assertEqual(self.c[5]["by_limit"]["2"]["ledger"]["7"], {"path": [5, 7], "ledger_nos": [77]})
        self.assertEqual((self.gain(5, "1", "known"), self.gain(5, "1", "ledger"), self.gain(5, "1", "guess")), ({5}, set(), set()))
        self.assertEqual(self.c[5]["by_limit"]["2"]["known"]["6"]["evidence"][0]["a"], 5)

    def test_tiers_disjoint_and_never_in_base(self):
        for c in self.bo["candidates"]:
            for key, L in c["by_limit"].items():
                k, l, g = ({int(d) for d in L[t]} for t in ("known", "ledger", "guess"))
                self.assertFalse(k & l or k & g or l & g, (c["as"], key))
                self.assertFalse((k | l | g) & (set(self.bo["base"][key]) | {1, 100}), (c["as"], key))

    def test_label_trap_and_replaces(self):
        self.assertEqual(self.c[2]["label_trap"], [10])
        self.assertEqual(self.gain(2, "2", "known"), set())
        self.assertEqual(self.c[2]["by_limit"]["2"]["if_trap_ended"], [6])
        self.assertIsNone(self.c[5]["by_limit"]["2"]["if_trap_ended"])
        self.assertEqual([r["id"] for r in self.c[5]["replaces"]], [12])
        self.assertEqual(self.c[5]["label_after"], "provider")
        self.assertEqual([f["id"] for f in self.c[5]["files"]], [12])

    def test_greedy_rank_skips_traps(self):
        self.assertEqual(self.c[5]["by_limit"]["2"]["rank"], 1)
        self.assertIsNone(self.c[2]["by_limit"]["2"]["rank"])
        self.assertEqual([p["as"] for p in self.bo["picks"]["2"]], [5])

    def test_reach_after_a_buy_grows_with_the_limit(self):
        # Gains alone need not grow (the base grows too); base + known gain does.
        for x in self.c:
            prev = set()
            for key in self.bo["limits"]:
                now = set(self.bo["base"][key]) | self.gain(x, key, "known")
                self.assertLessEqual(prev, now, (x, key))
                prev = now

    @unittest.skipUnless(shutil.which("node"), "Node needed for page tests")
    def test_page_counts_tiers_by_toggles(self):
        script = re.search(r"<script>(.*)</script>", PAGE.read_text(), re.S)[1].rsplit("load();", 1)[0]
        c = json.dumps(self.c[5])
        checks = f"""
const assert = require('node:assert/strict');
global.document = {{ addEventListener() {{}}, createElement: () => ({{}}), querySelectorAll: () => [] }};
const c = {c};
buyLimit = '2'; buyLedger = true; buyGuess = false;
assert.equal(addsText(c), '2 (+1 ledger)');
assert.deepEqual([...buyGain(c).keys()].sort(), [5, 6, 7]);
buyGuess = true; assert.equal(addsText(c), '2 (+1 ledger, +1 guess)');
buyLedger = false; buyGuess = false; assert.equal(addsText(c), '2'); assert.equal(buyGain(c).get(6).tier, 'known');
buyLimit = '1'; assert.equal(addsText(c), '1');
"""
        subprocess.run(["node", "-e", script + "\n" + checks], check=True, capture_output=True, text=True)


if __name__ == "__main__":
    unittest.main()
