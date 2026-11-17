import json
import unittest
from copy import deepcopy
from pathlib import Path

from tools.traffic.ideal import expected

ROOT = Path(__file__).resolve().parents[2]


class IdealTest(unittest.TestCase):
    def setUp(self):
        self.rules = json.loads((ROOT / "rules.json").read_text())
        self.world = {"map": [{"as_id": n + 1, "sector": n // 4} for n in range(32)]}

    def test_published_rates_local_overlap_and_home_company_income(self):
        model = expected(self.rules, self.world, 5, 10)
        total = lambda key: sum(c["mb"] for c in model["tiles"][key].values())
        self.assertAlmostEqual(total("5"), 75)  # Local company/home packet counts once.
        self.assertAlmostEqual(total("6"), 150)  # Each AS's company serves the other's home.
        self.assertAlmostEqual(total("1"), 76)  # Nearby homes + Trading.
        self.assertAlmostEqual(total("13"), 31)  # Far homes + Trading.
        self.assertAlmostEqual(total("100"), 300)
        self.assertAlmostEqual(model["total_mbps"], 205.3)
        self.assertAlmostEqual(model["total_mb"], 2053)
        self.assertAlmostEqual(sum(total(key) for key in model["tiles"]), 2053)
        self.assertEqual(model["income"]["homes"], {"Web":510, "Video":1260, "Calls":1050, "Trading":0})
        self.assertEqual(model["income"]["companies"], {"Amazon":50,"Netflix":150,"Zoom":400,"Jane Street":200})
        self.assertAlmostEqual(model["gross_income"], 3620)
        # Only the home-involving half of other-sector-company traffic earns our home income.
        self.assertEqual(model["tiles"]["6"]["Web"], {"mb":30, "mbps":3, "home_mb":15})

    def test_ring_wraparound_and_duration_do_not_change_rates_or_contract_shares(self):
        first = expected(self.rules, self.world, 1, 10)
        second = expected(self.rules, self.world, 1, 20)
        self.assertAlmostEqual(sum(c["mb"] for c in first["tiles"]["29"].values()), 76)
        self.assertEqual(first["total_mbps"], second["total_mbps"])
        self.assertEqual(first["total_mb"] * 2, second["total_mb"])
        self.assertEqual(first["income"]["companies"], second["income"]["companies"])
        self.assertEqual(first["income"]["homes"]["Calls"] * 2, second["income"]["homes"]["Calls"])

    def test_rule_rate_changes_drive_model_without_changing_other_inputs(self):
        changed = deepcopy(self.rules)
        changed["traffic"]["external"]["Web"] += 2
        first = expected(self.rules, self.world, 5, 10)
        second = expected(changed, self.world, 5, 10)
        self.assertAlmostEqual(second["total_mb"] - first["total_mb"], 20)
        self.assertEqual(second["income"]["homes"]["Web"] - first["income"]["homes"]["Web"], 20)
        self.assertEqual(second["income"]["companies"], first["income"]["companies"])

    def test_invalid_map_or_duration_is_not_zero_or_guessed(self):
        for duration in (None, 0, -1, float("nan")):
            with self.assertRaisesRegex(ValueError, "duration"):
                expected(self.rules, self.world, 5, duration)
        with self.assertRaisesRegex(ValueError, "complete world map"):
            expected(self.rules, {"map":self.world["map"][:-1]}, 5, 10)


if __name__ == "__main__":
    unittest.main()
