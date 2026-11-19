# Tests for per-world round figures and partner money rows.
import json
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs, ledger, rules, round_diff

ROOT = Path(__file__).resolve().parents[2]
HEADER = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n"
BYTES_PER_MB = 1e6 / 8


def reading_row(src, dst, mb, team="Peer"):
    names = {13: "Us", 100: "Tier-1"}
    src_team, dst_team = (names.get(src, team), names.get(dst, team))
    size = int(mb * BYTES_PER_MB)
    return f"{src},{src_team},{dst},{dst_team},0,0.0,5.0,1,Web,{size},{size},0,0,0,0\n"


class RoundDiffTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.statement = json.loads((ROOT / "runs/statement-w4-r3.json").read_text())

    def files(self, statement=None, reading_rows=None):
        directory = Path(self.tmp.name)
        path = directory / "statement-w4-r3.json"
        path.write_text(json.dumps(statement or self.statement))
        readings = None
        if reading_rows is not None:
            readings = directory / "readings-w4-r3.csv"
            readings.write_text(HEADER + "".join(reading_rows))
        return inputs.RoundFiles(4, 3, path, readings)

    def test_world_round_matches_statement(self):
        result = round_diff.world_round(self.files(), self.rules)
        self.assertEqual(result.utility, self.statement["utility"])
        self.assertEqual(result.tier1_fee, self.statement["tier1_fee"])
        self.assertAlmostEqual(result.settlements_in, sum(self.statement["paid_by"].values()))
        self.assertEqual(result.settlements_out, 0.0)
        self.assertEqual((result.world, result.round), (4, 3))

    def test_on_time_share_per_class(self):
        result = round_diff.world_round(self.files(), self.rules)
        self.assertAlmostEqual(result.on_time_share["Web"], 0.7086, delta=1e-4)

    def test_world_round_flags_reuse_summary_alerts(self):
        self.statement["program_failed"] = "trap"
        result = round_diff.world_round(self.files(), self.rules)
        self.assertEqual(result.flags, ["program_failed: trap"])

    def test_world_round_raises_when_statement_does_not_reconcile(self):
        self.statement["utility"] += 50
        with self.assertRaises(ledger.ReconcileError):
            round_diff.world_round(self.files(), self.rules)

    def test_partner_rows_join_money_and_meters(self):
        self.statement["paid_by"] = {"18": 79.88}
        rows = round_diff.partner_rows(
            self.files(self.statement, [reading_row(13, 18, 100.0), reading_row(18, 13, 60.0)]), self.rules)
        (row,) = rows
        self.assertEqual((row.as_id, row.team, row.received, row.paid), (18, "Peer", 79.88, 0.0))
        self.assertAlmostEqual(row.mb_out, 100.0)
        self.assertAlmostEqual(row.mb_in, 60.0)
        self.assertIsNone(row.review)

    def test_paid_partner_without_traffic_is_flagged(self):
        self.statement["paid_by"] = {}
        self.statement["paid_to"] = {"22": 10.0}
        rows = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 5.0)]), self.rules)
        row = next(row for row in rows if row.as_id == 22)
        self.assertEqual((row.as_id, row.team, row.mb_in, row.mb_out), (22, "?", 0.0, 0.0))
        self.assertIn("no metered traffic", row.review)

    def test_price_above_tier1_fee_is_flagged(self):
        self.statement["paid_by"] = {"18": 40.0}
        (row,) = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 10.0)]), self.rules)
        self.assertIn("4.00/Mb", row.review)

    def test_partner_in_both_directions_is_one_gross_row(self):
        self.statement["paid_by"] = {"18": 5.0}
        self.statement["paid_to"] = {"18": 3.0}
        rows = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 100.0)]), self.rules)
        (row,) = rows
        self.assertEqual((row.received, row.paid), (5.0, 3.0))

    def test_tier1_is_not_a_partner(self):
        self.statement["paid_by"] = {}
        rows = round_diff.partner_rows(
            self.files(self.statement, [reading_row(13, 100, 50.0), reading_row(100, 13, 50.0)]), self.rules)
        self.assertEqual(rows, [])

    def test_missing_readings_returns_none(self):
        self.assertIsNone(round_diff.partner_rows(self.files(), self.rules))

    def test_r33_reason_is_none_for_cheap_traffic(self):
        row = round_diff.PartnerRow(4, 18, "Peer", 10.0, 0.0, 10.0, 10.0, None)
        self.assertIsNone(round_diff.r33_reason(row, self.rules))


if __name__ == "__main__":
    unittest.main()
