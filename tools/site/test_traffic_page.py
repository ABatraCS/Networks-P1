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
        for element_id in ("world", "round", "layer", "metric", "map", "reconcile"):
            with self.subTest(element_id=element_id):
                self.assertRegex(html, rf'id="{element_id}"')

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
round.ideal_expected={duration_s:10,tiles:{7:{Web:{mb:30,home_mb:15},Trading:{mb:10,home_mb:0}}}};
state.metric="mb";
close(mapTotals(round).mb,40);close(mapTotals(round).mbps,4);
close(tileValues(round)[7].total,40);
state.metric="dollars";
const ideal=tileValues(round)[7];
close(ideal.total,15);close(mapTotals(round).dollars,15); // Own-home portion only, not all company packets.
close(stackSegments(ideal,ideal.total).at(-1).z1,9.08);
assert.deepEqual(stackSegments(ideal,ideal.total).map(s=>s.name),['Web']);
assert.equal(ideal.ideal,true);
assert.deepEqual(incomeGroups(round).map(g=>g.total),[48,900]); // Measured income never mutated.
assert.equal(JSON.stringify(round.layers),original);
state.layer="replay";round.replay.status="ok";state.metric="mb";
close(tileValues(round)[7].total,8); // Switching back restores replay values.
'''
        subprocess.run(["node", "-e", calculations + checks], check=True, capture_output=True, text=True)


if __name__ == "__main__":
    unittest.main()
