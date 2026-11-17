# Microwave vs ring map

Live page: https://claude.ai/artifact/7aeasxNvKAFwkRHqbzhphK (private to the owner unless shared).
Source of truth: [page.html](page.html). The published artifact is older: it predates real worlds and chain transit, and has not been republished.
Served locally by `make site` (Microwave map tab).

## Real worlds

The page opens on World 2 and has a **World** picker (1–4, or the generic what-if ring) and a **Link to study** picker (each installed
cross-ring link, or a what-if microwave whose owner you choose). Hubs carry team names, our seat is the default origin, and every other
installed link stays in the graph (dashed orange, its own remote switch). The data block in `page.html` (between `/*WORLDS-BEGIN*/` and
`/*WORLDS-END*/`) is written by [worlds.py](worlds.py):

```sh
python3 a4-notes/microwave-map/worlds.py   # from api-snapshot/state.json and api-snapshot/statement-w*-r2.json
```

- From the read API snapshot: seats and teams, AI seats, our seat, our peerings and transit that cover Round 3 (old-form agreements and
  signed files), our unsigned files (toggles on the page, off by default), and our Round 2 Trading q and Jane Street income.
- Not in the API: other teams' hardware. Installed links come from the archived 2026-11-12 map (`obsolete/a4-notes/worlds/world-N-links.md`,
  table `LINKS` in `worlds.py`). In W2 the current neighbour list confirms both links land at our IXPs.
- As of the 2026-11-17 snapshot no world has signed transit for Round 3; W2 files #498 (RedBull) and #434 (123455) are unsigned.

## What it teaches

The world is a ring of 8 IXPs. Sector `s` sits between IXP `s` and IXP `s+1` and holds 4 ASes; each AS has a
west hub (IXP `s`) and an east hub (IXP `s+1`) joined by its own 10 ms crossing (a "pass"). Neighbouring
sectors meet at an IXP, where any two hubs hand traffic to each other for 1 ms (only if an agreement
covers it). Nothing crosses the middle of the ring except auctioned links. A microwave link (12 ms, 50 Mb/s)
runs from one owner's hub to the owner's own new switch at the opposite IXP; that switch reaches every AS at
that IXP for 1 ms each.

So reaching a far destination means either many passes and handoffs around the ring, or a detour to the owner's
hub, over the link, then possibly more passes at the far end. The page colours each destination by which is
faster for the chosen origin, draws both routes, and counts passes before and after the link.
Worked example (default view): S1A east -> S5B east is 14 ms by microwave via owner S1C, 44 ms around the ring.
Peering consequence: the link carries nothing until the owner has agreements with ASes on both sides, and any
transit through the owner's AS needs export policies that allow it. The page assumes all of that is in place.

## Model (in `page.html`, script `a4-core`)

- Node id = `sector*8 + as*2 + end` (end 0 = W hub, 1 = E hub); node 64 = the remote switch. 64 hubs, no collapsing of ASes.
- Edges: crossing 10 ms (same AS); same-IXP pair 1 ms (one edge, not two spokes); owner hub to remote 12 ms;
  remote to each far-IXP hub 1 ms.
- `analyze(graph, src)` returns, per destination, the best ring-only route (microwave edge hidden) and the best
  route forced through the link at least once (either direction, passes on both sides allowed):
  `min(d(src,owner)+12+d(remote,dst), d(src,remote)+12+d(owner,dst))`, all distances on the graph without the link edge.
  A generic shortest path on the graph with the link cannot show where the link is slower.
- Dijkstra costs are `ms*1000 + hops`, so equal-latency routes prefer fewer hops.
- Units: one-way hub-to-hub propagation. Excluded: 6 ms home access links, congestion, failures, Tier-1 (64 ms is shown as a reference only).

## Layout of `page.html`

1. `<title>`, theme tokens (light/dark/`data-theme`) and control styles in `<style>`.
2. Markup: owner selects, origin/destination selects, the impact/traffic/dollars/agreements sections, then directly above the map the
   view buttons and the click-mode buttons (origin, destination, chain partner, swap), the chain settings (`#a4mw-chainctl`, chain view only),
   `#a4mw-map`, the chain panel `#a4mw-chain`, `#a4mw-matrix`, `#a4mw-detail`.
3. `<script id="a4-core">`: the model above, exported as `globalThis.A4`. No DOM access, so tests load it alone.
4. `<script id="a4-ui">`: SVG drawing (re-rendered on resize and on every state change), click handling, detail panel.

