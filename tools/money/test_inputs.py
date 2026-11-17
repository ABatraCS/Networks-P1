# Tests for round file discovery, readings units and rules loading.
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs, rules

ROOT = Path(__file__).resolve().parents[2]
HEADER = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n"


class InputsTest(unittest.TestCase):
    def test_finds_r2_worlds(self):
        found = [f for f in inputs.find_rounds([ROOT / "a4-notes/RoundLogs"]) if f.round == 2]
        self.assertEqual([f.world for f in found], [1, 2, 3, 4])
        self.assertTrue(all(f.round == 2 and f.readings is not None for f in found))

    def test_missing_readings_is_none(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w1-r1.json").write_text("{}")
            (found,) = inputs.find_rounds([Path(tmp)])
        self.assertIsNone(found.readings)
        self.assertIsNone(inputs.load_readings(None))

    def test_duplicate_world_round_raises(self):
        with tempfile.TemporaryDirectory() as first, tempfile.TemporaryDirectory() as second:
            for root in (first, second):
                (Path(root) / "statement-w1-r2.json").write_text("{}")
            with self.assertRaises(ValueError) as caught:
                inputs.find_rounds([Path(first), Path(second)])
        self.assertIn(first, str(caught.exception))
        self.assertIn(second, str(caught.exception))

    def test_log_found_in_log_roots(self):
        with tempfile.TemporaryDirectory() as api, tempfile.TemporaryDirectory() as logs:
            (Path(api) / "statement-w2-r3.json").write_text("{}")
            (Path(logs) / "sub").mkdir()
            (Path(logs) / "sub" / "log-w2-r3.log").write_text("")
            (found,) = inputs.find_rounds([Path(api)], log_roots=[Path(logs)])
        self.assertEqual(found.log, Path(logs) / "sub" / "log-w2-r3.log")

    def test_flat_downloads_join_companions_and_skip_archived_api_variant(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("statement-w4-r1.json", "api-statement-w4-r1.json"):
                (root / name).write_text("{}")
            (root / "readings-w4-r1.csv").write_text(HEADER)
            (root / "log-w4-r1.log").write_text("")
            (found,) = inputs.find_rounds([root])
            self.assertEqual((found.world, found.round), (4, 1))
            self.assertEqual(found.readings, root / "readings-w4-r1.csv")
            self.assertEqual(found.log, root / "log-w4-r1.log")

    def test_reading_units(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "readings-w1-r1.csv"
            path.write_text(HEADER + "1,Claude 1,5,JalebiStreet,0,0.0,5.0,1,Web,700000,700000,0,0,0,0\n")
            (reading,) = inputs.load_readings(path)
        self.assertAlmostEqual(reading.mb, 5.6)
        self.assertEqual((reading.src, reading.dst, reading.class_name), (1, 5, "Web"))


class RulesTest(unittest.TestCase):
    def test_rules_company_map(self):
        loaded = rules.load_rules(ROOT / "rules.json")
        trading = loaded.by_company["Jane Street"]
        self.assertEqual(trading.name, "Trading")
        self.assertEqual(trading.contract, 800)
        self.assertEqual(loaded.tier1_fee_per_mb, 1.5)
        self.assertEqual(loaded.score_clamp, (-100, 200))


if __name__ == "__main__":
    unittest.main()
