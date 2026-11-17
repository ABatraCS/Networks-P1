import json
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs, links, rules, summary, transit

ROOT = Path(__file__).resolve().parents[2]


class TransitHistoryTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.files = inputs.RoundFiles(4, 2, self.root / "statement-w4-r2.json", self.root / "readings.csv")
        self.statement = {"paid_by": {"19": 98.84}, "paid_to": {"19": 2.0}}

    def row(self, neighbour, direction, mb, name="Video"):
        return links.LinkRow(neighbour, {19: "Customer", 14: "Peer"}[neighbour], direction, name, mb, mb - 1, 0, 1, 0, 1)

    def test_receipts_are_counterpart_totals_and_egress_is_not_customer_attributed(self):
        state = {"team": "Us", "as_of": "2026-11-16T22:00:00Z", "agreements": [
            {"id": 202, "world": 4, "kind": "transit", "a": "Customer", "b": "Us", "rounds": [1, 2]},
            {"id": 203, "world": 4, "kind": "peer", "a": "Us", "b": "Customer", "rounds": [1, 2]},
            {"id": 204, "world": 4, "kind": "peer", "a": "Us", "b": "Peer", "rounds": [3, 4]}]}
        (self.root / "state.json").write_text(json.dumps(state))
        result = transit.history(self.files, self.statement, [self.row(19, "in", 120), self.row(19, "out", 80), self.row(14, "out", 320)])
        receipt = result["received"][0]
        self.assertEqual(result["received_total"], 98.84)
        self.assertEqual(receipt["received"], 98.84)  # not divided between its two agreements
        self.assertEqual(receipt["paid"], 2)
        self.assertEqual(receipt["agreements"], ["peer · agreement 203", "transit customer · agreement 202"])
        self.assertEqual((receipt["in_mb"], receipt["out_mb"], receipt["on_time_mb"]), (120, 80, 198))
        self.assertEqual([(row["neighbour"], row["mb"], row["share"]) for row in result["outgoing"]], [(14, 320, .8), (19, 80, .2)])
        self.assertEqual(result["outgoing"][0]["agreements"], [])  # future agreement does not label an old round
        self.assertNotIn("customer", result["outgoing"][0])
        self.assertEqual(result["agreement_as_of"], state["as_of"])

    def test_missing_readings_and_state_keep_known_income(self):
        files = inputs.RoundFiles(4, 2, self.files.statement, None)
        result = transit.history(files, self.statement, None)
        self.assertEqual(result["received_total"], 98.84)
        self.assertIsNone(result["received"][0]["in_mb"])
        self.assertIsNone(result["received"][0]["out_mb"])
        self.assertIsNone(result["outgoing"])
        self.assertEqual(result["received"][0]["agreements"], [])
        self.assertIsNone(result["agreement_source"])

    def test_signed_file_party_aliases_and_round_range(self):
        state = {"team": "Us", "agreement_files": [
            {"id": 9, "world": 4, "status": "signed", "in_force": [2, 3],
             "parties_as_written": ["C", "U"], "parties": [{"team": "Customer"}, {"team": "Us"}],
             "links": [["C", "U", "transit"]]}]}
        (self.root / "state.json").write_text(json.dumps(state))
        result = transit.history(self.files, self.statement, [self.row(19, "in", 5)])
        self.assertEqual(result["received"][0]["agreements"], ["transit customer · file 9"])
        older = inputs.RoundFiles(4, 1, self.files.statement, self.files.readings)
        self.assertEqual(transit.history(older, self.statement, [self.row(19, "in", 5)])["received"][0]["agreements"], [])

    def test_round_summary_receipts_match_existing_utility_lines(self):
        files = next(f for f in inputs.find_rounds([ROOT / "a4-notes/RoundLogs/r2"]) if f.world == 4)
        result = summary.round_summary(files, rules.load_rules(ROOT / "rules.json"))
        self.assertAlmostEqual(result["settlement_history"]["received_total"], 98.84)
        self.assertAlmostEqual(result["settlement_history"]["received_total"], sum(line["dollars"] for line in result["lines"] if line["category"] == "settlement_in"))


if __name__ == "__main__":
    unittest.main()
