# Partner exposure: the switch's export and cache-gate decisions per partner, from small fixture tables.
import json
import tempfile
import unittest
from pathlib import Path

from tools.site import partner_exposure as pe

ME = "JalebiStreet"

POLICY_RULES = """
pub const PAID_PROVIDERS: &[PaidProvider] = &[
    // a commented row is ignored: PaidProvider { our_as: 5, neighbour: 99, cost_micros: 1, local_only: true, never_resold: true },
    PaidProvider { our_as: 5, neighbour: 27, cost_micros: 800_000, local_only: false, never_resold: false },
    PaidProvider { our_as: 5, neighbour: 14, cost_micros: 850_000, local_only: true, never_resold: true },
    PaidProvider { our_as: 13, neighbour: 30, cost_micros: 800_000, local_only: false, never_resold: false },
];
pub const LAST_RESORT_PROVIDERS: &[(u32, u32)] = &[
    (5, 14),
];
const W1_SECTOR_0: &[u32] = &[1, 2];
pub const PEER_SWAP_EXPORTS: &[PeerSwapExport] = &[
    PeerSwapExport { our_as: 5, to: &[10], dests: W1_SECTOR_0 },
];
"""

CACHE_ACCESS_RS = """
pub const OUR_AS: [(u32, u32); 4] = [(1, 5), (2, 29), (3, 13), (4, 13)];
pub const PARTNERS: &[(u32, u32, &str)] = &[
    (1, 3, "Cachey"),
    (1, 6, "Buyer"),
    (1, 2, "Swapper"),
];
"""

README = """| World | Team | AS | Where | File | Kind | Price | Cap | Flags |
|---|---|---|---|---|---|---|---|---|
| 1 | Buyer | 6 | sector-mate | `w1/w1_buyer_near_transit.wasm` | transit | $0.50/Mb | $250 | |
| 1 | Buyer | 6 | sector-mate | `w1/w1_buyer_full_transit.wasm` | transit | $0.80/Mb | $400 | |
| 1 | Cachey | 3 | adjacent | `w1/w1_cachey_cache_access.wasm` | cache access | $0.75/Mb up to 120 Mb | $90 | |
| 1 | Plain | 4 | adjacent | `w1/w1_plain_near_transit.wasm` | transit | $0.50/Mb | $250 | |
| 4 | Twin | 10 | adjacent | `w4/w4_twin_near_transit.wasm` | transit | $0.50/Mb | $250 | |
"""


def seat(as_id, team):
    return {"as_id": as_id, "team": team, "sector": 0, "slot": 0}


def file(fid, world, other, link, name="x.wasm", rounds=(5, 5), price=None, status="signed"):
    return {"id": fid, "world": world, "status": status, "file": name, "sha256": "",
            "parties": [{"team": ME, "signed": True}, {"team": other, "signed": status == "signed"}],
            "parties_as_written": [ME, other], "links": [link], "in_force": list(rounds), "renewal_declined_by": None,
            "terms": [["price", "$/Mb", "", price]] if price else []}


def state(files, world1=None, world4=None):
    w1 = world1 or [seat(2, "Swapper"), seat(3, "Cachey"), seat(4, "Plain"), seat(5, ME), seat(6, "Buyer"),
                    seat(10, "PeerTen"), seat(14, "LocalProv"), seat(27, "PaidProv")]
    return {"team": ME, "as_of": "2026-12-01T03:39:36Z", "next_round": {"n": 5, "cutoff": "2026-12-01T04:00:00Z"},
            "agreements": [], "agreement_files": files,
            "worlds": {"1": {"seat": seat(5, ME), "map": w1},
                       "3": {"seat": seat(13, ME), "map": [seat(13, ME), seat(10, "ThreeTen")]},
                       "4": {"seat": seat(13, ME), "map": world4 or [seat(13, ME), seat(10, "Twin"), seat(30, "Lords")]}}}


