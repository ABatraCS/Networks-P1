import unittest
from decimal import Decimal
from pathlib import Path

from tools.agreements.render import cargo_toml, lib_rs, package_name
from tools.agreements.spec import Spec, template_body


def make_spec(**overrides) -> Spec:
    fields = dict(
        group="shared_cache", name="w2_west_ixp7", kind="joint_bid", world=2, doc="A joint bid.",
        parties=["A", "B"], links=[], cap=0, rounds=3,
        terms=[("bid", "shared_cache", 100), ("share_4", "cr", 25)], reads=["read one"],
    )
    return Spec(**{**fields, **overrides})


class CargoTomlTest(unittest.TestCase):
    def test_cargo_toml_starts_with_workspace_table(self):
        text = cargo_toml(make_spec(), Path("/r/examples/agreements/g/n"), Path("/r"))
        self.assertEqual(text.splitlines()[0], "[workspace]")
        self.assertIn('name = "shared_cache_w2_west_ixp7"', text)
        self.assertIn('crate-type = ["cdylib"]', text)
        self.assertIn('opt-level = "s"', text)

    def test_sdk_path_is_relative_to_crate(self):
        text = cargo_toml(make_spec(), Path("/r/examples/agreements/g/n"), Path("/r"))
        self.assertIn('path = "../../../../switch_program_sdk"', text)

    def test_package_name_normalises(self):
        self.assertEqual(package_name(make_spec(group="Shared-Cache", name="W2 West")), "shared_cache_w2_west")


class LibRsTest(unittest.TestCase):
    def test_lib_rs_has_macro_fields(self):
        text = lib_rs(make_spec())
        self.assertTrue(text.startswith("//! A joint bid.\n"))
        for expected in ("world: 2,", "links: [],", "cap: 0,", "rounds: 3,", '("share_4", "cr", 25),'):
            self.assertIn(expected, text)
        self.assertIn(template_body("joint_bid"), text)

    def test_multiline_doc_prefixes_every_line(self):
        text = lib_rs(make_spec(doc="first\n\nthird"))
        self.assertTrue(text.startswith("//! first\n//!\n//! third\n"))

    def test_reads_are_escaped(self):
        self.assertIn('"say \\"hi\\" \\\\ ok"', lib_rs(make_spec(reads=['say "hi" \\ ok'])))

    def test_names_and_link_kinds_are_escaped(self):
        text = lib_rs(make_spec(parties=['A"x', "B"], links=[('A"x', "B", 'tr"ansit')]))
        self.assertIn('parties: ["A\\"x", "B"],', text)
        self.assertIn('links: [("A\\"x", "B", "tr\\"ansit")],', text)

    def test_integer_valued_terms_drop_decimal_point(self):
        text = lib_rs(make_spec(terms=[("a", "cr", Decimal("25")), ("b", "cr", Decimal("25.0")), ("c", "cr", 7)]))
        for expected in ('("a", "cr", 25),', '("b", "cr", 25),', '("c", "cr", 7),'):
            self.assertIn(expected, text)

    def test_fractional_terms_keep_written_form(self):
        self.assertIn('("p", "usd_per_mb", 0.80),', lib_rs(make_spec(terms=[("p", "usd_per_mb", Decimal("0.80"))])))

    def test_one_term_and_read_per_line(self):
        text = lib_rs(make_spec(reads=["one", "two"]))
        self.assertIn('    terms: [\n        ("bid", "shared_cache", 100),\n        ("share_4", "cr", 25),\n    ],', text)
        self.assertIn('    reads: [\n        "one",\n        "two",\n    ],', text)


if __name__ == "__main__":
    unittest.main()
