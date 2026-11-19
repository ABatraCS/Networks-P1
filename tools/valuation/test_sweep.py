# Tests for sweeping an agreement across failure scenarios and load.
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from tools.valuation import sweep
from tools.valuation.world_variant import RunError

BLOCK = '[[a4.agreement]]\nparties = [3, 5]\nprogram = "x.wasm"\n'


def fake_runner(table, calls=None):
    """table maps (variant, failure, load) to utilities, or to an exception to raise."""
    def runner(world, *, program, seat, failures, load_scale, sim):
        variant = "with" if world.name.startswith(".sweep-") else "without"
        key = (variant, "none" if failures is None else failures.stem, load_scale)
        if calls is not None:
            calls.append((world, key))
        result = table(key) if callable(table) else table[key]
        if isinstance(result, BaseException):
            raise result
        return result
    return runner


class SweepTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.directory = Path(self.tmp.name) / "my world"
        self.directory.mkdir()
        self.world = self.directory / "world.toml"
        self.world.write_text("[a4]\n")

    def run_sweep(self, table, seat=3, partner=5, calls=None, world=None):
        return sweep.sweep(world or self.world, BLOCK, program=Path("p.wasm"), seat=seat, partner=partner, sim=Path("sim"), runner=fake_runner(table, calls))

    def test_delta_is_with_minus_without(self):
        def table(key):
            return {3: 130, 5: 40} if key[0] == "with" else {3: 100, 5: 50}
        outcomes = self.run_sweep(table)
        self.assertEqual(len(outcomes), 6)
        self.assertEqual((outcomes[0].ours, outcomes[0].partner), (30.0, -10.0))

    def test_failed_run_isolated(self):
        def table(key):
            if key == ("with", "storm", 2.0):
                return RunError("boom")
            return {3: 1.0, 5: 1.0}
        outcomes = self.run_sweep(table)
        self.assertEqual([o.error for o in outcomes], [None] * 5 + ["boom"])
        self.assertIsNone(outcomes[-1].ours)

    def test_bad_json_isolated(self):
        import json
        def table(key):
            return json.JSONDecodeError("Expecting value", "", 0) if key == ("without", "none", 1.0) else {3: 1, 5: 1}
        outcomes = self.run_sweep(table)
        self.assertIn("Expecting value", outcomes[0].error)
        self.assertIsNone(outcomes[1].error)

    def test_variants_deleted_after_error(self):
        with self.assertRaises(KeyboardInterrupt):
            self.run_sweep(lambda key: KeyboardInterrupt())
        self.assertEqual(list(self.directory.glob(".sweep-*.toml")), [])

    def test_variants_deleted_after_success_and_land_beside_world_with_spaces(self):
        calls = []
        self.run_sweep(lambda key: {3: 1, 5: 1}, calls=calls)
        with_runs = [world for world, key in calls if key[0] == "with"]
        self.assertTrue(with_runs and all(w.parent == self.directory for w in with_runs))
        self.assertEqual(list(self.directory.glob(".sweep-*.toml")), [])

    def test_leftover_variant_is_overwritten_not_appended(self):
        seen = []
        def runner(world, *, program, seat, failures, load_scale, sim):
            if world.name.startswith(".sweep-"):
                seen.append(world.read_text())
            return {3: 1, 5: 1}
        for leftover in self.directory.glob(".sweep-*.toml"):
            leftover.unlink()
        (self.directory / ".sweep-agreement.toml").write_text("STALE\n")
        sweep.sweep(self.world, BLOCK, program=Path("p.wasm"), seat=3, partner=5, sim=Path("sim"), runner=runner)
        self.assertTrue(seen and all("STALE" not in text and text.count("[[a4.agreement]]") == 1 for text in seen))

    def test_missing_seat_named(self):
        outcomes = self.run_sweep(lambda key: {5: 1}, seat=3)
        self.assertTrue(all("AS 3" in o.error and str(self.world) in o.error for o in outcomes))

    def test_missing_partner_named(self):
        outcomes = self.run_sweep(lambda key: {3: 1}, partner=5)
        self.assertIn("AS 5", outcomes[0].error)

    def test_existing_agreement_refused_before_any_run(self):
        self.world.write_text('[a4]\n[[a4.agreement]]\na = 5\nb = 3\nprogram = "y.wasm"\n')
        calls = []
        with self.assertRaisesRegex(ValueError, r"\[3, 5\]"):
            self.run_sweep(lambda key: {3: 1, 5: 1}, calls=calls)
        self.assertEqual(calls, [])

    def test_table_has_stand_in_warning_and_six_rows(self):
        outcomes = self.run_sweep(lambda key: {3: 1.0, 5: 2.0})
        text = sweep.render(outcomes, self.world, 3, 5)
        lines = text.splitlines()
        self.assertEqual(lines[0], f"practice world {self.world}: AS ids are stand-ins, not game seats")
        self.assertEqual(sum(line.startswith(("none", "landslide", "storm")) for line in lines), 6)
        self.assertIn("mean", lines[-1])

    def test_render_shows_run_failed_row_and_two_decimals(self):
        outcomes = self.run_sweep(lambda key: RunError("boom") if key[1:] == ("storm", 2.0) else {3: 1.0, 5: 2.0} if key[0] == "without" else {3: 1.5, 5: 1.0})
        text = sweep.render(outcomes, self.world, 3, 5)
        self.assertIn("run failed: boom", text)
        self.assertIn("+0.50", text)
        self.assertIn("-1.00", text)


class MainTest(unittest.TestCase):
    def test_exit_one_when_a_scenario_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            world = Path(tmp) / "w.toml"
            world.write_text("[a4]\n")
            fake = lambda *a, **k: BLOCK
            runner = fake_runner(lambda key: RunError("boom") if key == ("with", "none", 1.0) else {3: 1, 5: 1})
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = sweep.main(["--wasm", "d.wasm", "--ids", "3,5", "--as", "3", "--partner", "5", "--world", str(world)], runner=runner, block_for=fake)
            self.assertEqual(code, 1)
            self.assertIn("run failed: boom", out.getvalue())

    def test_exit_one_naming_pair_when_world_already_has_agreement(self):
        with tempfile.TemporaryDirectory() as tmp:
            world = Path(tmp) / "w.toml"
            world.write_text('[a4]\n[[a4.agreement]]\na = 3\nb = 5\nprogram = "y.wasm"\n')
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                code = sweep.main(["--wasm", "d.wasm", "--ids", "3,5", "--as", "3", "--partner", "5", "--world", str(world)], runner=fake_runner({}), block_for=lambda *a, **k: BLOCK)
            self.assertEqual(code, 1)
            self.assertIn("[3, 5]", err.getvalue())


if __name__ == "__main__":
    unittest.main()
