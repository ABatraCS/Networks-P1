"""Route map: route collapse, backup-to-self, Tier-1 default, alias join, next-round coverage, buy/sell."""
import unittest

from tools.site.reach import assign_hues, classify, collapse, fmt_term, world_report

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


if __name__ == "__main__":
    unittest.main()
