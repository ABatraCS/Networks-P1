# Tests for the per-link, per-direction reading table.
import unittest
from pathlib import Path

from tools.money import inputs, links, rules

ROOT = Path(__file__).resolve().parents[2]
LOGS = ROOT / "a4-notes/RoundLogs/r2"


def make_reading(src, dst, class_name, late=0.0, lost=0.0, epoch=0):
    return inputs.Reading(src, f"t{src}", dst, f"t{dst}", epoch, class_name, 10.0, 10.0 - late - lost, late, lost, 1.0)


class LinksTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")

    def test_link_table_directions(self):
        readings = inputs.load_readings(LOGS / "readings-w3-r2.csv")
        rows = links.link_table(readings, 13, self.rules)
        to_18 = [row for row in rows if row.neighbour == 18]
        self.assertTrue(to_18)
        self.assertIn("out", {row.direction for row in to_18})
        for row in rows:
            self.assertGreaterEqual(row.mb + 1e-9, row.on_time_mb + row.late_mb + row.lost_mb)

    def test_sums_epochs_and_prices_misses(self):
        readings = [make_reading(1, 9, "Calls", late=1, lost=2, epoch=0), make_reading(1, 9, "Calls", late=1, epoch=1), make_reading(9, 1, "Calls")]
        rows = links.link_table(readings, 1, self.rules)
        out = next(row for row in rows if row.direction == "out")
        self.assertEqual((out.neighbour, out.mb, out.late_mb, out.lost_mb), (9, 20.0, 2.0, 2.0))
        self.assertAlmostEqual(out.missed_dollars, 4 * self.rules.classes["Calls"].home_price_per_mb)
        self.assertEqual(rows[0], out)
        self.assertEqual({row.direction for row in rows}, {"in", "out"})
