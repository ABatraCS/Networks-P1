"""Checks for scripts/netflix-burst-diff.py: reading practice-check's table
and comparing a pair's answers with C19's."""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location('diff', Path(__file__).with_name('netflix-burst-diff.py'))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)

TABLE = """practice-check  switch.wasm + detect.wasm  on egg 37, Repeated TCP bursts (Customer)

 run  load   egg   said
   1  1.00   yes   yes    ok
  90  1.50   no    yes    WRONG
 108  1.50   no    none   WRONG

2 of 3 right.  The server would show no card for this claim: one wrong answer loses the egg.
"""


class NetflixBurstDiffTests(unittest.TestCase):
    def test_reads_every_row_of_the_table(self):
        self.assertEqual(diff.said(TABLE), {1: 'yes', 90: 'yes', 108: 'none'})

    def test_differing_exactly_on_the_closing_runs_passes(self):
        old, new = {1: 'yes', 2: 'yes', 3: 'no'}, {1: 'yes', 2: 'no', 3: 'no'}
        self.assertEqual(diff.problems(old, new, {2: 'H1'}), [])

    def test_a_difference_on_an_untagged_run_fails(self):
        old, new = {1: 'yes', 2: 'yes'}, {1: 'no', 2: 'no'}
        self.assertEqual(diff.problems(old, new, {2: 'H1'}), ['run 1: C19 yes, new no, closes nothing'])

    def test_a_closing_run_where_c19_already_says_no_fails(self):
        old, new = {1: 'no'}, {1: 'no'}
        self.assertEqual(diff.problems(old, new, {1: 'H2'}), ['run 1: C19 no, new no, closes H2'])

    def test_a_closing_run_the_new_pair_turns_to_yes_fails(self):
        old, new = {1: 'no'}, {1: 'yes'}
        self.assertEqual(diff.problems(old, new, {1: 'H2'}), ['run 1: C19 no, new yes, closes H2'])

    def test_runs_missing_from_either_table_fail(self):
        self.assertEqual(diff.problems({1: 'yes'}, {}, {}), ['run 1: C19 yes, new missing, closes nothing'])


if __name__ == '__main__':
    unittest.main()