The map is drawn in pixel units from the container width (labels stay 12 px); below 460 px it shortens sector labels.
Wedges (16, one per sector end) are tinted for a generic AS (not the owner, not the origin's AS). The 64 dots and the
owner's two diamonds are the precise, individually clickable hubs. A click on a wedge (a whole W or E town) or a dot sets the origin by default; the buttons just above the map switch it to set the destination, or (chain view) the chain partner P. Keyboard equivalent: the origin/destination
dropdowns. Colour is paired with hatching (ring faster) and signed ms labels.

## Views on the page

1. **Impact chart (top):** share of the other 63 hubs within k AS hops of the chosen origin, without and with the link (`hopReach`).
   An AS hop is a handoff to another AS at an IXP (or the remote switch's 1 ms spoke); crossing your own AS and the owner's link cost 0 hops.
   Ring-only reach is the same for every origin (1, 23, 39, 55, 63 hubs at 0 to 4 hops; furthest is 4 hops, one hop reaches 37%).
2. **Map:** colour by the chosen origin's destinations, by how many destinations each origin gains, or overlay every route that prefers the link.
3. **Traffic table ("is any traffic late, and does the link fix it?"):** leads with the answer, then one row per traffic type in Mb/s from rules.json
   (company to homes in sector 30, homes to next-door 60, homes to far five 60, Trading 2.8, Tier-1 content 30; 182.8 total, so 16/33/33/1.5/16%, not the handout's rough "a quarter each").
   Each row shows its tightest target (Calls 80 in sector, Web 200 elsewhere, Trading 30), the slowest route ring vs link, and destinations on time. Only Trading can be late.
   Trading goes from the AS's west hub (company sites attach straight to a hub in `worlds/practice/full.toml`, no access link) to the 28 west hubs outside the sector.
   Default link: 12 of 28 late on the ring, 8 with the link, i.e. 0.4% of Mb/s late anyway (0.7% ring only). `trafficTable`, `lateShare` in the core.
4. **Dollars (tables and pies):** one AS earns about $3,620 gross per 10 s round (homes Web $510, Video $1,260, Calls $1,050; even-split contracts Web $50, Video $150, Calls $400, Trading $200)
   and pays $450 Tier-1 fee on content only the Tier-1 reaches. Round length comes from `duration_ms` in `worlds/practice/full.toml`, not rules.json. Latency can only move the Trading contract
   (contract x q^2 / sum q^2, q = on-time share of Trading traffic). `linkTradingValue(owner, ms)` temporarily sets the link latency (`setLinkMs`) and restores it. Default sector:
   microwave at the west hub +$204/round (Trading on time 16 -> 28 of 28), at the east hub +$74; ordinary 22 ms +$74 west, $0 east. Capacity items (second cable, faster port, repair crew) are not priced: they need a traffic simulation.
   Section B of the page (shown below section A, the even split) assumes the three sector-mates deliver nothing on time, so you take all four company contracts: gross $6,020, net $5,570, and a latency link adds $0 to the
   Trading contract because you already hold 100%. The link only pays when rivals are competitive (even-split mode). Tests cover both modes.
5. **Agreements (how few keep traffic off the Tier-1):** a separate routing model (`policyReach`, `agreementCoverage`, `greedyAgreements`): 32 ASes, the usual rule (customer > peer > provider,
   peers' routes only to customers), iterated to a fixed point (<= 32 passes). Assumption: every other AS peers with all its neighbours (plus the owner's 8 far-IXP neighbours when the link exists).
   The page shows the best set of k transit purchases (exhaustive, k <= 3; `bestAgreements`). For S1C: 1 transit purchase (a sector-mate) keeps 90 of 150 Mb/s off the Tier-1, the same as peering with all 11 neighbours;
   2 purchases, one AS on each side (S0A + S2A), give 114, the no-link maximum (the greedy `greedyAgreements` only finds 102 here); with the microwave 2 give 126 and 3 give all 150 (+$540/round in fees). Fees avoided = Mb/s x 10 s x $1.50. Tests: zero agreements reach nothing, one peering reaches only that AS,
   a non-owner who peers with the owner reaches only the owner (needs transit from the owner to use the link). Reach is one direction and assumes the mesh of other ASes; real neighbours may not peer.
6. **Chain transit (map view "Chain transit through the link"), real worlds only:** every chain `[us, X?, C, P?]` around each installed
   link owner C, one file, each party buying transit from the next (`chainOptions`): X before the link (meets us and C), P after it (meets C at
   a home IXP or its remote switch); adjacency counts remote switches (`meets`). Each option is valued per round, both directions, in two parts:
   bulk (Web, Video, Calls) = Mb to newly reached ASes x $1.50 Tier-1 fee (+$1 if the Tier-1 would drop it) minus `price` on the first leg and
   `far_price` on each later leg; Trading = change in the Jane Street share 800 q^2 / (q^2 + rivals), where q is our real Round 2 q plus the
   model's change in Trading destinations reached in <= 30 ms along the agreed AS path (`asPathMs`, layered Dijkstra over hubs, links and
   remote switches), minus `trading_price` on the first leg and `far_price` later. Rivals' q^2 comes from our Jane Street income. Volumes per AS and
   direction from W2 Round 2 readings (bulk 73 Mb to a sector-mate, 37 Mb otherwise; Trading 0.55 Mb). Other ASes peer with sector-mates only
   by default (matches our 198 Mb RedBull border in W2 R2); "all neighbours" and "nobody" are options. Trading comes out at about $20/Mb against
   $1.50 for bulk, which is why the settlement prices it separately. W2 top option: us → RedBull → 123455 → Burst Lanterns, $673 a round in the
   model ($547 bulk, $126 Trading) against $357 for plain RedBull transit.
7. **Matrix:** every origin town against every destination town, with a Tier-1 check (64 ms hub to hub never beats the best route).

## Checks

```sh
node a4-notes/microwave-map/test.mjs   # handoff table, owner-as-origin, both link directions, passes, near destinations, path consistency, real worlds, chain options
node a4-notes/microwave-map/ties.mjs   # sweeps every owner placement and ordered pair; currently 0 ties out of 258,048
```

## Changing it

- Edit `page.html`, run the tests, then republish with the Artifact tool using the same file path or the URL above
  (keeps the link). Keep the title stable. The page must follow the Artifact contract (own theme tokens, no host CSS).
- R34: a person makes every click on the game website. This page is local modelling only and touches no game server.
- Done since: real worlds with every installed link (ordinary 22 ms included, as background or studied link); chain options.
- Ideas not done: us as the middle of a chain (reselling), several what-if links at once,
  home-to-home (+12 ms access) and company-site variants, capacity (50 Mb/s) and class deadlines against load,
  showing which agreements each route needs, a stored per-user selection.
- Known gaps: the wrapped page was checked in headless Chrome at 760 px and 360 px only before the final theme
  styling; dark mode has not been viewed.
