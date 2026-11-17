# Tests that utility lines reconcile to the statement and score matches.
import copy
import unittest
from pathlib import Path

from tools.money import inputs, ledger, rules

ROOT = Path(__file__).resolve().parents[2]
R2_DIR = ROOT / "a4-notes/RoundLogs/r2"


def r2_statement(world: int) -> dict:
    return inputs.load_statement(R2_DIR / f"statement-w{world}-r2.json")


class LedgerTest(unittest.TestCase):
    def test_r2_all_worlds_reconcile(self):
        for world in (1, 2, 3, 4):
            statement = r2_statement(world)
            ledger.reconcile(ledger.utility_lines(statement), statement)

    def test_w3_r2_lines(self):
        lines = {(l.category, l.item): l.dollars for l in ledger.utility_lines(r2_statement(3))}
        self.assertAlmostEqual(lines[("settlement_out", "18")], -74.48, places=4)
        self.assertAlmostEqual(lines[("tier1", "Tier-1 fee")], -897.41808, places=4)

    def test_r2_statements_match_rules(self):
        loaded = rules.load_rules(ROOT / "rules.json")
        for world in (1, 2, 3, 4):
            ledger.check_rules(r2_statement(world), loaded)

    def test_tampered_home_price_raises(self):
        statement = copy.deepcopy(r2_statement(3))
        statement["homes"]["Video"] += 5.0
        with self.assertRaises(ledger.ReconcileError) as caught:
            ledger.check_rules(statement, rules.load_rules(ROOT / "rules.json"))
        self.assertTrue(str(caught.exception).startswith("rules.json disagrees with statement"))

    def test_tampered_tier1_fee_raises(self):
        statement = copy.deepcopy(r2_statement(3))
        statement["tier1_fee"] += 5.0
        with self.assertRaises(ledger.ReconcileError):
            ledger.check_rules(statement, rules.load_rules(ROOT / "rules.json"))

    def test_reconcile_mismatch_raises(self):
        statement = copy.deepcopy(r2_statement(3))
        lines = ledger.utility_lines(statement)
        statement["utility"] += 1.0
        with self.assertRaises(ledger.ReconcileError):
            ledger.reconcile(lines, statement)

    def test_score_w3_r2(self):
        game_rules = rules.load_rules(ROOT / "rules.json")
        self.assertAlmostEqual(ledger.score(r2_statement(3), game_rules), 63.4, places=1)

    def test_score_clamps_to_upper_bound(self):
        game_rules = rules.load_rules(ROOT / "rules.json")
        statement = copy.deepcopy(r2_statement(3))
        statement["utility"] = statement["par"] * 100 + 1e6
        self.assertEqual(ledger.score(statement, game_rules), game_rules.score_clamp[1])


if __name__ == "__main__":
    unittest.main()
