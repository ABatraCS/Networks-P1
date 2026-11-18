import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.traffic import routes


class AgreementLinksTest(unittest.TestCase):
    def test_chain_aliases_pending_and_no_link_joint_bid(self):
        state = {"agreement_files": [
            {"id": 1, "world": 2, "status": "signed", "in_force": [3, 5],
             "parties_as_written": ["A", "B", "C"], "parties": [{"team": t} for t in ("Alpha", "Beta", "Gamma")],
             "links": [["A", "B", "transit"], ["B", "C", "transit"]]},
            {"id": 2, "world": 2, "status": "open", "in_force": [3, 5], "links": [["Alpha", "Beta", "peer"]]},
            {"id": 3, "world": 2, "status": "signed", "in_force": [3, 9], "links": []},
        ]}
        links = routes.agreement_links(state, 2, 4)
        self.assertEqual([(l["buyer"], l["seller"], l["active"]) for l in links],
                         [("Alpha", "Beta", True), ("Beta", "Gamma", True), ("Alpha", "Beta", False)])
        self.assertFalse(any(l["active"] for l in routes.agreement_links(state, 2, 6)))
        self.assertEqual(routes.agreement_links(state, 1, 4), [])

    def test_declined_renewal_is_not_early_cancellation(self):
        a = {"id": 1, "world": 1, "rounds": [1, 3], "declined": True, "a": "A", "b": "B", "kind": "transit"}
        self.assertTrue(routes.agreement_links({"agreements": [a]}, 1, 2)[0]["active"])
        a["ends_before"] = 2
        self.assertFalse(routes.agreement_links({"agreements": [a]}, 1, 2)[0]["active"])


class DiaryRoutesTest(unittest.TestCase):
    def test_dedup_paths_preserve_conflicts_and_coverage(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "routes_offered.csv").write_text(
                "prefix,rel,as_path\n10.8.0.0/17,peer,7 8\n10.8.128.0/17,peer,7 8\n"
                "10.8.0.0/17,peer,7 8\n10.8.0.0/17,provider,9 8\n0.0.0.0/0,tier1,100\n"
                "10.1.0.0/17,backup,4\n")
            (root / "ports.csv").write_text("peer_as,rel\n7,peer\n7,peer\n9,provider\n100,tier1\n")
            (root / "coverage.csv").write_text("kind,omitted\nroutes_offered,2\n")
            selected, roles, notes = routes.selected_routes(root, 1)
        self.assertEqual(len(selected), 3)
        self.assertEqual(selected[1]["prefixes"], ["10.8.0.0/17", "10.8.128.0/17"])
        self.assertEqual(roles, {7: ["peer"], 9: ["provider"]})
        self.assertTrue(any("omitted" in note for note in notes))
        self.assertTrue(any("conflicting" in note for note in notes))

    def test_manifest_notes_report_saved_omitted_and_incomplete_routes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "routes_offered.csv").write_text("prefix,rel,as_path\n")
            (root / "ports.csv").write_text("peer_as,rel\n")
            for status, total, saved, omitted in [("complete", 0, 0, 0), ("truncated", 2000, 1500, 500), ("incomplete", 2000, 0, 0)]:
                (root / "route_snapshot.csv").write_text(
                    "status,total_routes,decoded_routes,omitted_routes,total_ports,decoded_ports\n"
                    f"{status},{total},{saved},{omitted},2,2\n")
                _, _, notes = routes.selected_routes(root, 1)
                self.assertIn(f"snapshot {status}", notes[0])
                self.assertIn(f"{saved} of {total} routes saved", notes[0])
                self.assertIn(f"{omitted} omitted", notes[0])
                self.assertTrue(any("rejected offers" in n for n in notes))


@unittest.skipUnless(routes.EVALUATOR.is_file(), f"Build native policy evaluator: {routes.BUILD}")
class ExportPolicyTest(unittest.TestCase):
    def query(self, learned, to_rel, *, our_as=20, dest=8, via=7, to=9, path=None):
        return {"as_id": our_as, "dest": dest, "to": to, "to_rel": routes.REL[to_rel],
                "route": {"neighbour": via, "rel": routes.REL[learned], "as_path": [via,dest] if path is None else path}}

    def test_usual_export_matrix_and_platform_constraints(self):
        questions = [self.query(source,target) for source in ("own","customer","peer","provider","tier1")
                     for target in ("customer","peer","provider","backup","none")]
        result = routes.evaluate(questions)
        for q, r in zip(questions, result):
            expected = q["to_rel"] in (1,2,3) and q["route"]["rel"] != 5 and (q["route"]["rel"] in (0,1) or q["to_rel"] == 1)
            self.assertEqual(r["usual"], expected)
            self.assertEqual(r["current"], expected)
        for q in (self.query("peer","customer",to=8), self.query("peer","customer",to=7), self.query("backup","customer")):
            self.assertTrue(routes.evaluate([q])[0]["platform_blocked"])

    def test_current_source_exceptions_both_directions(self):
        q = [self.query("provider","customer",our_as=29,via=19),
             self.query("peer","provider",our_as=29,to=19),
             self.query("own","provider",our_as=29,to=19,dest=29,path=[]),
             self.query("peer","peer",our_as=5,via=3,dest=3,to=10,path=[3]),
             self.query("peer","peer",our_as=5,via=10,dest=10,to=3,path=[10]),
             self.query("peer","peer",our_as=5,via=3,dest=4,to=10,path=[3,4])]
        r = routes.evaluate(q)
        self.assertEqual([x["current"] for x in r], [False,False,True,True,True,False])
        self.assertTrue(r[0]["usual"])
        self.assertFalse(r[3]["usual"])

    def test_what_if_buy_sell_changes_onward_not_packet_direction(self):
        selected = [dict(dest=20,neighbour=20,rel="own",as_path=[],prefixes=[]),
                    dict(dest=8,neighbour=7,rel="peer",as_path=[7,8],prefixes=["10.8.0.0/16"])]
        report = routes.scenarios(20,selected,{7:["peer"],9:["peer"],10:["customer"]},{7})["7"]
        buy = {r["to"]:r["current"] for r in report["provider"]["onward"]}
        sell = {r["to"]:r["current"] for r in report["customer"]["onward"]}
        self.assertEqual(buy,{9:False,10:True})
        self.assertEqual(sell,{9:True,10:True})
        self.assertEqual(report["none"]["onward"],[])
        self.assertEqual(report["backup"]["onward"],[])

    def test_opposite_transit_roles_are_unknown_not_mutual(self):
        report = routes.scenarios(20,[],{7:["provider","customer"]},{7})
        self.assertIn("error",report["7"]["recorded"])

    def test_stale_binary_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            changed = Path(tmp)/"policy.rs"; changed.write_text("changed")
            with patch.object(routes,"POLICY",changed), self.assertRaisesRegex(ValueError,"stale"):
                routes.evaluate([])


if __name__ == "__main__":
    unittest.main()
