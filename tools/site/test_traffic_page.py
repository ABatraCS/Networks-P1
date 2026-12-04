# Structure tests for the Traffic tab page: local-only URLs, the API it reads, and error handling.
import re
import shutil
import subprocess
import unittest
from pathlib import Path

PAGE = Path(__file__).resolve().parent / "traffic.html"


class TrafficPageTest(unittest.TestCase):
    def test_page_uses_only_local_urls(self):
        self.assertIsNone(re.search(r"https?://", PAGE.read_text()))

    def test_page_reads_traffic_api(self):
        self.assertIn('fetch("/api/traffic")', PAGE.read_text())

    def test_error_shows_response_body(self):
        self.assertIn("await response.text()", PAGE.read_text())

    def test_page_has_controls_and_canvas(self):
        html = PAGE.read_text()
        for element_id in ("world", "round", "layer", "metric", "map", "reconcile", "income-kind", "company-scenario"):
            with self.subTest(element_id=element_id):
                self.assertRegex(html, rf'id="{element_id}"')

    @unittest.skipUnless(shutil.which("node"), "Node.js is needed for panel checks")
    def test_opportunity_and_ideal_panels_render_real_model(self):
        import json
        from tools.traffic.ideal import expected
        root = PAGE.parents[2]
        rules = json.loads((root / "rules.json").read_text())
        world = {"map": [{"as_id": n + 1, "sector": n // 4} for n in range(32)]}
        statement = {"homes": {"Web":80,"Video":100,"Calls":350},
                     "offered_mb": {"Web":100,"Video":200,"Calls":10},
                     "companies": {"Amazon":50,"Netflix":150,"Zoom":400,"Jane Street":200},
                     "q": {"Amazon":1,"Netflix":1,"Zoom":1,"Jane Street":.5}, "tier1_fee":123}
        model = expected(rules, world, 5, 10, statement)
        data = {"classes": rules["classes"], "rounds": [{"world":1,"round":2,"as_id":5,
                "ideal_expected": model, "statement":statement, "duration_s":10}]}
        script = re.search(r"<script>(.*?)</script>", PAGE.read_text(), re.S)[1].split("// ---- controls")[0]
        checks = r'''
const assert=require('node:assert/strict');
class Element {
 constructor(tag){this.tag=tag;this.children=[];this.textContent='';this.attrs={};}
 setAttribute(k,v){this.attrs[k]=v;}
 append(...children){this.children.push(...children);}
 replaceChildren(...children){this.children=children;}
 querySelector(){return this.header??=new Element('h2');}
}
const elements=new Map();
const element=id=>{if(!elements.has(id))elements.set(id,new Element('div'));return elements.get(id);};
global.document={createElement:tag=>new Element(tag),getElementById:element,querySelector:element};
const text=n=>typeof n==='object'?[n.textContent,...n.children.map(text)].join(' '):String(n);
state.world=1;state.round=2;state.layer='opportunity';state.metric='dollars';
renderPanel();
assert.ok(text(element('#income .body')).includes('Jane Street'));
assert.ok(text(element('#income .body')).includes('100.0%')); // Already-good Calls/Zoom stay identifiable.
assert.ok(text(element('#reconcile .body')).includes('$123'));
assert.ok(text(element('#notes .body')).includes('not forecasts or net profit'));
const total=mapTotals(entry());
assert.ok(Math.abs(total.dollars-entry().ideal_expected.opportunity.known_headroom)<1e-8);
state.layer='ideal';state.companyScenario='equal';renderPanel();
assert.ok(text(element('#income .body')).includes('Companies'));
assert.ok(text(element('#totals .body')).includes('$3620'));
state.companyScenario='ceiling';renderPanel();
assert.ok(text(element('#totals .body')).includes('$6020'));
state.companyScenario='fixed';renderPanel();
assert.ok(!text(element('#income .body')).includes('NaN'));
entry().replay={status:'ok',duration_s:10,scope:'own customers',source:'saved',mb_scale:.1,meter_difference_fraction:0,
 link:'51 to 52',crossing_mb:1,crossing_mbps:.1,directions_mb:{},outages:[],local_dropped_mb:{},during_outage_dropped_mb:{},during_outage_home_value:0,
 tiles:{7:{Web:{mb:10}}},income_allocation:{tiles:{7:{Web:{mb:10,home_dollars:80,company_dollars:50}}},
 allocated:{homes:{Web:80},companies:{Amazon:50}},unallocated:{homes:{Video:100,Calls:350},companies:{Netflix:150,Zoom:400,'Jane Street':200}},
 basis:'Actual statement income',limits:'Estimated attribution'}};
state.layer='replay';state.metric='dollars';renderPanel();
assert.ok(text(element('map-totals')).includes('Allocated actual income'));
assert.ok(text(element('#totals .body')).includes('$130 allocated on the map · $1200 unallocated'));
assert.ok(text(element('#reconcile .body')).includes('$1330 = allocated + unallocated'));
assert.ok(text(element('#notes .body')).includes('Estimated attribution'));

'''
        result = subprocess.run(["node", "-e", script+"\nstate.data="+json.dumps(data)+";\n"+checks], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)

    @unittest.skipUnless(shutil.which("node"), "Node.js is needed for control checks")
    def test_replay_dollars_control_stays_enabled(self):
        script = re.search(r"<script>(.*?)</script>", PAGE.read_text(), re.S)[1].split('$("world").addEventListener')[0]
        checks = r'''
const assert=require('node:assert/strict');
const nodes=new Map();
const control=id=>{if(!nodes.has(id))nodes.set(id,{options:['both','in','out'].map(value=>({value})),querySelector:()=>({})});return nodes.get(id);};
global.document={getElementById:control};
state.data={rounds:[]};state.layer='replay';state.metric='dollars';labelLayers();
assert.equal(state.metric,'dollars');assert.equal(control('metric').disabled,false);
assert.equal(control('income-kind').disabled,false);
state.layer='crossing';labelLayers();assert.equal(state.metric,'mb');assert.equal(control('metric').disabled,true);
'''
        result = subprocess.run(["node", "-e", script+checks], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)

    @unittest.skipUnless(shutil.which("node"), "Node.js is needed for chart calculation checks")
    def test_stacks_preserve_totals_and_statement_income(self):
        script = re.search(r"<script>(.*?)</script>", PAGE.read_text(), re.S)[1]
        # Evaluate the page's calculation functions without starting browser controls or fetching data.
        calculations = script.split("// ---- controls")[0]
        checks = r'''
const assert = require("node:assert/strict");
state.data = {classes: [
  {name: "Web", company: "Amazon", home_price_per_mb: 1},
  {name: "Video", company: "Netflix", home_price_per_mb: 1},
  {name: "Calls", company: "Zoom", home_price_per_mb: 35},
  {name: "Trading", company: "Jane Street", home_price_per_mb: 0},
]};
const cell = (mb, on) => ({mb, on_time_mb: on, late_mb: mb - on, lost_mb: 0});
const round = {
  layers: {in: {tiles: {7: {Web: cell(10, 8), Calls: cell(2, 1)}}},
           out: {tiles: {7: {Video: cell(5, 5), Trading: cell(3, 0)}}}},
  statement: {homes: {Web: 8, Video: 5, Calls: 35},
              companies: {Amazon: 50, Netflix: 150, Zoom: 400, "Jane Street": 300}},
  reconcile: ["Web", "Video", "Calls", "Trading"].map(name =>
    ({class: name, layers_mb: 10, statement_offered_mb: 5})),
};
const close = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a} != ${b}`);
for (const metric of ["dollars", "mb"]) {
  state.metric = metric;
  for (const layer of ["both", "in", "out"]) {
    state.layer = layer;
    for (const homeShare of [false, true]) {
      state.homeShare = homeShare;
      const tile = tileValues(round)["7"], segments = stackSegments(tile, tile.total);
      close(segments[0].z0, 0.08);
      close(segments.at(-1).z1, 9.08);
      segments.slice(1).forEach((s, i) => close(s.z0, segments[i].z1));
      close(segments.filter(s => !s.ghost).reduce((sum, s) => sum + s.z1 - s.z0, 0), tile.earned / tile.total * 9);
    }
  }
}
state.layer = "both"; state.homeShare = false; state.metric = "dollars";
let tile = tileValues(round)["7"];
assert.deepEqual(stackSegments(tile, tile.total).map(s => [s.name, s.ghost]),
  [["Web", false], ["Web", true], ["Video", false], ["Calls", false], ["Calls", true]]);
state.metric = "mb";
tile = tileValues(round)["7"];
assert.equal(stackSegments(tile, tile.total).at(-1).name, "Trading");
assert.deepEqual(stackSegments(undefined, 1), []);
const income = incomeGroups(round);
assert.deepEqual(income.map(g => g.total), [48, 900]);
assert.equal(income[0].segments[3].dollars, 0);
assert.equal(income[1].segments[3].dollars, 300); // real contract payment, despite Trading's zero home price
assert.equal(income[1].segments[3].label, "Jane Street");
const original = JSON.stringify(round.layers);
round.company_estimate = {tiles: {7: {Web: {mb: 15}, Calls: {mb: 7.5}}}};
state.layer = "company"; state.metric = "mb";
const estimate = tileValues(round)["7"];
assert.equal(estimate.total, 22.5);
assert.equal(estimate.estimated, true);
assert.equal(estimate.classes.Web.on_time_mb, undefined); // offered only; no invented outcome
const estimatedStack = stackSegments(estimate, estimate.total);
assert.ok(estimatedStack.every(s => s.estimated && !s.ghost));
close(estimatedStack.at(-1).z1, 9.08);
assert.equal(JSON.stringify(round.layers), original);
assert.deepEqual(incomeGroups(round).map(g => g.total), [48, 900]);
round.duration_s = 10;
state.layer = "both"; state.homeShare = false;
close(mapTotals(round).mb, 20); close(mapTotals(round).mbps, 2);
round.duration_s = null;
assert.equal(mapTotals(round).mbps, null);
state.layer = "replay";
assert.equal(mapTotals(round).mb, null); // Missing evidence is not zero.
round.replay = {status:"ok", duration_s:10, tiles:{7:{Web:{mb:8}}}, crossing_tiles:{7:{Web:{mb:4}}}};
state.homeShare = true; // Replay ignores the legacy scaling control.
close(mapTotals(round).mb,8); close(mapTotals(round).mbps,.8);
assert.equal(tileValues(round)[7].observed,true);
assert.equal(tileValues(round)[7].classes.Web.on_time_mb,undefined);
close(stackSegments(tileValues(round)[7],8).at(-1).z1,9.08);
state.layer = "crossing";
close(mapTotals(round).mb,4); close(mapTotals(round).mbps,.4);
round.replay.crossing_tiles = {};
close(mapTotals(round).mb,0); close(mapTotals(round).mbps,0); // Known zero remains zero.
round.replay.status = "error";
assert.equal(mapTotals(round).mb,null);
state.layer = "ideal";
assert.equal(mapTotals(round).mb,null);
round.ideal_expected={duration_s:10,income:{companies:{Amazon:50,"Jane Street":200}},
 company_scenarios:{equal:{Amazon:50,"Jane Street":200},fixed:{Amazon:70,"Jane Street":600}},
 tiles:{7:{Web:{mb:30,home_mb:15,company_weight:.25},Trading:{mb:10,home_mb:0,company_weight:1}}}};
state.metric="mb";
close(mapTotals(round).mb,40);close(mapTotals(round).mbps,4);
close(tileValues(round)[7].total,40);
state.metric="dollars";
const ideal=tileValues(round)[7];
close(ideal.total,227.5);close(mapTotals(round).dollars,227.5); // Home plus allocated company income.
state.incomeKind='homes';close(mapTotals(round).dollars,15);
state.incomeKind='companies';close(mapTotals(round).dollars,212.5);
state.incomeKind='both';state.companyScenario='fixed';close(mapTotals(round).dollars,632.5);
state.companyScenario='equal';
close(stackSegments(ideal,ideal.total).at(-1).z1,9.08);
assert.deepEqual(stackSegments(ideal,ideal.total).map(s=>s.name),['Web','Trading']);
assert.equal(ideal.ideal,true);
assert.deepEqual(incomeGroups(round).map(g=>g.total),[48,900]); // Measured income never mutated.
assert.equal(JSON.stringify(round.layers),original);
round.ideal_expected.opportunity={tiles:{7:{Web:{mb:30,home_dollars:4,company_dollars:3},Trading:{mb:10,home_dollars:0,company_dollars:30}},5:{Calls:{mb:7.5,home_dollars:0,company_dollars:0}}}};
state.layer='opportunity';state.metric='dollars';
close(tileValues(round)[7].total,37);close(tileValues(round)[5].total,0);
close(mapTotals(round).dollars,37);
close(stackSegments(tileValues(round)[7],37).at(-1).z1,9.08);
state.incomeKind='homes';close(tileValues(round)[7].total,4);
state.incomeKind='companies';close(tileValues(round)[7].total,33);
state.incomeKind='both';
assert.deepEqual(incomeGroups(round).map(g=>g.total),[48,900]);
assert.equal(JSON.stringify(round.layers),original);
state.layer="replay";round.replay.status="ok";state.metric="mb";
close(tileValues(round)[7].total,8); // Switching back restores replay values.
state.metric='dollars';assert.equal(mapTotals(round).dollars,null); // No fallback to a misleading home-price value.
round.replay.income_allocation={tiles:{7:{Web:{mb:8,home_dollars:6,company_dollars:10},Trading:{mb:2,home_dollars:0,company_dollars:90}}}};
close(tileValues(round)[7].total,106);close(mapTotals(round).dollars,106);
close(stackSegments(tileValues(round)[7],106).at(-1).z1,9.08);
assert.deepEqual(stackSegments(tileValues(round)[7],106).map(s=>s.name),['Web','Trading']);
state.incomeKind='homes';close(tileValues(round)[7].total,6);
state.incomeKind='companies';close(tileValues(round)[7].total,100);
state.incomeKind='both';state.metric='mb';close(tileValues(round)[7].total,8);
assert.deepEqual(incomeGroups(round).map(g=>g.total),[48,900]);

'''
        result = subprocess.run(["node", "-e", calculations + checks], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