class PartnerExposureTest(unittest.TestCase):
    def tables(self, signed="", cache=""):
        tmp = Path(tempfile.mkdtemp())
        (tmp / "src").mkdir()
        (tmp / "src/policy_rules.rs").write_text(POLICY_RULES)
        (tmp / "src/cache_access.rs").write_text(CACHE_ACCESS_RS)
        (tmp / "signed.txt").write_text(signed)
        (tmp / "cache_access.txt").write_text(cache)
        (tmp / "submission/sell").mkdir(parents=True)
        (tmp / "submission/sell/README.md").write_text(README)
        return pe.read_tables(tmp, tmp)

    def rows(self, files, signed="", cache="", world=1, **kw):
        r = pe.report(state(files, **kw), self.tables(signed, cache))
        return {p["team"]: p for p in r["worlds"][str(world)]["partners"]}

    def group(self, row, key):
        return {x["team"]: x["announced"] for x in row["export"]["groups"].get(key, [])}

    BASE = [file(1, 1, "PaidProv", [ME, "PaidProv", "transit"], price=800000),
            file(2, 1, "LocalProv", [ME, "LocalProv", "transit"], price=850000),
            file(3, 1, "PeerTen", [ME, "PeerTen", "peer"]),
            file(4, 1, "Swapper", ["Swapper", ME, "peer"])]

    def test_reads_switch_tables_and_skips_comments(self):
        t = self.tables("w1_buyer_near_transit\n", "w1 Cachey block # #9\n")
        self.assertEqual(set(t["providers"]), {(5, 27), (5, 14), (13, 30)})
        self.assertEqual(t["swaps"], [{"our_as": 5, "to": [10], "dests": [1, 2]}])
        self.assertEqual(t["signed"][(5, 6)]["price"], 500000)
        self.assertEqual(t["cache"][(1, "Cachey")]["word"], "block")
        self.assertEqual(t["partners"][(1, 6)], "Buyer")

    def test_stacked_peer_and_transit_listed_buyer_gets_resellable_routes(self):
        files = self.BASE + [file(5, 1, "Buyer", ["Buyer", ME, "transit"], "w1_buyer_full_transit.wasm", price=800000),
                             file(6, 1, "Buyer", ["Buyer", ME, "peer"], rounds=(3, 5))]
        row = self.rows(files, signed="w1_buyer_full_transit\n")["Buyer"]
        self.assertEqual(row["label"], "peer")
        self.assertTrue(row["buyer"])
        self.assertEqual(self.group(row, "provider"), {"PaidProv": True, "LocalProv": False})
        self.assertEqual(self.group(row, "peer"), {"PeerTen": True, "Swapper": True})
        self.assertEqual(row["warnings"], [])
        self.assertEqual(row["cache"]["access"], "allow")
        self.assertIn("#5 full transit", row["cache"]["reason"])

    def test_buyer_below_cost_does_not_get_paid_provider(self):
        files = self.BASE + [file(5, 1, "Buyer", ["Buyer", ME, "transit"], "w1_buyer_near_transit.wasm", price=500000)]
        row = self.rows(files, signed="w1_buyer_near_transit\n")["Buyer"]
        self.assertEqual(row["label"], "customer")
        self.assertFalse(self.group(row, "provider")["PaidProv"])
        self.assertIn("< cost $0.80", row["export"]["groups"]["provider"][0]["why"]
                      if row["export"]["groups"]["provider"][0]["team"] == "PaidProv"
                      else row["export"]["groups"]["provider"][1]["why"])

    def test_transit_buyer_labelled_peer_but_not_listed_is_flagged(self):
        files = self.BASE + [file(5, 1, "Buyer", ["Buyer", ME, "transit"], "w1_buyer_near_transit.wasm", price=500000),
                             file(6, 1, "Buyer", ["Buyer", ME, "peer"], rounds=(3, 5))]
        row = self.rows(files)["Buyer"]
        self.assertFalse(row["buyer"])
        self.assertEqual(self.group(row, "peer"), {"PeerTen": False, "Swapper": False})
        self.assertTrue(any("labelled peer and is not in signed.txt" in w for w in row["warnings"]))

    def test_unlisted_customer_gets_providers_without_price_test(self):
        files = self.BASE + [file(5, 1, "Plain", ["Plain", ME, "transit"], "w1_plain_near_transit.wasm", price=500000)]
        row = self.rows(files)["Plain"]
        self.assertEqual(self.group(row, "provider"), {"PaidProv": True, "LocalProv": False})
        self.assertTrue(any("no price test" in w and "PaidProv" in w for w in row["warnings"]))

    def test_local_only_provider_hears_only_our_blocks(self):
        row = self.rows(self.BASE)["LocalProv"]
        self.assertTrue(row["export"]["own"])
        self.assertFalse(any(x["announced"] for g in row["export"]["groups"].values() for x in g))

    def test_peer_swap_and_listed_without_signed_transit(self):
        rows = self.rows(self.BASE, signed="w1_buyer_near_transit\n")
        self.assertTrue(self.group(rows["PeerTen"], "peer")["Swapper"])
        self.assertTrue(any("no signed transit sale" in w for w in rows["Buyer"]["warnings"]))

    def test_cache_conflicts(self):
        files = self.BASE + [file(7, 1, "Cachey", ["Cachey", ME, "peer"], "w1_cachey_cache_access.wasm", price=750000)]
        rows = self.rows(files, cache="w1 Cachey block\nw1 Buyer allow\n")
        self.assertEqual(rows["Cachey"]["cache"]["access"], "block")
        self.assertTrue(any("cache blocked but holds #7 cache access" in w for w in rows["Cachey"]["warnings"]))
        self.assertEqual(rows["Cachey"]["agreements"][0]["type"], "cache access")
        self.assertTrue(any("cache allowed but holds no signed" in w for w in rows["Buyer"]["warnings"]))
        self.assertIn("default allow", rows["Swapper"]["cache"]["reason"])
        self.assertEqual(rows["PeerTen"]["cache"]["access"], "n/a")

    def test_cache_and_transit_both_signed_pays_twice(self):
        files = self.BASE + [file(7, 1, "Cachey", ["Cachey", ME, "peer"], "w1_cachey_cache_access.wasm"),
                             file(8, 1, "Cachey", ["Cachey", ME, "transit"], price=500000)]
        row = self.rows(files)["Cachey"]
        self.assertTrue(any("pays twice" in w for w in row["warnings"]))

    def test_shared_seat_world4_buyer_and_pending_provider(self):
        files = [file(9, 4, "Twin", ["Twin", ME, "transit"], "w4_twin_near_transit.wasm", price=500000),
                 file(10, 4, "Twin", ["Twin", ME, "peer"], rounds=(3, 5)),
                 file(11, 3, "ThreeTen", [ME, "ThreeTen", "peer"], rounds=(3, 5)),
                 file(12, 4, "Lords", [ME, "Lords", "transit"], status="open", rounds=(5, 5)),
                 file(13, 4, "Lords", [ME, "Lords", "peer"], rounds=(4, 4))]
        rows = self.rows(files, world=4)
        self.assertTrue(any("World 3 AS10 is ThreeTen" in w for w in rows["Twin"]["warnings"]))
        self.assertEqual(rows["Lords"]["agreements"][0]["status"], "pending")
        self.assertTrue(any("PAID_PROVIDERS has a row for AS30" in w for w in rows["Lords"]["warnings"]))
        # The W4 buyer line fires for W3's AS10 too.
        three = self.rows(files, signed="w4_twin_near_transit\nshared-seat-ok w4_twin_near_transit\n", world=3)
        self.assertTrue(three["ThreeTen"]["buyer"])
        self.assertTrue(any("is for World 4" in w for w in three["ThreeTen"]["warnings"]))

    def test_build_reads_state_from_roots(self):
        tmp = Path(tempfile.mkdtemp())
        with self.assertRaises(ValueError):
            pe.build([tmp])
        (tmp / "state.json").write_text(json.dumps(state(self.BASE)))
        out = pe.build([tmp])
        self.assertIn("1", out["worlds"])


if __name__ == "__main__":
    unittest.main()
