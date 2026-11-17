# Tests for per-round summaries, alerts and the cross-world season leak table.
import json
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs, rules, summary

ROOT = Path(__file__).resolve().parents[2]
R2_LOGS = ROOT / "a4-notes/RoundLogs/r2"
R1_LOGS = ROOT / "runs"


def files_for(directory, world, round_number):
    return next(f for f in inputs.find_rounds([directory]) if (f.world, f.round) == (world, round_number))


class SummaryTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")

    def test_summary_w3_r2_gap(self):
        result = summary.round_summary(files_for(R2_LOGS, 3, 2), self.rules)
        self.assertAlmostEqual(result["gap_to_par"], 1105.3, delta=0.1)
        self.assertAlmostEqual(result["score"], 63.4, delta=0.1)
        self.assertEqual(result["leaks"][0]["category"], "tier1")
        self.assertAlmostEqual(result["leaks"][0]["dollars"], 897.4, delta=0.1)

    def test_summary_without_readings(self):
        with tempfile.TemporaryDirectory() as tmp:
            copy = Path(tmp) / "statement-w1-r1.json"
            copy.write_text((R1_LOGS / "statement-w1-r1.json").read_text())
            result = summary.round_summary(files_for(Path(tmp), 1, 1), self.rules)
        self.assertIsNone(result["links"])
        self.assertTrue(result["leaks"])

    def test_flags_become_alerts(self):
        statement = json.loads((R2_LOGS / "statement-w3-r2.json").read_text())
        statement.update(program_failed="trap", failed={"18": 1})
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w3-r2.json").write_text(json.dumps(statement))
            result = summary.round_summary(files_for(Path(tmp), 3, 2), self.rules)
        self.assertEqual(len(result["alerts"]), 2)

    def test_reconcile_error_returns_error_only(self):
        statement = json.loads((R2_LOGS / "statement-w3-r2.json").read_text())
        statement["utility"] += 50
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w3-r2.json").write_text(json.dumps(statement))
            result = summary.round_summary(files_for(Path(tmp), 3, 2), self.rules)
        self.assertEqual(set(result), {"world", "round", "error"})

    def test_missing_key_returns_error_for_that_round_only(self):
        statement = json.loads((R2_LOGS / "statement-w3-r2.json").read_text())
        del statement["tier1_mb"]
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w3-r2.json").write_text(json.dumps(statement))
            (Path(tmp) / "statement-w1-r2.json").write_text((R2_LOGS / "statement-w1-r2.json").read_text())
            with self.assertLogs("tools.money.summary", level="ERROR"):
                result = summary.season(inputs.find_rounds([Path(tmp)]), self.rules)
        by_world = {item["world"]: item for item in result["rounds"]}
        self.assertEqual(set(by_world[3]), {"world", "round", "error"})
        self.assertIn("KeyError", by_world[3]["error"])
        self.assertIn("statement-w3-r2.json", by_world[3]["error"])
        self.assertIn("score", by_world[1])

    def test_rules_mismatch_returns_error(self):
        statement = json.loads((R2_LOGS / "statement-w3-r2.json").read_text())
        statement["homes"]["Video"] += 5.0
        statement["utility"] += 5.0
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w3-r2.json").write_text(json.dumps(statement))
            result = summary.round_summary(files_for(Path(tmp), 3, 2), self.rules)
        self.assertTrue(result["error"].startswith("rules.json disagrees with statement"))

    def test_season_top_leaks_latest_round_only(self):
        files = [f for f in inputs.find_rounds([R1_LOGS]) if f.round == 1] + inputs.find_rounds([R2_LOGS])
        result = summary.season(files, self.rules)
        self.assertTrue(result["top_leaks"])
        self.assertTrue(all(leak["round"] == 2 for leak in result["top_leaks"]))
        dollars = [leak["dollars"] for leak in result["top_leaks"]]
        self.assertEqual(dollars, sorted(dollars, reverse=True))


if __name__ == "__main__":
    unittest.main()
