// Validates the model embedded in page.html. Run: node a4-notes/microwave-map/test.mjs
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const html = readFileSync(path.join(here, 'page.html'), 'utf8');
const core = html.match(/<script id="a4-core">([\s\S]*?)<\/script>/)[1];
const ctx = {}; ctx.globalThis = ctx; vm.createContext(ctx); vm.runInContext(core, ctx);
const A = ctx.A4;

let fails = 0;
const eq = (label, got, want) => { const ok = got === want; if (!ok) fails++; console.log((ok ? 'ok   ' : 'FAIL ') + label + ' -> ' + got + (ok ? '' : ' (want ' + want + ')')); };

// Default world from the handoff: C = sector 1, AS index 2, E hub (IXP 2); link to IXP 6.
const C = A.id(1, 2, 1);
const g = A.build(C);
eq('owner IXP', A.ixpOf(C), 2);
eq('far IXP', g.far, 6);
const Aas = (e) => A.id(1, 0, e), Bas = (e) => A.id(5, 1, e);

// Previous answer's table (A in sector 1, B in sector 5, both distinct from owner C)
const rows = [[0, 0, 34, 44], [0, 1, 24, 34], [1, 0, 24, 34], [1, 1, 14, 44]];
for (const [ae, be, mw, ring] of rows) {
  const r = A.analyze(g, Aas(ae))[Bas(be)];
  eq(`A ${ae ? 'E' : 'W'} -> B ${be ? 'E' : 'W'} forced microwave`, r.mw.ms, mw);
  eq(`A ${ae ? 'E' : 'W'} -> B ${be ? 'E' : 'W'} best ring`, r.ring.ms, ring);
}
// The handoff's table lists ordinary shortcut = ring + 10 for E/E? (24/34/34/44 minus nothing) -- ordinary link is mw+10:
for (const [ae, be, mw] of rows) {
  const r = A.analyze(g, Aas(ae))[Bas(be)];
  // ordinary shortcut = same route with 22 ms instead of 12 ms
  eq(`ordinary shortcut A${ae}->B${be}`, r.mw.ms + 10, [44, 34, 34, 24][rows.findIndex(x => x[0] === ae && x[1] === be)]);
}

// Origin is the owner: no inbound 1 ms handoff
let res = A.analyze(g, C);
eq('owner E -> B E', res[Bas(1)].mw.ms, 13);
eq('owner E -> B W', res[Bas(0)].mw.ms, 23);

// Both microwave directions: B -> A uses the link in the other direction
res = A.analyze(g, Bas(1));
eq('B E -> A E microwave ms (reverse dir)', res[Aas(1)].mw.ms, 14);
eq('B E -> A E uses link inbound', res[Aas(1)].mw.mwDir, 'in');
res = A.analyze(g, Aas(1));
eq('A E -> B E uses link outbound? (via C)', res[Bas(1)].mw.mwDir, 'out');

// Passes before/after the microwave
res = A.analyze(g, Aas(0));
eq('A W -> B W mw passes before (A->C)', res[Bas(0)].mw.before, 1);   // cross C W->E? path A W ->C W ->(10) C E
eq('A W -> B W mw passes after (B E->B W)', res[Bas(0)].mw.after, 1);
eq('A W -> B W: total passes', res[Bas(0)].mw.passes, 2);

// Nearby destination preferred over ring: a sector-2 E hub at IXP 3
res = A.analyze(g, Aas(1));
const near = res[A.id(2, 0, 1)];
eq('A E -> S2A E ring', near.ring.ms, 11);
eq('A E -> S2A E forced MW is slower', near.delta < 0, true);
// Hubs at IXP 4 go ring, hubs at IXP 5 go microwave (from A E, IXP 2)
const at = (j) => A.hubsAt(j).filter(n => n >> 3 !== 1 || true);
for (const j of [3, 4]) for (const n of A.hubsAt(j)) if (res[n]) eq(`ring faster/ tie at IXP ${j}: ${A.name(n)}`, res[n].delta <= 0, true);
for (const j of [5, 6]) for (const n of A.hubsAt(j)) if (res[n]) eq(`MW faster at IXP ${j}: ${A.name(n)}`, res[n].delta > 0, true);

