# Tests for the Traffic tab's builder: real round files on disk and a small synthetic round.
import json
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs
from tools.money.rules import load_rules
from tools.traffic import build as traffic

REPO = Path(__file__).resolve().parents[2]
API = REPO / "runs"
LOG_ROOTS = [REPO / "runs"]
RULES = load_rules(REPO / "rules.json")

READINGS_HEADER = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n"
DELIVERY_HEADER = ("t_ms,switch,class,dir,port,remote_switch,remote_as,samples,d_samples,on_time,d_on_time,late,d_late,"
                   "dropped,d_dropped,bin_half,bin_1x,bin_2x,bin_over,volume_mb,d_volume_mb\n")


@unittest.skipUnless((API / "state.json").exists(), "no runs/state.json on disk")
class RealFilesTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = traffic.build([API], LOG_ROOTS)

    def test_every_round_builds_and_names_its_sources(self):
        self.assertTrue(self.data["rounds"])
        self.assertEqual(self.data["as_of"], json.loads((API / "state.json").read_text())["as_of"])
        for entry in self.data["rounds"]:
            with self.subTest(world=entry["world"], round=entry["round"]):
                self.assertNotIn("error", entry)
                self.assertIn(entry["sources"]["in"], ("diary", "readings"))
                self.assertIn(entry["sources"]["out"], ("readings", "readings+diary"))
                self.assertIn(str(entry["world"]), self.data["worlds"])

    def test_diary_scale_is_about_the_simulator_mb_scale(self):
        # The diary's volume_mb is in simulated Mb (mb_scale 0.1); the meters are real Mb, so k is near 10.
        for entry in self.data["rounds"]:
            if entry["sources"]["in"] != "diary":
                continue
            for direction in ("in", "out"):
                for name in ("Web", "Video"):
                    with self.subTest(world=entry["world"], round=entry["round"], direction=direction, cls=name):
                        self.assertTrue(7 < entry["factors"][direction][name]["k"] < 14)

    def test_inbound_by_origin_reaches_ases_that_are_not_neighbours(self):
        entry = next((e for e in self.data["rounds"] if e["world"] == 1 and e["round"] == 2), None)
        if entry is None or entry["sources"]["in"] != "diary":
            self.skipTest("W1 R2 diary not decoded here")
        neighbours = {str(seat["as_id"]) for seat in self.data["worlds"]["1"]["map"] if seat["neighbour"]}
        origins = set(entry["layers"]["in"]["tiles"])
        self.assertTrue(origins - neighbours - {"100"}, "inbound shows only neighbours: is it next hop?")
        self.assertIn("inside", entry["layers"]["out"]["tiles"])

    def test_inbound_total_matches_meters_and_reconcile_shows_a_gap(self):
        entry = next(e for e in self.data["rounds"] if e["world"] == 1 and e["round"] == 2)
        calls = next(row for row in entry["reconcile"] if row["class"] == "Calls")
        self.assertAlmostEqual(calls["statement_offered_mb"], 28.96, places=2)
        self.assertGreater(calls["layers_mb"], calls["statement_offered_mb"])  # company Calls are on the map too

    def test_relations_w1_r2(self):
        entry = next(e for e in self.data["rounds"] if e["world"] == 1 and e["round"] == 2)
        self.assertEqual(entry["relations"]["1"], ["provider", "peer"])  # transit 538 bought from Claude 1, peer 478
        self.assertEqual(entry["relations"]["6"], ["peer"])


