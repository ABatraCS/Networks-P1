# Tests for ranked home, company, fee and control-traffic losses.
import unittest
from pathlib import Path

from tools.money import inputs, leaks, rules

ROOT = Path(__file__).resolve().parents[2]
LOGS = ROOT / "a4-notes/RoundLogs/r2"


def load(world):
    statement = inputs.load_statement(LOGS / f"statement-w{world}-r2.json")
    readings = inputs.load_readings(LOGS / f"readings-w{world}-r2.csv")
    return statement, readings


class LeaksTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")

    def test_w3_calls_leak(self):
        statement, _ = load(3)
        calls = next(leak for leak in leaks.home_leaks(statement, self.rules) if leak.item == "Calls")
        self.assertAlmostEqual(calls.dollars, (29.02 - 22.32) * 35, delta=0.1)

    def test_amazon_equal_split_has_no_leak(self):
        statement, _ = load(1)
        amazon = next(leak for leak in leaks.company_leaks(statement, self.rules) if leak.item == "Amazon")
        self.assertLess(amazon.dollars, 0.5)

    def test_zero_q_company_evidence_says_unknown(self):
        statement, _ = load(3)
        statement = {**statement, "q": {**statement["q"], "Zoom": 0.0}, "companies": {**statement["companies"], "Zoom": 0.0}}
        zoom = next(leak for leak in leaks.company_leaks(statement, self.rules) if leak.item == "Zoom")
        self.assertIn("unknown", zoom.evidence)
        self.assertGreater(zoom.dollars, 0)

    def test_company_evidence_has_gain(self):
        statement, _ = load(3)
        jane = next(leak for leak in leaks.company_leaks(statement, self.rules) if leak.item == "Jane Street")
        self.assertIn("+0.1", jane.evidence)

    def test_control_traffic_w3(self):
        statement, readings = load(3)
        control = next(leak for leak in leaks.fee_leaks(statement, readings, self.rules) if leak.category == "control")
        self.assertGreater(control.dollars, 3.0)
        self.assertLess(control.dollars, 5.0)
        self.assertTrue(control.evidence.endswith(" (part of the Tier-1 fee)"))

    def test_fee_leaks_without_readings_skip_control(self):
        statement, _ = load(3)
        found = leaks.fee_leaks(statement, None, self.rules)
        self.assertEqual({leak.category for leak in found}, {"tier1", "settlement_out"})
        settlement = next(leak for leak in found if leak.category == "settlement_out")
        self.assertEqual((settlement.item, settlement.dollars), ("18", 74.48))