// Consistency: path totals equal Dijkstra distances, and every path's endpoints are right
for (const src of [0, 5, 11, 22, 37, 63, C]) {
  const r = A.analyze(g, src);
  const rn = A.dijkstra(g, src, false);
  for (let d = 0; d < 64; d++) if (d !== src) {
    if (r[d].ring.ms !== Math.floor(rn.dist[d] / 1000) || r[d].ring.nodes[0] !== src || r[d].ring.nodes.at(-1) !== d || r[d].mw.nodes[0] !== src || r[d].mw.nodes.at(-1) !== d || !r[d].mw.usesMW || r[d].ring.usesMW) { fails++; console.log('FAIL consistency', src, d); }
  }
}
console.log('consistency sweep done');

// Dump ties and per-IXP summary for the default origin
const ties = [];
for (const src of [Aas(0), Aas(1)]) {
  const r = A.analyze(g, src);
  for (let d = 0; d < 64; d++) if (r[d] && r[d].delta === 0) ties.push(A.name(src) + ' -> ' + A.name(d) + ' = ' + r[d].ring.ms);
}
console.log('ties from S1A hubs: ' + (ties.length ? ties.join('; ') : 'none'));
let allTies = 0, allDest = 0;
for (let s = 0; s < 64; s++) { const r = A.analyze(g, s); for (let d = 0; d < 64; d++) if (r[d]) { allDest++; if (r[d].delta === 0) allTies++; } }
console.log(`all ordered pairs: ${allDest}, ties: ${allTies}`);

