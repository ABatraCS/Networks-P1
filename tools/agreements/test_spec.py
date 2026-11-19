# Tests for loading agreement specs, template bodies and spec lints.
import json
import re
import tempfile
import unittest
from decimal import Decimal
from pathlib import Path

from tools.agreements import spec as spec_module

D = Decimal
TEAMS = ["JalebiStreet", "Rapid Otters", "Burst Lanterns", "bevo_baddies", "Extra Team"]
STATE = {
    "as_of": "T",
    "worlds": {"2": {"map": [{"as_id": 20 + i, "team": team} for i, team in enumerate(TEAMS)]
                    + [{"as_id": 99, "team": None, "ai": True}]}},
}
JOINT_SPEC = {
    "group": "shared_cache", "name": "w2_west_ixp7", "kind": "joint_bid", "world": 2,
    "doc": "Joint bid on the World 2 shared cache.",
    "parties": TEAMS[:4], "links": [], "cap": 0, "rounds": 3,
    "terms": [["bid", "shared_cache", 100]] + [[f"share_{i}", "cr", 25] for i in range(1, 5)],
    "reads": ["A joint bid of 100 cr on the shared cache: 25 each."],
}
TRANSIT_SPEC = {
    "group": "transit", "name": "w2_a_b", "kind": "transit", "world": 2,
    "doc": "Transit.", "parties": TEAMS[:2], "links": [[TEAMS[0], TEAMS[1], "transit"]],
    "cap": 60, "rounds": 2,
    "terms": [["price", "$/Mb", D("0.30")], ["min_on_time", "fraction", D("0.90")], ["refund", "$", D("10.00")]],
    "reads": ["Price 0.30 per Mb, min_on_time 0.90, refund 10.00."],
}


def dumps_keeping_decimals(raw):
    text = json.dumps(raw, default=lambda number: f"@@{number}@@")
    return re.sub(r'"@@(.*?)@@"', r"\1", text)


def make_spec(base, **changes):
    raw = {**base, **changes}
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "spec.json"
        path.write_text(dumps_keeping_decimals(raw))
        return spec_module.load(path)


def errors_of(findings):
    return [finding for finding in findings if finding.level == "error"]


def warnings_of(findings):
    return [finding for finding in findings if finding.level == "warning"]


class LoadTest(unittest.TestCase):
    def test_load_keeps_decimal_text_as_written(self):
        loaded = make_spec(TRANSIT_SPEC)
        self.assertEqual(loaded.terms[0], ("price", "$/Mb", Decimal("0.30")))
        self.assertEqual(str(loaded.terms[0][2]), "0.30")

    def test_load_keeps_integers_as_int(self):
        self.assertEqual(make_spec(JOINT_SPEC).terms[0], ("bid", "shared_cache", 100))

    def test_load_names_the_missing_field(self):
        raw = {key: value for key, value in TRANSIT_SPEC.items() if key != "rounds"}
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "spec.json"
            path.write_text(dumps_keeping_decimals(raw))
            with self.assertRaisesRegex(ValueError, "rounds"):
                spec_module.load(path)

    def test_load_rejects_unknown_kind(self):
        with self.assertRaisesRegex(ValueError, "bogus"):
            make_spec(TRANSIT_SPEC, kind="bogus")

    def test_template_body_has_no_doc_lines_and_has_settle(self):
        for kind in ["transit", "peering", "paid_peering", "backup_oneway", "joint_bid"]:
            body = spec_module.template_body(kind)
            self.assertIn("fn settle", body)
            self.assertNotIn("//!", body)
            self.assertNotIn("agreement_program!", body)

    def test_template_body_unknown_kind_raises(self):
        with self.assertRaisesRegex(ValueError, "bogus"):
            spec_module.template_body("bogus")

    def test_joint_bid_template_pays_nothing(self):
        self.assertNotIn("pay(", spec_module.template_body("joint_bid"))


