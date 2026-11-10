# Microwave vs ring map

Live page: https://claude.ai/artifact/7aeasxNvKAFwkRHqbzhphK (private to the owner unless shared).
Source of truth: [page.html](page.html), which is exactly what was published.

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
2. Markup: owner selects, origin/destination selects, click-mode buttons, `#a4mw-map`, `#a4mw-detail`.
3. `<script id="a4-core">`: the model above, exported as `globalThis.A4`. No DOM access, so tests load it alone.
4. `<script id="a4-ui">`: SVG drawing (re-rendered on resize and on every state change), click handling, detail panel.

The map is drawn in pixel units from the container width (labels stay 12 px); below 460 px it shortens sector labels.
Wedges (16, one per sector end) are tinted for a generic AS (not the owner, not the origin's AS). The 64 dots and the
owner's two diamonds are the precise, individually clickable hubs. A click on a wedge (a whole W or E town) or a dot sets the origin by default; two buttons switch it to set the destination instead. Keyboard equivalent: the origin/destination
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
4. **Matrix:** every origin town against every destination town, with a Tier-1 check (64 ms hub to hub never beats the best route).

## Checks

```sh
node a4-notes/microwave-map/test.mjs   # handoff table, owner-as-origin, both link directions, passes, near destinations, path consistency
node a4-notes/microwave-map/ties.mjs   # sweeps every owner placement and ordered pair; currently 0 ties out of 258,048
```

## Changing it

- Edit `page.html`, run the tests, then republish with the Artifact tool using the same file path or the URL above
  (keeps the link). Keep the title stable. The page must follow the Artifact contract (own theme tokens, no host CSS).
- R34: a person makes every click on the game website. This page is local modelling only and touches no game server.
- Ideas not done: ordinary 22 ms link option (this would produce ties), second link or several owners at once,
  home-to-home (+12 ms access) and company-site variants, capacity (50 Mb/s) and class deadlines against load,
  showing which agreements each route needs, a stored per-user selection.
- Known gaps: the wrapped page was checked in headless Chrome at 760 px and 360 px only before the final theme
  styling; dark mode has not been viewed.