// Dump example paths
const show = (r) => r.nodes.map(A.name).join(' > ');
res = A.analyze(g, Aas(1));
console.log('A E -> B E mw  :', res[Bas(1)].mw.ms, show(res[Bas(1)].mw));
console.log('A E -> B E ring:', res[Bas(1)].ring.ms, show(res[Bas(1)].ring));
res = A.analyze(g, Aas(0));
console.log('A W -> B W mw  :', res[Bas(0)].mw.ms, show(res[Bas(0)].mw));
console.log('A W -> B W ring:', res[Bas(0)].ring.ms, show(res[Bas(0)].ring));
// AS-hop reach (handoffs to another AS; passes and the owner's own link cost 0)
const hr = A.hopReach(g, Aas(1));
eq('S1A E ring reach within 1 hop', hr.ring[1], 23);
eq('S1A E ring reach within 2 hops', hr.ring[2], 39);
eq('S1A E microwave reach within 2 hops', hr.mw[2], 55);
eq('S1A E furthest hub ring-only (hops)', hr.maxRing, 4);
eq('S1A E furthest hub with microwave (hops)', hr.maxMW, 3);
eq('owner within 1 hop with microwave', A.hopReach(g, C).mw[1], 39);
let tier1Wins = 0;
for (let s2 = 0; s2 < 64; s2++) { const r2 = A.analyze(g, s2); for (let d = 0; d < 64; d++) if (r2[d] && (s2 >> 1) !== (d >> 1) && Math.min(r2[d].ring.ms, r2[d].mw.ms) > A.TIER1) tier1Wins++; }
eq('pairs where Tier-1 (64 ms) beats the best route', tier1Wins, 0);
// Traffic mix table (S1A E origin, owner S1C E): group sizes and Trading late counts (west hub to the 28 west hubs outside the sector)
const tt = A.trafficTable(g, Aas(1));
eq('own-sector hubs', tt[0].n, 7); eq('next-door hubs', tt[1].n, 16); eq('far hubs', tt[2].n, 40); eq('trading destination hubs', tt[3].n, 28);
eq('trading late, ring only', tt[3].lateRing, 12); eq('trading late, with link', tt[3].lateBest, 8);
eq('far side Web late with link', tt[2].lateBest, 0);
const ls = A.lateShare(tt);
eq('AS traffic volume Mb/s', Math.round(ls.total * 10) / 10, 182.8);
eq('late share with link (0.4% of volume)', Math.round(ls.best * 1000) / 10, 0.4);
eq('late share ring only (0.7% of volume)', Math.round(ls.ring * 1000) / 10, 0.7);
eq('far side slowest route, ring only', tt[2].worstRing, 44); eq('far side slowest route, with link', tt[2].worstBest, 25);
eq('trading slowest route, ring then link', tt[3].worstRing + '>' + tt[3].worstBest, '44>34');
eq('volumes add to total', tt.reduce((a, r) => a + r.mbps, 0) + 30, 182.8);
// Dollars (rules.json prices, 10 s round)
const dtab = A.dollarTable();
eq('gross $ per round', dtab.gross, 3620); eq('Tier-1 fee $ per round', dtab.fee, 450);
eq('home Calls $', dtab.rows[2].dollars, 1050);
const lv = (e, ms) => Math.round(A.linkTradingValue(A.id(1, 2, e), ms).gain);
eq('microwave at west hub, $ per round', lv(0, 12), 204); eq('microwave at east hub', lv(1, 12), 74);
eq('ordinary at west hub', lv(0, 22), 74); eq('ordinary at east hub', lv(1, 22), 0);
eq('link latency restored to 12 ms', A.build(A.id(1, 2, 1)).adj[64].find(e => e.kind === 'mw').w, 12);
const dwin = A.dollarTable(true);
eq('gross when you win all four contracts', dwin.gross, 6020); eq('net when you win all four', dwin.net, 5570);
eq('link adds nothing when rivals deliver nothing', Math.round(A.linkTradingValue(A.id(1, 2, 0), 12, true).gain), 0);
// Agreements model (AS S1C = 6; everyone else peers with all neighbours)
const O6 = 6, meshO = { mesh: true, owner: null }, mwO = { mesh: true, owner: { as: O6, end: 0 } };
eq('zero agreements: nothing off the Tier-1', A.agreementCoverage(O6, {}, meshO).offT1, 0);
eq('peer with one sector-mate reaches only it', Object.keys(A.policyReach(O6, { 5: 'peer' }, meshO).reach).join(','), '5');
eq('non-owner peering with owner reaches only the owner', Object.keys(A.policyReach(4, { 6: 'peer' }, mwO).reach).length, 1);
eq('non-owner buying transit from owner reaches 19', Object.keys(A.policyReach(4, { 6: 'provider' }, mwO).reach).length, 19);
eq('fixed point within 32 passes', A.agreementCoverage(O6, { 4: 'provider', 20: 'provider' }, mwO).converged, true);
const gNo = A.greedyAgreements(O6, A.asNeighbours(O6), meshO, 8), gYes = A.greedyAgreements(O6, A.asNeighbours(O6).concat(A.farAses(O6, 0)), mwO, 8);
eq('greedy is myopic: its 2nd step without the link', Math.round(gNo.steps[1].offT1), 102);
const bNo = A.bestAgreements(O6, A.asNeighbours(O6), meshO, 3), bYes = A.bestAgreements(O6, A.asNeighbours(O6).concat(A.farAses(O6, 0)), mwO, 3);
eq('best 2 transit purchases without the link', Math.round(bNo[1].offT1) + ' via ' + bNo[1].set.join('+'), '114 via 0+8');
eq('no-link plateau reached at 2 agreements', bNo.length, 2);
eq('best 2 with the microwave', Math.round(bYes[1].offT1), 126);
eq('best 3 with the microwave reaches all 150', Math.round(bYes[2].offT1), 150);
const allPeer = {}; A.asNeighbours(O6).forEach(x => { allPeer[x] = 'peer'; });
eq('peering with all 11 neighbours', Math.round(A.agreementCoverage(O6, allPeer, meshO).offT1), 90);

