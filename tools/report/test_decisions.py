import unittest
from pathlib import Path

from tools.report.decisions import agreement_ids, parse

FIXTURE = Path(__file__).parent / "fixtures" / "round-decisions-sample.md"


def table_by_heading(round_log, heading):
    return next(table for table in round_log.tables if table.heading == heading)


class ParseFixtureTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rounds = parse(FIXTURE.read_text())

    def test_rounds_keyed_by_number(self):
        self.assertEqual(set(self.rounds), {3, 4})
        self.assertIn("2026-11-20T04:00Z", self.rounds[4].title)

    def test_tables_keep_subsection_heading(self):
        round_three = self.rounds[3]
        self.assertEqual([t.heading for t in round_three.tables], ["Agreements", "Switch"])
        self.assertEqual(
            table_by_heading(round_three, "Agreements").columns,
            ["World", "Decision", "Why", "Where", "Status", "Revisit"],
        )
        self.assertEqual(table_by_heading(round_three, "Switch").columns[0], "Decision")

    def test_rows_are_dicts_keyed_by_column(self):
        rows = table_by_heading(self.rounds[3], "Agreements").rows
        self.assertEqual(len(rows), 13)
        self.assertEqual(rows[2]["Where"], "#711")

    def test_bullets_become_notes_with_wrapped_lines_joined(self):
        notes = self.rounds[3].notes
        self.assertEqual(len(notes), 2)
        self.assertTrue(notes[0].startswith("Don't add a peering file on top of transit"))
        self.assertNotIn("\n", notes[0])
        self.assertIn("(free allowance, paid-peering shape, or a lower price).", notes[0])

    def test_text_before_first_round_heading_is_ignored(self):
        self.assertEqual(len(parse("- stray\n\n" + FIXTURE.read_text())), 2)


class ParseEdgeCaseTest(unittest.TestCase):
    ROUND = "## Round 5 (cutoff x)\n\n"

    def test_pipes_inside_backticks_do_not_split(self):
        text = self.ROUND + "### T\n\n| A | B |\n|---|---|\n| `a|b` | c |\n"
        row = parse(text)[5].tables[0].rows[0]
        self.assertEqual(row, {"A": "`a|b`", "B": "c"})

    def test_pipes_inside_markdown_links_do_not_split(self):
        text = self.ROUND + "| A | B |\n|---|---|\n| [x|y](http://h/a|b) | c |\n"
        self.assertEqual(parse(text)[5].tables[0].rows[0]["A"], "[x|y](http://h/a|b)")

    def test_table_under_round_heading_gets_empty_heading(self):
        text = self.ROUND + "| A |\n|---|\n| 1 |\n"
        self.assertEqual(parse(text)[5].tables[0].heading, "")

    def test_row_with_wrong_cell_count_names_the_line(self):
        text = self.ROUND + "| A | B |\n|---|---|\n| 1 |\n"
        with self.assertRaisesRegex(ValueError, "line 5"):
            parse(text)


class AgreementIdsTest(unittest.TestCase):
    def test_id_range_expands(self):
        self.assertEqual(agreement_ids("#804–#812"), list(range(804, 813)))
        self.assertEqual(len(agreement_ids("#804–#812")), 9)

    def test_plain_hyphen_range_expands(self):
        self.assertEqual(agreement_ids("#804-#806"), [804, 805, 806])

    def test_list_of_ids(self):
        self.assertEqual(agreement_ids("#806, #811"), [806, 811])
        self.assertEqual(agreement_ids("#710, #880"), [710, 880])

    def test_text_without_hash_ids_gives_nothing(self):
        self.assertEqual(agreement_ids("Rounds 3–4, W2-EXPORT-002"), [])

    def test_reversed_range_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "#812"):
            agreement_ids("#812–#804")


if __name__ == "__main__":
    unittest.main()
