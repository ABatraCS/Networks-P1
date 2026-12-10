# Agreements tab behaviour: run the page's script in Node on a small state and read the rendered rows.
import json
import re
import shutil
import subprocess
import unittest
from pathlib import Path

PAGE = Path(__file__).resolve().parent / "agreements.html"
ME = "JalebiStreet"

# A stub DOM just big enough for agreements.html; prints the text of every table row it rendered.
RUNNER = r'''
const fs = require('node:fs'), vm = require('node:vm');
const input = JSON.parse(fs.readFileSync(0, 'utf8')), gameState = input.state, exposureData = input.exposure;
class Element {
  constructor(tag) { this.tag = tag; this.children = []; this.attrs = {}; this.textContent = ''; }
  setAttribute(k, v) { this.attrs[k] = v; }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  get text() { return [this.textContent, ...this.children.map(c => c instanceof Element ? c.text : String(c))].join(' ').trim(); }
}
const nodes = { asof: new Element('div'), 'world-picker': new Element('div'), '#todo .body': new Element('div'), '#world .body': new Element('div') };
global.document = {
  createElement: tag => new Element(tag),
  getElementById: id => nodes[id],
  querySelector: q => nodes[q],
  querySelectorAll: () => [],
};
global.Node = Element;
global.fetch = async url => url.includes('partner-exposure')
  ? (exposureData ? { ok: true, json: async () => exposureData } : { ok: false, text: async () => 'no exposure' })
  : { ok: true, json: async () => gameState };
const html = fs.readFileSync(process.argv[1], 'utf8');
vm.runInThisContext(html.match(/<script>([\s\S]*)<\/script>/)[1]);
const rows = node => node instanceof Element ? [...(node.tag === 'tr' ? [node.text] : []), ...node.children.flatMap(rows)] : [];
setImmediate(() => console.log(JSON.stringify({ todo: rows(nodes['#todo .body']), world: rows(nodes['#world .body']) })));
'''


def signed(file_id, other, kind, in_force, rounds, declined=None, buyer=ME):
    seller = other if buyer == ME else ME
    return {"id": file_id, "world": 1, "status": "signed", "file": f"f{file_id}.wasm", "proposer": ME,
            "parties": [{"team": ME, "signed": True}, {"team": other, "signed": True}],
            "parties_as_written": [ME, other], "links": [[buyer, seller, kind]], "cap": 0, "rounds": rounds,
            "in_force": in_force, "renewal_declined_by": declined, "reads": [], "would_have_paid": []}


def state(files, teams):
    return {"team": ME, "as_of": "2026-11-30T20:35:21Z", "next_round": {"n": 5, "cutoff": "2026-12-01T04:00:00Z"},
            "agreements": [], "agreement_files": files,
            "worlds": {"1": {"seat": {"as_id": 5, "sector": 1, "slot": 0},
                             "neighbours": [{"as_id": 10 + i, "team": t, "sector": 1, "slot": i} for i, t in enumerate(teams)]}}}