// Real worlds (written by worlds.py from api-snapshot/state.json and the archived link map).
eq('four real worlds', A.WORLDS.length, 4);
const W2 = A.WORLDS.find(w => w.id === 2);
eq('W2: we are JalebiStreet S7A', W2.names[W2.us] + ' S' + (W2.us >> 2) + 'ABCD'[W2.us & 3], 'JalebiStreet S7A');
eq('W2 links: RedBull microwave X3->X7, 123455 ordinary X4->X0', W2.links.map(l => `${l.team} ${l.kind} ${l.from}-${l.to} ${l.ms}`).join('; '), 'RedBull microwave 3-7 12; 123455 ordinary 4-0 22');
eq('W2 both links land at our IXPs (seen as neighbours by the API)', W2.links.every(l => l.landsAtOurIxp), true);
eq('W2 no transit signed for Round 3', W2.transit.length, 0);
eq('W2 unsigned transit files #498 and #434', W2.transitOpen.map(t => t.file).sort().join(','), '434,498');
// Adjacency, counting remote switches.
eq('we meet RedBull at its remote switch (X7)', A.meets(W2.us, 13, W2.links), true);
eq('we meet 123455 at its remote switch (X0)', A.meets(W2.us, 18, W2.links), true);
eq('we do not meet Claude 1 (S2A)', A.meets(W2.us, 8, W2.links), false);
eq('RedBull meets Claude 1 at X3', A.meets(13, 8, W2.links), true);
// Latency along an agreed AS path: us (W hub X7) -> RedBull remote (1) -> microwave (12) -> RedBull W hub X3 -> Claude 1 E hub X3 (1) = 14 ms;
// its W hub (X2, where Trading lands) adds Claude 1's own 10 ms crossing: 24 ms.
const g2 = A.worldGraph(W2.links);
eq('AS-path latency us > RedBull > Claude 1 E hub', A.asPathMs(g2, [W2.us, 13, 8], A.id(7, 0, 0), A.id(2, 0, 1)), 14);
eq('AS-path latency us > RedBull > Claude 1 W hub', A.asPathMs(g2, [W2.us, 13, 8], A.id(7, 0, 0), A.id(2, 0, 0)), 24);
eq('AS-path latency needs consecutive ASes to meet', A.asPathMs(g2, [W2.us, 8], A.id(7, 0, 0), A.id(2, 0, 0)), Infinity);
// Chain options: before and after the link, and the value split.
const terms = { price: 0.6, farPrice: 0.4, tradingPrice: 3 };
const ctx2 = { origin: W2.us, links: W2.links, peers: W2.peers, providers: [], trading: W2.trading, dropMode: false, meshScope: 'sector' };
const r2 = A.chainOptions(ctx2, terms);
eq('W2 options include plain transit from RedBull', r2.options.some(o => o.chain.join() === [W2.us, 13].join()), true);
eq('W2 options include chains before a link (X) and after it (P)', r2.options.some(o => o.before !== null) && r2.options.some(o => o.after !== null), true);
eq('every option chain: consecutive parties meet', r2.options.every(o => o.chain.every((a, i) => i === 0 || A.meets(o.chain[i - 1], a, W2.links))), true);
eq('options are sorted by total', r2.options.every((o, i) => i === 0 || r2.options[i - 1].total >= o.total), true);
const best = r2.options[0];
eq('best W2 option beats plain RedBull transit', best.total > r2.options.find(o => o.chain.join() === [W2.us, 13].join()).total, true);
eq('total = bulk net + Trading net', Math.abs(best.total - best.bulkNet - best.trNet) < 1e-9, true);
eq('Trading is worth more per Mb than bulk in the best option', best.trGain / Math.max(1e-9, best.ev.rows.filter(x => x.legs && x.trading).length * 2 * A.VOLR.trading) > 1.5, true);
const plainRB = r2.options.find(o => o.chain.join() === [W2.us, 13].join());
eq('plain RedBull transit: Trading destinations on time rise (microwave)', plainRB.tradingDelta > 0, true);
// Shares: Round 2 anchors reproduce our Jane Street income.
eq('W2 Trading share at real q matches income', Math.round(800 * A.tradingShare(W2.trading.q, W2.trading.rivalSumSq)), Math.round(W2.trading.income));
console.log(fails ? `${fails} FAILURES` : 'ALL PASS');
process.exit(fails ? 1 : 0);
