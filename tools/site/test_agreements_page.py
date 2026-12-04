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

    def test_page_still_renders_without_partner_exposure(self):
        out = self.render([signed(82, "GPT 1", "peer", [3, 4], 1)], ["GPT 1"])
        self.assertIn("covered", self.row(out["world"], "GPT 1", "1/0"))


if __name__ == "__main__":
    unittest.main()
