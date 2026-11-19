# Tests for per-world round figures and partner money rows.
import json
import tempfile
import unittest
from pathlib import Path

from tools.money import inputs, ledger, rules, round_diff

ROOT = Path(__file__).resolve().parents[2]
STATEMENT_W4_R3 = ROOT / "a4-notes/RoundLogs/r3/statement-w4-r3.json"
HEADER = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n"
BYTES_PER_MB = 1e6 / 8


def reading_row(src, dst, mb, team="Peer"):
    names = {13: "Us", 100: "Tier-1"}
    src_team, dst_team = (names.get(src, team), names.get(dst, team))
    size = int(mb * BYTES_PER_MB)
    return f"{src},{src_team},{dst},{dst_team},0,0.0,5.0,1,Web,{size},{size},0,0,0,0\n"


class RoundDiffTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.statement = json.loads((STATEMENT_W4_R3).read_text())

    def files(self, statement=None, reading_rows=None):
        directory = Path(self.tmp.name)
        path = directory / "statement-w4-r3.json"
        path.write_text(json.dumps(statement or self.statement))
        readings = None
        if reading_rows is not None:
            readings = directory / "readings-w4-r3.csv"
            readings.write_text(HEADER + "".join(reading_rows))
        return inputs.RoundFiles(4, 3, path, readings)

    def test_world_round_matches_statement(self):
        result = round_diff.world_round(self.files(), self.rules)
        self.assertEqual(result.utility, self.statement["utility"])
        self.assertEqual(result.tier1_fee, self.statement["tier1_fee"])
        self.assertAlmostEqual(result.settlements_in, sum(self.statement["paid_by"].values()))
        self.assertEqual(result.settlements_out, 0.0)
        self.assertEqual((result.world, result.round), (4, 3))

    def test_on_time_share_per_class(self):
        result = round_diff.world_round(self.files(), self.rules)
        self.assertAlmostEqual(result.on_time_share["Web"], 0.7086, delta=1e-4)

    def test_world_round_flags_reuse_summary_alerts(self):
        self.statement["program_failed"] = "trap"
        result = round_diff.world_round(self.files(), self.rules)
        self.assertEqual(result.flags, ["program_failed: trap"])

    def test_world_round_raises_when_statement_does_not_reconcile(self):
        self.statement["utility"] += 50
        with self.assertRaises(ledger.ReconcileError):
            round_diff.world_round(self.files(), self.rules)

    def test_partner_rows_join_money_and_meters(self):
        self.statement["paid_by"] = {"18": 79.88}
        rows = round_diff.partner_rows(
            self.files(self.statement, [reading_row(13, 18, 100.0), reading_row(18, 13, 60.0)]), self.rules)
        (row,) = rows
        self.assertEqual((row.as_id, row.team, row.received, row.paid), (18, "Peer", 79.88, 0.0))
        self.assertAlmostEqual(row.mb_out, 100.0)
        self.assertAlmostEqual(row.mb_in, 60.0)
        self.assertIsNone(row.review)

    def test_paid_partner_without_traffic_is_flagged(self):
        self.statement["paid_by"] = {}
        self.statement["paid_to"] = {"22": 10.0}
        rows = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 5.0)]), self.rules)
        row = next(row for row in rows if row.as_id == 22)
        self.assertEqual((row.as_id, row.team, row.mb_in, row.mb_out), (22, "?", 0.0, 0.0))
        self.assertIn("no metered traffic", row.review)

    def test_price_above_tier1_fee_is_flagged(self):
        self.statement["paid_by"] = {"18": 40.0}
        (row,) = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 10.0)]), self.rules)
        self.assertIn("4.00/Mb", row.review)

    def test_partner_in_both_directions_is_one_gross_row(self):
        self.statement["paid_by"] = {"18": 5.0}
        self.statement["paid_to"] = {"18": 3.0}
        rows = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 100.0)]), self.rules)
        (row,) = rows
        self.assertEqual((row.received, row.paid), (5.0, 3.0))

    def test_partner_named_tier1_is_still_a_partner(self):
        self.statement["paid_by"] = {}
        rows = round_diff.partner_rows(self.files(self.statement, [reading_row(13, 18, 10.0, team="Tier-1")]), self.rules)
        self.assertEqual([row.as_id for row in rows], [18])

    def test_tier1_is_not_a_partner(self):
        self.statement["paid_by"] = {}
        rows = round_diff.partner_rows(
            self.files(self.statement, [reading_row(13, 100, 50.0), reading_row(100, 13, 50.0)]), self.rules)
        self.assertEqual(rows, [])

    def test_missing_readings_returns_none(self):
        self.assertIsNone(round_diff.partner_rows(self.files(), self.rules))

    def test_r33_reason_is_none_for_cheap_traffic(self):
        row = round_diff.PartnerRow(4, 18, "Peer", 10.0, 0.0, 10.0, 10.0, None)
        self.assertIsNone(round_diff.r33_reason(row, self.rules))


class DiffReportTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = json.loads((STATEMENT_W4_R3).read_text())

    def write(self, world, round_n, utility_shift=0.0, reconciled=True, readings_rows=None, **overrides):
        statement = dict(self.base, **overrides)
        statement["value"] = self.base["value"] + utility_shift
        company = next(iter(self.base["companies"]))
        statement["companies"] = dict(self.base["companies"], **{company: self.base["companies"][company] + utility_shift})
        statement["utility"] = self.base["utility"] + utility_shift + (0 if reconciled else 5)
        directory = Path(self.tmp.name)
        (directory / f"statement-w{world}-r{round_n}.json").write_text(json.dumps(statement))
        if readings_rows is not None:
            (directory / f"readings-w{world}-r{round_n}.csv").write_text(HEADER + "".join(readings_rows))

    def diff(self, round_n):
        return round_diff.diff_round(round_n, [Path(self.tmp.name)], self.rules)

    def test_delta_against_previous_round(self):
        self.write(4, 2, utility_shift=-120.0)
        self.write(4, 3)
        (diff,) = self.diff(3)
        text = round_diff.render_world(diff)
        self.assertIn("| Δ | +120.00 | +120.00 |", text)

    def test_round_1_has_no_delta(self):
        self.write(4, 1)
        (diff,) = self.diff(1)
        self.assertIsNone(diff.before)
        self.assertIn("\n| Δ | — | — | — | — | — | — |", round_diff.render_world(diff))

    def test_missing_previous_world_round_has_no_delta(self):
        self.write(4, 3)
        self.write(2, 2)
        self.write(2, 3)
        diffs = {diff.now.world: diff for diff in self.diff(3)}
        self.assertIsNone(diffs[4].before)
        self.assertIsNotNone(diffs[2].before)

    def test_reconcile_error_isolated(self):
        self.write(4, 3, reconciled=False)
        self.write(2, 3)
        diffs = self.diff(3)
        bad = next(diff for diff in diffs if diff.error)
        self.assertIsNone(bad.now)
        text = round_diff.render(diffs, 3)
        self.assertIn("## World 2\n\n| ", text)
        self.assertIn("## World 4\n\n", text)
        self.assertIn(bad.error, text)

    def test_cli_exits_1_when_a_world_errors(self):
        self.write(4, 3, reconciled=False)
        out = Path(self.tmp.name) / "report.md"
        code = round_diff.main(["--round", "3", "--roots", self.tmp.name, "--rules", str(ROOT / "rules.json"), "--out", str(out)])
        self.assertEqual(code, 1)
        self.assertIn("## World 4", out.read_text())

    def test_cli_exits_0_when_all_worlds_render(self):
        self.write(4, 3)
        out = Path(self.tmp.name) / "report.md"
        code = round_diff.main(["--round", "3", "--roots", self.tmp.name, "--rules", str(ROOT / "rules.json"), "--out", str(out)])
        self.assertEqual(code, 0)

    def test_errored_previous_round_gives_no_delta(self):
        self.write(4, 2, reconciled=False)
        self.write(4, 3)
        (diff,) = self.diff(3)
        self.assertIsNone(diff.before)
        self.assertIsNone(diff.error)

    def write_raw(self, name, text):
        (Path(self.tmp.name) / name).write_text(text)

    def run_cli(self, round_n):
        out = Path(self.tmp.name) / "report.md"
        code = round_diff.main(["--round", str(round_n), "--roots", self.tmp.name, "--rules", str(ROOT / "rules.json"), "--out", str(out)])
        return code, out.read_text()

    def test_off_by_five_previous_round_is_reported_and_exits_1(self):
        self.write(4, 2, reconciled=False)
        self.write(4, 3)
        code, text = self.run_cli(3)
        self.assertEqual(code, 1)
        self.assertIn("previous round: W4 R2:", text)
        self.assertIn("| Δ | — | — |", text)

    def test_truncated_statement_in_earlier_round_leaves_other_worlds_rendering(self):
        self.write(4, 1)
        self.write_raw("statement-w2-r1.json", '{"utility": 1')
        for world in (2, 4):
            self.write(world, 3)
        code, text = self.run_cli(3)
        self.assertEqual(code, 1)
        self.assertIn("## World 2\n\n| ", text)
        self.assertIn("## World 4\n\n| ", text)
        self.assertIn("| 2 | — | 95.1 | 95.1 |", text)
        self.assertIn("statement-w2-r1.json", text)

    def test_truncated_readings_in_current_round_become_world_error(self):
        self.write(4, 3, readings_rows=["13,Us,18\n"])
        self.write(2, 3)
        code, text = self.run_cli(3)
        self.assertEqual(code, 1)
        (bad,) = [diff for diff in self.diff(3) if diff.error]
        self.assertIsNone(bad.now)
        self.assertIn("readings-w4-r3.csv", bad.error)
        self.assertIn("## World 2\n\n| ", text)

    def test_world_without_current_statement_says_so_and_keeps_season_row(self):
        self.write(4, 2)
        self.write(2, 2)
        self.write(2, 3)
        code, text = self.run_cli(3)
        self.assertEqual(code, 1)
        self.assertIn("## World 4\n\nerror: no statement for round 3\n", text)
        self.assertIn("| 4 | 95.1 | — | 95.1 |", text)

    def test_season_table_ends_with_grand_total(self):
        for world in (2, 4):
            self.write(world, 3)
        text = round_diff.render(self.diff(3), 3)
        self.assertIn("| total |  | 190.1 |", text)

    def test_partner_table_end_to_end(self):
        self.write(4, 3, paid_by={"19": 30}, paid_to={"19": 10},
                   readings_rows=[reading_row(13, 19, 50.0), reading_row(19, 13, 50.0)])
        path = Path(self.tmp.name) / "statement-w4-r3.json"
        statement = json.loads(path.read_text())
        statement["utility"] += 20.0 - (sum(self.base["paid_by"].values()) - sum(self.base["paid_to"].values()))
        path.write_text(json.dumps(statement))
        (diff,) = self.diff(3)
        (row,) = diff.partners
        self.assertEqual(row.as_id, 19)
        text = round_diff.render_world(diff)
        self.assertEqual(text.count("| 19 |"), 1)
        self.assertIn("| 19 | Peer | 30.00 | 10.00 | +20.00 |", text)

    def test_missing_readings_says_no_readings(self):
        self.write(4, 3)
        (diff,) = self.diff(3)
        self.assertIsNone(diff.partners)
        self.assertIn("no readings", round_diff.render_world(diff))

    def test_partner_in_both_directions_shows_net_and_gross(self):
        rows = [round_diff.PartnerRow(4, 19, "Peer", 30.0, 10.0, 0.0, 100.0, None)]
        line = round_diff.partner_table(rows)[2]
        self.assertEqual([cell.strip() for cell in line.strip("|").split("|")][:7],
                         ["19", "Peer", "30.00", "10.00", "+20.00", "0.0", "100.0"])
        self.assertIn("0.40", line)

    def test_review_flag_prints_r33_reason(self):
        rows = [round_diff.PartnerRow(4, 19, "Peer", 30.0, 0.0, 0.0, 0.0, "$30.00 with no metered traffic")]
        self.assertIn("review (R33): $30.00 with no metered traffic", round_diff.partner_table(rows)[2])

    def test_zero_mb_partner_shows_dash_price(self):
        rows = [round_diff.PartnerRow(4, 19, "Peer", 0.0, 0.0, 0.0, 0.0, None)]
        cells = [cell.strip() for cell in round_diff.partner_table(rows)[2].strip("|").split("|")]
        self.assertEqual(cells[7], "—")

    def test_on_time_class_missing_before_shows_dash_delta(self):
        now = round_diff.WorldRound(4, 3, 1, 1, 0, 0, 0, 50, {"Web": 0.8, "Video": 0.5}, [])
        before = round_diff.WorldRound(4, 2, 1, 1, 0, 0, 0, 50, {"Web": 0.7}, [])
        text = round_diff.render_world(round_diff.WorldDiff(now, before, None, None, 4))
        self.assertIn("| Web | 80.0% | +10.0 pp |", text)
        self.assertIn("| Video | 50.0% | — |", text)

    def test_season_table_sums_scores_over_rounds_found(self):
        self.write(4, 1)
        self.write(4, 3)
        diffs = self.diff(3)
        scores = {round_n: score for round_n, score in diffs[0].season.items()}
        text = round_diff.render(diffs, 3)
        total = scores[1] + scores[3]
        self.assertIn("| world | R1 | R3 | total |", text)
        self.assertIn(f"| 4 | {scores[1]:.1f} | {scores[3]:.1f} | {total:.1f} |", text)

    def test_season_table_leaves_errored_round_out_of_total(self):
        self.write(4, 1, reconciled=False)
        self.write(4, 3)
        self.write(2, 1)
        self.write(2, 3)
        text = round_diff.render(self.diff(3), 3)
        self.assertIn("| 4 | — | 95.1 | 95.1 |", text)
        self.assertIn("| 2 | 95.1 | 95.1 | 190.1 |", text)


if __name__ == "__main__":
    unittest.main()