class LintTest(unittest.TestCase):
    def test_rejects_five_parties(self):
        shares = [[f"share_{i}", "cr", 25] for i in range(1, 6)]
        spec = make_spec(JOINT_SPEC, parties=TEAMS, terms=[["bid", "shared_cache", 125]] + shares)
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("parties", errors[0].message)

    def test_rejects_seventeen_terms(self):
        extra = [[f"extra_{i}", "x", 1] for i in range(14)]
        spec = make_spec(TRANSIT_SPEC, terms=TRANSIT_SPEC["terms"] + extra)
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("17", errors[0].message)

    def test_rejects_nine_reads_lines(self):
        spec = make_spec(TRANSIT_SPEC, reads=TRANSIT_SPEC["reads"] + ["line"] * 8)
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("reads", errors[0].message)

    def test_rejects_world_5(self):
        errors = errors_of(spec_module.lint(make_spec(TRANSIT_SPEC, world=5), STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("world", errors[0].message)

    def test_rejects_ten_rounds(self):
        errors = errors_of(spec_module.lint(make_spec(TRANSIT_SPEC, rounds=10), STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("rounds", errors[0].message)

    def test_rejects_team_not_in_world_map(self):
        spec = make_spec(TRANSIT_SPEC, parties=["Rapid Otter", "JalebiStreet"],
                         links=[["Rapid Otter", "JalebiStreet", "transit"]])
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("Rapid Otters", errors[0].message)

    def test_team_case_difference_suggests_map_name(self):
        spec = make_spec(TRANSIT_SPEC, parties=["Bevo_Baddies", "JalebiStreet"],
                         links=[["Bevo_Baddies", "JalebiStreet", "transit"]])
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("bevo_baddies", errors[0].message)

    def test_rejects_template_term_missing_from_spec(self):
        terms = [term for term in TRANSIT_SPEC["terms"] if term[0] != "refund"]
        errors = errors_of(spec_module.lint(make_spec(TRANSIT_SPEC, terms=terms), STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("refund", errors[0].message)

    def test_backup_oneway_terms_come_from_prices_table(self):
        names = spec_module.template_term_names("backup_oneway")
        self.assertEqual(names, ["price_web", "price_video", "price_calls", "price_trading"])

    def test_rejects_link_to_unlisted_party(self):
        spec = make_spec(TRANSIT_SPEC, links=[[TEAMS[0], "Extra Team", "transit"]])
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("Extra Team", errors[0].message)

    def test_joint_bid_shares_must_match_parties(self):
        terms = [["bid", "shared_cache", 75]] + [[f"share_{i}", "cr", 25] for i in range(1, 3)]
        spec = make_spec(JOINT_SPEC, parties=TEAMS[:3], terms=terms)
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("share", errors[0].message)

    def test_joint_bid_shares_must_sum_to_bid(self):
        terms = [["bid", "shared_cache", 100]] + [[f"share_{i}", "cr", 25] for i in range(1, 4)]
        spec = make_spec(JOINT_SPEC, parties=TEAMS[:3], terms=terms)
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("sum", errors[0].message)

    def test_joint_bid_with_links_is_an_error(self):
        spec = make_spec(JOINT_SPEC, links=[[TEAMS[0], TEAMS[1], "peer"]])
        errors = errors_of(spec_module.lint(spec, STATE))
        self.assertEqual(len(errors), 1)
        self.assertIn("links", errors[0].message)

    def test_warns_when_term_value_not_in_reads(self):
        terms = [["price", "$/Mb", D("0.5")], ["min_on_time", "fraction", D("0.90")], ["refund", "$", D("10.00")]]
        findings = spec_module.lint(make_spec(TRANSIT_SPEC, terms=terms), STATE)
        self.assertEqual(errors_of(findings), [])
        self.assertEqual(len(warnings_of(findings)), 1)
        self.assertIn("price", warnings_of(findings)[0].message)

    def test_value_found_in_reads_in_written_or_normalized_form(self):
        terms = [["price", "$/Mb", D("0.50")], ["min_on_time", "fraction", D("0.90")], ["refund", "$", D("10.00")]]
        written = make_spec(TRANSIT_SPEC, terms=terms, reads=["price 0.50 on 0.90 and 10.00"])
        normalized = make_spec(TRANSIT_SPEC, terms=terms, reads=["price 0.5 on 0.9 and 10"])
        self.assertEqual(warnings_of(spec_module.lint(written, STATE)), [])
        self.assertEqual(warnings_of(spec_module.lint(normalized, STATE)), [])

    def test_accepts_the_w2_west_cache_spec(self):
        self.assertEqual(spec_module.lint(make_spec(JOINT_SPEC), STATE), [])

    def test_missing_state_skips_team_lint_with_warning(self):
        findings = spec_module.lint(make_spec(JOINT_SPEC), None)
        self.assertEqual(errors_of(findings), [])
        self.assertEqual(len(warnings_of(findings)), 1)
        self.assertIn("state", warnings_of(findings)[0].message)

    def test_state_without_world_map_skips_team_lint_with_warning(self):
        findings = spec_module.lint(make_spec(JOINT_SPEC, world=3), {"as_of": "T", "worlds": {}})
        self.assertEqual(errors_of(findings), [])
        self.assertEqual(len(warnings_of(findings)), 1)

    def test_skipped_team_lint_warning_names_the_world(self):
        findings = spec_module.lint(make_spec(JOINT_SPEC, world=3), {"as_of": "T", "worlds": {}})
        self.assertIn("world 3", findings[0].message)


if __name__ == "__main__":
    unittest.main()