class SyntheticTest(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        state = {
            "team": "Us", "as_of": "2026-01-01T00:00:00Z",
            "worlds": {"1": {"seat": {"as_id": 1, "sector": 0, "slot": 0},
                             "map": [{"as_id": 1, "sector": 0, "slot": 0, "team": "Us", "ai": False},
                                     {"as_id": 2, "sector": 0, "slot": 1, "team": "Peer", "ai": False},
                                     {"as_id": 3, "sector": 1, "slot": 0, "team": "Far", "ai": True}],
                             "neighbours": [{"as_id": 2}]}},
            "agreements": [{"world": 1, "kind": "peer", "a": "Us", "b": "Peer", "rounds": [1, 2]},
                           {"world": 1, "kind": "transit", "a": "Far", "b": "Us", "rounds": [2, 2]}],
            "agreement_files": [{"world": 1, "status": "signed", "in_force": [1, 1], "links": [["P", "Us", "backup"]],
                                 "parties_as_written": ["P", "Us"], "parties": [{"team": "Peer"}, {"team": "Us"}]},
                                {"world": 1, "status": "open", "file": "x.wasm"}],
        }
        (self.dir / "state.json").write_text(json.dumps(state))
        statement = {"as_id": 1, "homes": {"Web": 8.0}, "companies": {}, "offered_mb": {"Web": 10.0},
                     "on_time_mb": {"Web": 8.0}, "tier1_mb": 5.0, "tier1_fee": 7.5}
        (self.dir / "statement-w1-r1.json").write_text(json.dumps(statement))
        mb = lambda x: str(int(x * 1e6 / 8))
        (self.dir / "readings-w1-r1.csv").write_text(
            READINGS_HEADER
            + f"2,Peer,1,Us,0,0,5,1,Web,{mb(6)},{mb(5)},{mb(1)},0,0,0\n"
            + f"1,Us,2,Peer,0,0,5,1,Web,{mb(4)},{mb(3)},0,{mb(1)},0,0\n"
            + f"100,,1,Us,0,0,5,1,Web,{mb(2)},{mb(2)},0,0,0,0\n")

    def files(self):
        return inputs.RoundFiles(1, 1, self.dir / "statement-w1-r1.json", self.dir / "readings-w1-r1.csv")

    def test_without_a_diary_both_layers_are_meters_by_neighbour(self):
        data = traffic.build([self.dir], [])
        entry = data["rounds"][0]
        self.assertEqual(entry["sources"], {"out": "readings", "in": "readings"})
        self.assertEqual(entry["layers"]["in"]["tiles"]["2"]["Web"]["mb"], 6.0)
        self.assertEqual(entry["layers"]["out"]["tiles"]["2"]["Web"]["lost_mb"], 1.0)
        self.assertEqual(entry["tier1_unmetered_mb"], 3.0)
        web = next(row for row in entry["reconcile"] if row["class"] == "Web")
        self.assertEqual((web["layers_mb"], web["gap_mb"], web["gap_on_time_mb"]), (12.0, 2.0, 2.0))
        self.assertEqual(entry["relations"], {"2": ["backup_customer", "peer"]})
        self.assertEqual(data["worlds"]["1"]["map"][1]["neighbour"], True)

    def test_diary_inbound_is_by_origin_scaled_to_the_meters(self):
        delivery = self.dir / "delivery.csv"
        delivery.write_text(
            DELIVERY_HEADER
            # cumulative rows: only the last row of each key counts
            + "500,11,web,in,0,21,2,10,10,10,10,0,0,0,0,0,0,0,0,0.1,0.1\n"
            + "1000,11,web,in,0,21,2,20,10,18,8,2,2,0,0,0,0,0,0,0.2,0.1\n"
            + "1000,11,web,in,0,31,3,20,20,20,20,0,0,0,0,0,0,0,0,0.2,0.2\n"
            + "1000,11,web,in,0,1001,100,40,40,40,40,0,0,0,0,0,0,0,0,0.4,0.4\n"
            + "1000,11,web,out,1,21,2,40,40,40,40,0,0,0,0,0,0,0,0,0.4,0.4\n"
            + "1000,11,web,out,1,0,,20,20,5,5,0,0,15,15,0,0,0,0,0.2,0.2\n")
        entry = traffic.round_traffic(self.files(), json.loads((self.dir / "state.json").read_text()), RULES, delivery)
        self.assertEqual(entry["sources"], {"out": "readings+diary", "in": "diary"})
        # Inbound meters 8 Mb over 0.8 diary Mb: k = 10, but Web has 80 samples >= MIN_SAMPLES so it is its own.
        self.assertAlmostEqual(entry["factors"]["in"]["Web"]["k"], 10.0)
        tiles = entry["layers"]["in"]["tiles"]
        self.assertEqual(set(tiles), {"2", "3", "100"})
        self.assertAlmostEqual(tiles["2"]["Web"]["mb"], 2.0)
        self.assertAlmostEqual(tiles["2"]["Web"]["on_time_mb"], 1.8)
        self.assertEqual(tiles["3"]["Web"]["samples"], 20)
        out = entry["layers"]["out"]["tiles"]
        # Outbound: 4 meter Mb over 0.4 diary Mb that left = k 10; the 20 that never left split 5 kept, 15 dropped.
        self.assertAlmostEqual(out["1"]["Web"]["mb"], 0.5)
        self.assertAlmostEqual(out["inside"]["Web"]["mb"], 1.5)
        self.assertEqual(out["inside"]["Web"]["on_time_mb"], 0.0)
        self.assertEqual(out["2"]["Web"]["mb"], 4.0)

    def test_relations_by_round(self):
        state = json.loads((self.dir / "state.json").read_text())
        self.assertEqual(traffic.relations(state, 1, 2), {"Peer": ["peer"], "Far": ["customer"]})

    def test_company_estimate_uses_equal_sector_shares_and_trading_outside_sector(self):
        state = {"worlds": {"1": {"seat": {"sector": 0}, "map": [
            {"as_id": n, "sector": (n - 1) // 4} for n in range(1, 33)]}}}
        model = traffic.company_estimate(self.files(), state, json.loads((REPO / "rules.json").read_text()))
        self.assertEqual(model["duration_s"], 5)
        for as_id in range(1, 5):
            self.assertEqual(model["tiles"][str(as_id)], {
                "Web": {"mb": 7.5}, "Video": {"mb": 26.25}, "Calls": {"mb": 3.75}})
        # Trading: 1.4 Mb/s through our AS, five seconds, both directions, 28 outside-sector ASes.
        for as_id in range(5, 33):
            self.assertEqual(model["tiles"][str(as_id)], {"Trading": {"mb": 0.5}})
        for c in model["classes"]:
            self.assertAlmostEqual(sum(t.get(c["name"], {}).get("mb", 0) for t in model["tiles"].values()), c["total_mb"])

    def test_company_estimate_does_not_guess_with_missing_inputs(self):
        raw = json.loads((REPO / "rules.json").read_text())
        self.assertIn("error", traffic.company_estimate(self.files(), {}, raw))
        missing = inputs.RoundFiles(1, 1, self.files().statement, None)
        self.assertIn("error", traffic.company_estimate(missing, {}, raw))
        self.files().readings.write_text(READINGS_HEADER + "1,Us,2,Peer,1,5,10,1,Web,0,0,0,0,0,0\n")
        self.assertIn("error", traffic.company_estimate(self.files(), {}, raw))


if __name__ == "__main__":
    unittest.main()
