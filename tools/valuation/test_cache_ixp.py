# Tests for comparing a shared cache at the west and east IXPs.
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from tools.valuation import cache_ixp
from tools.valuation.world_variant import RunError

ROOT = Path(__file__).resolve().parents[2]
PRACTICE = ROOT / "worlds/practice/full.toml"
SIM = ROOT / "target/release/competitive_net_sim"
PROGRAM = ROOT / "submission/switch.wasm"


def fake_build_in(directory):
    def build(world, owner, side, partners):
        path = directory / f".sweep-cache-{side}.toml"
        path.write_text(f"{side}\n")
        return path
    return build


def recording_runner(utilities_by_variant, calls):
    def runner(world, *, program, seat, failures, load_scale, sim):
        calls.append((world.name, None if failures is None else failures.stem))
        return utilities_by_variant[world.name]
    return runner


class CompareTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.directory = Path(self.tmp.name)
        self.world = self.directory / "world.toml"
        self.world.write_text("")

    def compare(self, utilities_by_variant, calls, west=(2,), east=(2,), build=None):
        return cache_ixp.compare(
            self.world, owner=1, west_partners=list(west), east_partners=list(east),
            program=PROGRAM, sim=SIM,
            runner=recording_runner(utilities_by_variant, calls), build=build or fake_build_in(self.directory),
        )

    def test_baseline_west_east_per_failure(self):
        calls = []
        self.compare({"world.toml": {1: 1.0, 2: 1.0}, ".sweep-cache-west.toml": {1: 1.0, 2: 1.0}, ".sweep-cache-east.toml": {1: 1.0, 2: 1.0}}, calls)
        names = ["world.toml", ".sweep-cache-west.toml", ".sweep-cache-east.toml"]
        self.assertEqual(calls, [(name, failure) for failure in (None, "landslide", "storm") for name in names])

    def test_delta_vs_baseline_per_as(self):
        rows = self.compare({"world.toml": {1: 100.0, 2: 80.0}, ".sweep-cache-west.toml": {1: 120.0, 2: 95.0}, ".sweep-cache-east.toml": {1: 100.0, 2: 80.0}}, [])
        text = cache_ixp.render(rows, owner=1)
        self.assertIn("+20.00", text)
        self.assertIn("+15.00", text)

    def test_partner_not_served_marked(self):
        utilities = {1: 100.0, 5: 80.0}
        rows = self.compare({"world.toml": utilities, ".sweep-cache-west.toml": {1: 100.0, 5: 81.2}, ".sweep-cache-east.toml": utilities}, [], west=(), east=(5,))
        west_line = next(line for line in cache_ixp.render(rows, owner=1).splitlines() if " west " in line)
        self.assertIn("+1.20 not served", west_line)

    def test_failed_run_shown_and_others_continue(self):
        def runner(world, *, program, seat, failures, load_scale, sim):
            if world.name == ".sweep-cache-east.toml" and failures is None:
                raise RunError("boom")
            return {1: 1.0, 2: 1.0}
        rows = cache_ixp.compare(self.world, owner=1, west_partners=[2], east_partners=[2], program=PROGRAM, sim=SIM, runner=runner, build=fake_build_in(self.directory))
        text = cache_ixp.render(rows, owner=1)
        self.assertIn("run failed: boom", text)
        self.assertEqual(len([row for row in rows if row.error is None]), 8)

    def test_failed_baseline_marks_variants_no_baseline(self):
        def runner(world, *, program, seat, failures, load_scale, sim):
            if world.name == "world.toml" and failures is None:
                raise RunError("boom")
            return {1: 1.0, 2: 1.0}
        rows = cache_ixp.compare(self.world, owner=1, west_partners=[2], east_partners=[2], program=PROGRAM, sim=SIM, runner=runner, build=fake_build_in(self.directory))
        self.assertIn("no baseline", cache_ixp.render(rows, owner=1))

    def test_variants_cleaned_up(self):
        self.compare({"world.toml": {1: 1.0}, ".sweep-cache-west.toml": {1: 1.0}, ".sweep-cache-east.toml": {1: 1.0}}, [])
        self.assertEqual(sorted(path.name for path in self.directory.iterdir()), ["world.toml"])

    def test_variants_cleaned_up_when_runner_crashes(self):
        def runner(world, **_):
            raise KeyboardInterrupt
        with self.assertRaises(KeyboardInterrupt):
            cache_ixp.compare(self.world, owner=1, west_partners=[2], east_partners=[2], program=PROGRAM, sim=SIM, runner=runner, build=fake_build_in(self.directory))
        self.assertEqual(sorted(path.name for path in self.directory.iterdir()), ["world.toml"])


class MainTest(unittest.TestCase):
    def test_bad_partner_refused_before_any_run(self):
        calls = []
        def runner(*args, **kwargs):
            calls.append(args)
            return {}
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            code = cache_ixp.main(["--as", "1", "--west", "5", "--east", "", "--world", str(PRACTICE)], runner=runner)
        self.assertIn("partner AS 5", stderr.getvalue())
        self.assertEqual(code, 1)
        self.assertEqual(calls, [])
        self.assertEqual([path for path in PRACTICE.parent.glob(".sweep-*")], [])


if __name__ == "__main__":
    unittest.main()