@unittest.skipUnless(shutil.which("node"), "Node needed to run the page script")
class AgreementsPageTest(unittest.TestCase):
    def render(self, files, teams, exposure=None):
        result = subprocess.run(["node", "-e", RUNNER, str(PAGE)],
                                input=json.dumps({"state": state(files, teams), "exposure": exposure}),
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def row(self, rows, *needles):
        found = [r for r in rows if all(n in r for n in needles)]
        self.assertEqual(len(found), 1, f"{needles} in {rows}")
        return re.sub(r"\s+", " ", found[0])

    def test_file_whose_term_ends_last_round_renews_into_next_round(self):
        out = self.render([signed(82, "GPT 1", "peer", [3, 4], 1)], ["GPT 1"])
        neighbour = self.row(out["world"], "GPT 1", "1/0")
        self.assertIn("covered", neighbour)
        self.assertIn("file 82 peer, Rounds 3–4, renews into Round 5", neighbour)
        self.assertFalse([r for r in out["todo"] if "GPT 1" in r], "a renewing file is not 'no agreement'")

    def test_renewing_backup_is_listed_beside_a_peering_in_term(self):
        out = self.render([signed(639, "boneless", "peer", [3, 5], 3),
                           signed(714, "boneless", "backup", [3, 4], 1, buyer="boneless")], ["boneless"])
        neighbour = self.row(out["world"], "boneless", "1/0")
        self.assertIn("file 639 peer, Rounds 3–5", neighbour)
        self.assertIn("file 714 backup, Rounds 3–4, renews into Round 5", neighbour)

    def test_declined_renewal_does_not_cover_next_round(self):
        out = self.render([signed(1278, "Rapid Otters", "transit", [4, 4], 1, declined=ME)], ["Rapid Otters"])
        neighbour = self.row(out["world"], "Rapid Otters", "1/0")
        self.assertIn("none", neighbour)
        self.assertNotIn("1278", neighbour)

    def test_file_table_marks_the_renewal(self):
        out = self.render([signed(714, "boneless", "backup", [3, 4], 1, buyer="boneless"),
                           signed(1278, "Rapid Otters", "transit", [4, 4], 1, declined=ME)], ["boneless", "Rapid Otters"])
        self.assertIn("3–4, renews into Round 5", self.row(out["world"], "714", "signed"))
        self.assertIn("4–4, renewal declined", self.row(out["world"], "1278", "signed"))

    def test_partner_exposure_rows_show_routes_cache_and_warnings(self):
        exposure = {"as_of": "2026-11-30T20:35:21Z", "sources": "signed.txt", "worlds": {"1": {"our_as": 5, "partners": [
            {"as_id": 10, "team": "GPT 1", "label": "peer", "buyer": False, "granted": ["label peer from #82 peer"],
             "agreements": [{"id": 82, "role": "peer", "type": "peer", "status": "signed", "covers": "in term 3-5", "price": None},
                            {"id": 90, "role": "customer", "type": "near transit", "status": "signed", "covers": "in term 5-5", "price": "$0.50"}],
             "export": {"own": True, "tier1": False, "groups": {
                 "peer": [{"team": "boneless", "announced": False, "why": "usual rule: no peer routes to a peer"}],
                 "provider": [{"team": "RedBull", "announced": False, "why": "AS14 is local-only (PAID_PROVIDERS)"}]}},
             "cache": {"access": "block", "reason": "cache_access.txt \"w1 GPT 1 block\"; entitled by #90 near transit"},
             "warnings": ["buys transit from us (#90) but is labelled peer and is not in signed.txt"]}]}}}
        out = self.render([signed(82, "GPT 1", "peer", [3, 5], 3)], ["GPT 1"], exposure)
        row = self.row(out["world"], "GPT 1", "#82 peer")
        self.assertIn("#90 near transit (customer, $0.50)", row)
        self.assertIn("Peer routes: none (usual rule", row)
        self.assertIn("Provider routes: none (AS14 is local-only", row)
        self.assertIn("block", row)
        self.assertIn("labelled peer and is not in signed.txt", row)

    def test_refund_column_tiers_sells_and_buys(self):
        def priced(file_id, other, buyer, reads, terms):
            f = signed(file_id, other, "transit", [5, 5], 1, buyer=buyer)
            return {**f, "reads": reads, "terms": terms}
        price = ["price", "$/Mb", "0.80", 800000]
        files = [
            priced(1, "A", "A", ["A pays $0.80 for every Mb. No refund; link outages do not change the bill."], [price]),
            priced(2, "B", "B", ["B pays $0.50 per Mb that arrives on time. Late or lost traffic is free. No retainer, refund or minimum."],
                   [["price", "$/Mb on time", "0.50", 500000]]),
            priced(3, "C", "C", ["C pays $0.50 per Mb."], [price, ["min_on_time", "fraction", "0.90", 900000], ["refund", "$", "50.00", 50000000]]),
            priced(4, "D", ME, ["For every such Mb that arrived late or was lost, D pays the same price back (not Trading)."], [price]),
            priced(5, "E", ME, ["We pay $0.85 for every Mb that crosses. No fixed fee, no refund."], [price]),
        ]
        out = self.render(files, ["A", "B", "C", "D", "E"])
        self.assertIn("sell every Mb billed", self.row(out["world"], "1 signed A"))
        self.assertIn("sell late/lost free", self.row(out["world"], "2 signed B"))
        self.assertIn("sell refund $50.00 absolute per round if under 90% on time", self.row(out["world"], "3 signed C"))
        self.assertIn("buy refund per Mb", self.row(out["world"], "4 signed D"))
        self.assertIn("buy every Mb billed", self.row(out["world"], "5 signed E"))

    def render_checked(self, box_id, files, teams):
        # Tick one filter checkbox after the page loads, then read the rows.
        runner = RUNNER.replace("const nodes = {", f"const box = new Element('input'); box.checked = true;\nconst nodes = {{ '{box_id}': box,")
        runner = runner.replace("setImmediate(() => console.log(", "setImmediate(() => { box.onchange(); console.log(").replace(
            "world: rows(nodes['#world .body']) })));", "world: rows(nodes['#world .body']) })); });")
        result = subprocess.run(["node", "-e", runner, str(PAGE)], input=json.dumps({"state": state(files, teams), "exposure": None}),
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)["world"]

    def test_hide_free_peerings_checkbox(self):
        paid = {**signed(2, "B", "transit", [5, 5], 1, buyer="B"), "terms": [["price", "$/Mb", "0.80", 800000]]}
        world = self.render_checked("hide-free", [signed(1, "A", "peer", [5, 5], 1), paid], ["A", "B"])
        self.assertFalse([r for r in world if r.startswith("1 signed")], "the free peering is hidden")
        self.row(world, "2 signed B")

    def test_hide_lapsed_and_declined_checkbox(self):
        files = [{**signed(1, "A", "transit", [3, 3], 1), "status": "lapsed"},
                 {**signed(2, "A", "transit", [3, 3], 1), "status": "declined"},
                 {**signed(3, "A", "transit", [3, 3], 1), "status": "withdrawn"},
                 signed(4, "A", "transit", [5, 5], 1)]
        world = self.render_checked("hide-old", files, ["A"])
        self.assertFalse([r for r in world if re.match(r"[12] (lapsed|declined)", r)], world)
        self.row(world, "3 withdrawn")
        self.row(world, "4 signed")

    def render_side(self, side, st):
        # Click one buys/sells button after the page loads, then read the rows of both sections.
        runner = RUNNER.replace("const nodes = {", "const picker = new Element('div');\nconst nodes = { 'side-picker': picker,")
        runner = runner.replace("setImmediate(() => console.log(", (
            "setImmediate(() => { picker.children.find(b => b.attrs['data-side'] === %s).onclick(); console.log(" % json.dumps(side)))
        runner = runner.replace("world: rows(nodes['#world .body']) })));", "world: rows(nodes['#world .body']), "
                                "notes: [nodes['#todo .body'], nodes['#world .body']].map(n => n.text).join(' | ') })); });")
        result = subprocess.run(["node", "-e", runner, str(PAGE)], input=json.dumps({"state": st, "exposure": None}),
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        return json.loads(result.stdout)

    def side_state(self):
        price = [["price", "$/Mb", "0.50", 500000]]
        buy = {**signed(2105, "GPT 1", "transit", [5, 5], 1), "terms": price}
        # Written with our alias, as real files are ("JAL"), and we are the seller.
        sell = {**signed(1848, "Rapid Otters", "transit", [5, 5], 1), "parties_as_written": ["JAL", "Rapid Otters"],
                "links": [["Rapid Otters", "JAL", "transit"]], "terms": price}
        cache = {**signed(1653, "Bmobile", "peer", [5, 5], 1, buyer="Bmobile"), "terms": price}
        free = signed(82, "boneless", "peer", [5, 5], 1)
        # Lapsed and declined files come back with no links: direction unknown.
        unknown = {**signed(2107, "GPT 1", "transit", [4, 4], 1), "status": "declined", "links": None, "parties_as_written": None}
        waiting = {**signed(2200, "Rapid Otters", "transit", [5, 5], 1), "status": "open", "terms": price,
                   "parties": [{"team": "Rapid Otters", "signed": True}, {"team": ME, "signed": False}],
                   "parties_as_written": ["Rapid Otters", ME], "links": [["Rapid Otters", ME, "transit"]]}
        st = state([buy, sell, cache, free, unknown, waiting], ["GPT 1", "Rapid Otters", "Bmobile", "boneless", "Lucky Comets"])
        # Old form: a pays b (R2 statements: #432 a=us paid RedBull; #202 a=123455 paid us).
        st["agreements"] = [
            {"id": 432, "world": 1, "kind": "transit", "a": ME, "b": "Lucky Comets", "rounds": [5, 5], "declined": False, "terms": {"price": 0.8}, "max": 300},
            {"id": 202, "world": 1, "kind": "transit", "a": "boneless", "b": ME, "rounds": [5, 5], "declined": False, "terms": {"price": 0.5}, "max": 400},
            {"id": 613, "world": 1, "kind": "peer", "a": "Bmobile", "b": ME, "rounds": [5, 5], "declined": False, "terms": {"price": 0.25, "ratio": 1.25}, "max": 100},
        ]
        return st

    def ids(self, rows, *ids):
        return [i for i in ids if any(re.match(rf"{i} ", r) for r in rows)]

    def test_buys_filter_shows_only_what_we_pay_for(self):
        out = self.render_side("buy", self.side_state())
        self.assertEqual(self.ids(out["world"], 2105, 1848, 1653, 82, 2107, 432, 202, 613), [2105, 432])
        gpt = self.row(out["world"], "GPT 1", "1/0")
        self.assertIn("file 2105 transit", gpt)
        self.assertFalse([r for r in out["world"] if "boneless" in r and "1/3" in r], "a peer-only neighbour is hidden")
        # Status stays the neighbour's whole coverage: Lucky Comets is covered by old-form #432.
        self.assertIn("covered", self.row(out["world"], "Lucky Comets", "1/4"))
        self.assertFalse(out["todo"], "the open sell file is not a buy")
        self.assertIn("hidden by the buys filter", out["notes"])

    def test_sells_filter_includes_alias_sells_and_paid_cache_access(self):
        out = self.render_side("sell", self.side_state())
        self.assertEqual(self.ids(out["world"], 2105, 1848, 1653, 82, 2107, 432, 202, 613, 2200), [1848, 1653, 202, 2200])
        self.assertIn("waiting on us", self.row(out["todo"], "2200"))
        rapid = self.row(out["world"], "Rapid Otters", "1/1")
        self.assertIn("file 1848 transit", rapid)

    def test_peering_and_other_filters(self):
        st = self.side_state()
        peer = self.render_side("peer", st)
        self.assertEqual(self.ids(peer["world"], 2105, 1848, 1653, 82, 2107, 432, 202, 613), [82, 613])
        other = self.render_side("other", st)
        self.assertEqual(self.ids(other["world"], 2105, 1848, 1653, 82, 2107, 432, 202, 613), [2107])
        every = self.render_side("all", st)
        self.assertEqual(self.ids(every["world"], 2105, 1848, 1653, 82, 2107, 432, 202, 613, 2200), [2105, 1848, 1653, 82, 2107, 432, 202, 613, 2200])
        self.assertNotIn("hidden by", every["notes"])
        self.assertNotIn("null", every["notes"], "notes that are off leave no 'null' text")

    def test_page_still_renders_without_partner_exposure(self):
        out = self.render([signed(82, "GPT 1", "peer", [3, 4], 1)], ["GPT 1"])
        self.assertIn("covered", self.row(out["world"], "GPT 1", "1/0"))


if __name__ == "__main__":
    unittest.main()
