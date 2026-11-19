# Tests for writing practice-world variants and running the kit simulator.
import subprocess
import tempfile
import unittest
from pathlib import Path

from tools.valuation import world_variant

ROOT = Path(__file__).resolve().parents[2]


def simulator_with_run_a4():
    for profile in ("release", "debug"):
        candidate = ROOT / "target" / profile / "competitive_net_sim"
        if candidate.exists() and "run-a4" in subprocess.run([str(candidate), "--help"], capture_output=True, text=True).stdout:
            return candidate
    return None


SIM = simulator_with_run_a4()
PROGRAM = ROOT / "submission/switch.wasm"
PRACTICE = ROOT / "worlds/practice/practice.toml"

PARTIES_BLOCK = '[[a4.agreement]]\nparties = [1, 3]\nlinks = [[1, 3, "peer"]]\n'
TWO_AS_BLOCK = '[[a4.agreement]]\na = 1\nb = 3\nkind = "peer"\n'


class AgreementPairsTest(unittest.TestCase):
    def test_agreement_pairs_reads_existing_blocks(self):
        self.assertEqual(world_variant.agreement_pairs("[a4]\n" + PARTIES_BLOCK), {frozenset({1, 3})})

    def test_agreement_pairs_reads_two_as_form(self):
        self.assertEqual(world_variant.agreement_pairs(TWO_AS_BLOCK), {frozenset({1, 3})})

    def test_agreement_pairs_keeps_all_parties_of_a_multi_party_table(self):
        text = "[[a4.agreement]]\nparties = [1, 2, 4]\n"
        self.assertEqual(world_variant.agreement_pairs(text), {frozenset({1, 2, 4})})

    def test_agreement_pairs_empty_without_agreements(self):
        self.assertEqual(world_variant.agreement_pairs(PRACTICE.read_text()), set())


class WithBlockTest(unittest.TestCase):
    def test_with_block_appends_block(self):
        result = world_variant.with_block("[a4]\n", PARTIES_BLOCK)
        self.assertEqual(world_variant.agreement_pairs(result), {frozenset({1, 3})})

    def test_with_block_refuses_existing_pair_naming_it(self):
        with self.assertRaises(ValueError) as caught:
            world_variant.with_block(TWO_AS_BLOCK, PARTIES_BLOCK)
        self.assertIn("1", str(caught.exception))
        self.assertIn("3", str(caught.exception))

    def test_with_block_allows_a_different_pair(self):
        world_variant.with_block(TWO_AS_BLOCK, "[[a4.agreement]]\nparties = [1, 2]\n")


class WriteVariantTest(unittest.TestCase):
    def test_write_variant_overwrites(self):
        with tempfile.TemporaryDirectory() as tmp:
            world = Path(tmp) / "my world.toml"
            world_variant.write_variant(world, "first\nfirst\n", "x")
            path = world_variant.write_variant(world, "second\n", "x")
            self.assertEqual(path, Path(tmp) / ".sweep-x.toml")
            self.assertEqual(path.read_text(), "second\n")


class UtilitiesTest(unittest.TestCase):
    def test_utilities_from_statement_list(self):
        statements = [{"as_id": 3, "utility": 12.5}, {"as_id": 5, "utility": -1}]
        self.assertEqual(world_variant.utilities(statements), {3: 12.5, 5: -1})


class RunTest(unittest.TestCase):
    @unittest.skipUnless(SIM, "no simulator build with run-a4 (needs the wasm feature)")
    def test_run_practice_world(self):
        result = world_variant.run(PRACTICE, program=PROGRAM, seat=1, failures=None, load_scale=1.0, sim=SIM)
        self.assertIn(1, result)

    def test_run_error_carries_stderr(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(world_variant.RunError) as caught:
                world_variant.run(Path(tmp) / "missing.toml", program=PROGRAM, seat=1, failures=None, load_scale=1.0, sim=SIM or Path("missing-sim"))
            self.assertTrue(str(caught.exception))


if __name__ == "__main__":
    unittest.main()
