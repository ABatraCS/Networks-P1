# World 2, Round 7: agreements we do not have

Written 2026-12-04, before the Round 7 cutoff (22:00 CT, 2026-12-05T04:00Z). Our seat is AS29, in sector 7 at
IXP 7 and IXP 0.

This page lists options and numbers. The user decides.

Two things are left out:

- **Buying transit.** It is covered in `a4-notes/transit-buy-options-r7.md` (see "Cross-reference" at the end).
- **Backups.** The partner handles them.

How to read the numbers:

- **API**: read with `na4.py state --world 2`, as_of **2026-12-04T21:27:39Z**. Nothing in W2 had changed since
  the 20:32:46Z read.
- **R6**: from the Round 6 files in `runs/` (`readings-w2-r6.csv`, `border-w2-r6.csv`, the diary). These are
  past facts.
- **[inf]**: inferred, not checked.
- **sim**: the counterfactual simulator (see "Simulation"). It gives a paired difference against our base,
  averaged over 6 traffic and failure seeds. W2 is the worst-validated world (see the caveats).
- **Units**: 1 Mb is 125,000 bytes.

## What we hold in W2 today

Source: API, as_of 2026-12-04T21:27:39Z. Every file below renews into Round 7: none has a renewal declined,
except #1615.

| Partner (AS) | Where | What we hold | R6 money |
|---|---|---|---|
| GPT 1 (1, AI) | IXP 0 | We buy transit (#1273, $0.65 per on-time Mb, cap $200) | We paid $163.12 |
| Packet Lanterns (2) | IXP 0 | Peer #264 | — |
| spatulameow (3) | IXP 0 | Peer #620; cache access #1529 ($0.75 × 120 Mb, cap $90) | They paid $83.38 |
| Stray Otters (4) | IXP 0 | Peer #621 | — |
| RedBull (14) | Their microwave lands at our IXP 7 | We buy transit (#498, $0.85/Mb) | We paid $40.12 |
| 123455 (19) | Their ordinary link lands at our IXP 0 | We buy transit (#434, $0.85/Mb, cap $800) | We paid $258.33 |
| GPT 2 (25, AI) | IXP 7 | Peer #617; they buy transit (#894, $0.50/Mb) | They paid $143.84 |
| Rapid Otters (26) | IXP 7 | Peer #618; they buy transit under their own file (#1542, $0.50 per on-time Mb above 100, cap $250); cache partner on #124 | They paid $61.28 |
| **Silent Falcons (27)** | IXP 7 | **Nothing** (peering offered 6 times, transit once; all lapsed) | — |
| network (28) | IXP 7 | Peer #1604 | — |
| Anycast Badgers (30) | IXP 7 and 0 | Peer #616 | — |
| Burst Lanterns (31) | IXP 7 and 0 | Peer #454; full transit #1616 ($0.85/Mb above 160 free, cap $400); cache access #1615 (**renewal declined by Burst Lanterns: ends after R6**) | They paid $399.95 (cap) |
| bevo_baddies (32) | IXP 7 and 0 | Peer #330; backups; cache partner on both caches, but **our gate blocks its cache traffic** (no signed file) | — |

Hardware (API):

- Two shared caches: #123 at IXP 0 and #124 at IXP 7.
- Second cable and repair crew.
- A **private interconnect (#60), in inventory and not installed.** It adds 200 Mb/s to one neighbour at one
  IXP, and the neighbour must agree on the website.

R6 traffic per neighbour, both directions (`readings-w2-r6.csv`, Mb):

| Neighbour | We send | We receive | Ratio out/in | Transit through us (border report) |
|---|---|---|---|---|
| Burst Lanterns | 323.0 (incl. ~189 Mb of cache) | 138.1 | 2.34 | 63 Mb in |
| 123455 | 155.4 | 148.5 | 1.05 | — (we buy) |
| GPT 1 | 240.4 (95 Mb lost inside GPT 1) | 112.2 | 2.14 | — (we buy) |
| GPT 2 | 131.5 | 156.2 | 0.84 | 122 in / 51 out |
| Rapid Otters | 159.9 (incl. ~122 Mb of cache) | 79.4 | 2.02 | 45 in |
| spatulameow | 197.7 (incl. ~120 Mb of cache) | 45.9 | 4.30 | 14 in |
| Anycast Badgers | 110.7 | 74.9 | 1.48 | 0 |
| Stray Otters | 79.8 | 60.2 | 1.33 | 27 in |
| Packet Lanterns | 80.6 | 53.4 | 1.51 | 16 in |
| bevo_baddies | 76.1 (cache blocked: ~188 Mb dropped) | 73.4 | 1.04 | 0 |
| RedBull | 0 | 47.2 | — | — |
| network | 0 | 36.5 | — | 0 |
| Silent Falcons | 0 | 0 | — | — |

Destinations with no route in R6 (diary, t=0):

- **AS10 Net_doesnt_work and AS27 Silent Falcons** reach us only through the Tier-1, so our switch drops that
  traffic. Round 6 findings put it at ~53 Mb a round.
- **Sector 1 (AS5–8) and AS9, 11, 12, 14, 15, 17, 20, 21, 24 go through GPT 1** (paid, about a third lost inside
  it).
- **AS13, 16, 18, 19, 22, 23 go through 123455** (paid, $0.85 on every Mb).

## Ranked list (by $ at stake a round)

Paired difference = our utility with the option minus our utility in the sim base, over 6 seeds (sd in
brackets). "R6 arith." = the file's terms applied to the R6 readings (past volumes; no growth).

| # | Option | Partner | Sim: our utility vs base | Sim: what moves | R6 arith. | Pros | Cons |
|---|---|---|---|---|---|---|---|
| 1 | **Cache access** (existing file, $0.75 × 192 Mb × on-time, cap $144) | bevo_baddies | **+$136** (17) | +$144 paid (cap binds); home value −$7 (194 Mb more on our links) | $144 (cap) | File built; bevo is a cache partner; ~188 Mb a round dropped today | Offered twice, lapsed. Rapid Otters' new cache cuts bevo's gain to ~$170 [inf], close to the $144 price; a ~115 Mb file ($86) is the fallback |
| 2 | **Full transit** ($0.85, 160 free, cap $400, cache included) | bevo_baddies | **+$149** (3) | bevo pays $312; we pay 123455 $160 more (resold routes) | $151 with cache [inf] ($0 without) | Pays more than cache access if their volume grows | Needs `signed.txt` line + gate `allow` + rebuild; half the bill passes to 123455 |
| 3 | **Keep** existing peering + cache access (#620, #1529) | spatulameow | dropping both: **−$133** (21) | −$89 cache file, −$29 GPT 2 resale, −$13 Rapid Otters | — | Already held | Not missing: shows what the pair is worth |
| 4 | **Peering** (none today) | Silent Falcons | **+$60** (5) | Sim: −$59 RedBull bill (the sim reaches AS27 via RedBull; reality had **no route**, ~53 Mb dropped [R6 findings]) | — | Only neighbour with nothing; bridge to Toyotathon's cable [inf] | Six peering offers lapsed; they never answered |
| 5 | **Route swap** for sector 1 | Packet Lanterns / Stray Otters / spatulameow | not simulable | — | ~$40–45 off GPT 1's bill + ~$20 of loss [inf] | Free; GPT 1 loses a third of what we send | Their switch must export peer routes to us; unknown whether they reach sector 1 |
| 6 | **Full transit** ($0.85, 80 free) replacing cache access #1529 | spatulameow | **+$55** (25) | They pay $327; −$89 cache file; we pay 123455 $178 more | +$56 net | One file instead of two | Two transit offers lapsed; most of the bill passes to 123455 |
| 7 | **Full transit** ($0.85, 80 free) | Silent Falcons | **+$53** (22) | They pay $132; 123455 −$106 | — | Same as 4, plus money | Same as 4 |
| 8 | **Full transit** ($0.85, 80 free) | Stray Otters | **+$50** (14) | They pay $240; 123455 −$179 | $51 | — | Lapsed before; in GPT 1's cache now |
| 9 | **Full transit** ($0.85, 80 free) | network | +$36 (**47**: one seed −$45) | They pay $201; 123455 −$105; GPT 2 resale −$60 | $0 | — | Unstable in the sim; network's 37 Mb is all inbound today |
| 10 | **Near transit** ($0.50 on-time, 80 free) | Packet Lanterns | **+$23** (8) | They pay $28; GPT 2 resale −$7 | $27 | They asked for it (2026-11-30) | Small; lapsed twice |
| 11 | **Full transit** ($0.85, 160 free, cap $300) | Anycast Badgers | **−$11** (9) | They pay $153; 123455 −$159 | $22 | — | Loses money in the sim: 123455's bill grows more than theirs |
| 12 | Paid peering ($0.25 above 1.25:1) | any peer | not run | — | −$35 (spatulameow) … +$9 (network) | — | We are the heavier sender on all but network |

What dropping each existing peering costs (sim "no agreement" rows):

- spatulameow −$133 (21).
- Anycast Badgers −$62 (58).
- Packet Lanterns −$41 (19).
- bevo_baddies −$36 (21).

These say each is worth keeping; none of them is a missing agreement.

## Notes per agreement type

### 1. Selling transit

How it works:

- Each peer below already has a peering file with a lower number. One label per pair, and in every case seen
  so far the older peering kept the label "peer" (W3 #1060, W4 #636). So a new transit file **does not change
  the label**.
- The buyer gets our customer routes only if we add a line to `examples/a4_switch/signed.txt` and rebuild. The
  bill runs on the file either way.
- At $0.85 the switch also resells 123455's routes (cost $0.85, break-even). At $0.50 it resells no provider
  routes: GPT 1 and RedBull are `never_resold`.

Bill at R6 volume (file terms applied to the R6 readings; volumes grow once a buyer routes through us):

| Buyer | File (unsent unless noted) | Bill at R6 volume | Notes |
|---|---|---|---|
| spatulameow | full $0.85, 80 free, cap $400 | **$139** | Would replace cache access #1529 ($83.38): net **+$56**. Near $0.50 / 80 free = $82, no gain over #1529. Two lapsed transit offers (#1289) |
| bevo_baddies | full $0.85, 160 free, cap $400, cache included | $0 today (149 Mb); **~$151** with the 188 Mb of cache unblocked; **~$87 [inf]** if Rapid Otters' new cache serves bevo first | #1618 lapsed |
| Stray Otters | full $0.85, 80 free | $51 | #1288 lapsed. Now in GPT 1's shared cache |
| Anycast Badgers | full $0.85, 160 free, cap $300 | $22 (near: $13) | Has its own content cache |
| Packet Lanterns | near $0.50 per on-time Mb, 80 free, cap $250 | $27 | They asked for it in chat (2026-11-30); #1535 and #1621 lapsed. Now in GPT 1's shared cache |
| network | full $0.85, 80 free | $0 (37 Mb, all inbound) | #1293 lapsed. We send network nothing (AS28 goes via GPT 2, a customer) |
| Silent Falcons | full $0.85, 80 free | unknown (no link) | Never answered |
| GPT 2, Rapid Otters | upgrade to full ($0.85) | +$0.35/Mb on resold Mb only | Each buys at $0.50 today: one transit file per pair, so the old one must end first |

Caps: none would bind at R6 volume. Burst Lanterns' $400 cap bound in R6 ($256 transit + $144 cache).

**Burst Lanterns in R7 [inf]:** #1615 ends, so R7 income is about $256 (transit only; the file says transit
includes the cache), down from $400. Burst Lanterns declined the cache file itself. Re-pricing #1616 is a
negotiation, not a missing file.

### 2. Peering

- **Silent Falcons (AS27) is the only neighbour with no agreement.**
  - Peering gives us a route to AS27 and its customers, and stops the Tier-1 drop.
  - Silent Falcons co-owns Toyotathon's consortium cable (ledger, user paste), so it is active this week,
    unlike in earlier rounds.
  - The ledger also shows SF–Toyotathon pairs in W1 (#1669) and W4 (#1670).
  - Under the usual rule a peer passes us only its own customers' routes, so Toyotathon's sector-1 reach comes
    only through a buy or a route swap.
- **Peering beside our providers (GPT 1, 123455, RedBull): a label trap.**
  - In every case seen, a pair holding peering and transit was labelled "peer". A peer passes us only its
    customers' routes, so we would lose the reach we pay for.
  - The kit (`src/a4/mod.rs` `rel()`) takes the first listed file, which would keep the older transit label.
    The two rules have not been told apart in the game.
  - These pairs belong to the buy-side study.
- Plain peering with today's peers already exists; the sim's `*-none` rows show what each is worth.

### 3. Paid peering (one side pays $p per Mb sent above k × what it receives)

R6 ratios, with $0.25/Mb above 1.25:1:

| Pair | Who would pay | $ a round |
|---|---|---|
| spatulameow | **we** (197.7 out / 45.9 in, mostly our cache) | −$35 (−$5 if cache Mb are excluded) |
| Anycast Badgers | we | −$4 |
| Packet Lanterns | we | −$3.5 |
| Stray Otters | we | −$1 |
| bevo_baddies | nobody (1.04) | $0 |
| network | they (36.5 in / 0 out) | +$9 |

- We are the heavier sender on every peering link but network's. This is mostly our caches and our homes'
  traffic.
- A paid-peering file costs us money with four peers and earns ~$9 from network. Sender-pays terms would have
  to exclude the cache to be neutral.

### 4. Cache access

- **bevo_baddies** is the only cache partner with no file. Our gate dropped ~188 Mb of its cache traffic in R6.
  - The existing file (`submission/sell/w2/w2_bevo_baddies_cache_access`) pays $0.75 × 192 Mb × the on-time
    share, cap $144.
  - **New since R6:** bevo is in Rapid Otters' Auction 3 shared cache (user paste). The two share only IXP 7, so
    the cache is probably there [inf].
  - Each cache serves 0.4 of what earlier caches leave, so with Rapid Otters' cache in front, ours serve bevo
    ~0.6 × 188 ≈ **113 Mb [inf]**.
  - Each Mb saves bevo $1.50 of Tier-1 fee, so ~$170 a round. The $144 file is now close to bevo's whole gain
    [inf]. A file priced on ~115 Mb ($86 at $0.75) is the alternative.
  - Two cache offers have lapsed (#1617, plus the Auction 3 messages).
- **Burst Lanterns**: transit #1616 bundles the cache. No separate file is needed.
- **Rapid Otters**: its own file #1542 bundles the cache inside a 100 Mb free allowance (R6 findings, item E).
  With its own new cache serving it first, ours serve it ~73 Mb instead of ~122 [inf], so its reason to keep
  #1542 weakens.
- **Teams outside our two caches** (Packet Lanterns, Stray Otters, GPT 1/2, network, Anycast Badgers, Silent
  Falcons) cannot be served: a shared cache serves only the parties to its joint bid, which is fixed for the
  season.

### 5. Route swaps (one peer-labelled file, $0, each side exports routes beyond the usual rule)

| Partner | We give | We get | $ at stake [inf] | Needs |
|---|---|---|---|---|
| Packet Lanterns, Stray Otters or spatulameow (sector 0, also at IXP 1) | Our direct peer routes in sector 6 (network; Silent Falcons if peered) | Their direct routes to sector 1 (AS5–8) at IXP 1 | Sector 1 goes via GPT 1 today: ~4 of 13 resold destinations, ~60 Mb out → **~$40–45 of the $163 GPT 1 bill, plus ~$20 of traffic lost inside GPT 1** | An entry in `PEER_SWAP_EXPORTS` on our side; **their switch must export peer routes to us**, which the default program does not do. Whether they peer with sector 1 is unknown |
| Anycast Badgers, bevo_baddies | Sector 0 / 6 peer routes | Whatever they reach that we don't (unknown; no transit through them in R6) | unknown, probably small | same |
| RedBull, 123455 | — | Their far routes at $0 instead of $0.85 | $298 a round paid today | A buy-side question: see `transit-buy-options-r7.md` |

The sim cannot model a swap: the starter in their seat never exports beyond the usual rule.

### 6. Joint arrangements over hardware other teams own

Landing IXPs (far = IXP + 4; ours are 7 and 0):

| Hardware | Owner (co-owners) | Can reach our IXP 7 or 0? | What a deal could be |
|---|---|---|---|
| Microwave, Auction 3 | jknetwork (Bmobile) | **No.** jknetwork is at IXP 5/6, so it lands at IXP 1 or 2 | Nothing direct. Reach to it is 2+ AS hops through sector 0 or 6 partners |
| Consortium cable, Auction 3 | Toyotathon (Silent Falcons, boneless) | **No.** Toyotathon is at IXP 1/2, so it lands at IXP 5 or 6 | If it lands at IXP 6, Silent Falcons (IXP 6 and 7) is the bridge to sector 1. That is a buy or a swap with Silent Falcons, which first needs any agreement with them |
| Shared cache, Auction 3 | Rapid Otters (bevo_baddies) | Probably IXP 7 [inf] | None for us: we are not a party. It cuts bevo's and Rapid Otters' value of our caches (section 4) |
| Shared cache, Auction 3 | GPT 1 (Packet Lanterns, Stray Otters) | IXP 0 or 1 [inf] | None for us. Lowers those three teams' Tier-1 inbound |
| Microwave IXP 3 → 7 | RedBull | Yes (how we reach RedBull) | We buy (#498): buy side |
| Ordinary IXP 4 → 0 | 123455 | Yes | We buy (#434): buy side |
| Microwave IXP 0 → 4 | GPT 1 | Its near end is at IXP 0 | We buy (#1273): buy side |
| Microwave IXP 5 → 1; ordinary IXP 2 → 6 | Wi-Fighters; LAN Lords | No | — |

Our own private interconnect (#60) can go to one neighbour at IXP 0 or 7 (API targets: AS2, 3, 4, 26, 27, 28,
30, 31, 32). It is ours, not an agreement, but it pairs with one:

- It gives a transit buyer 200 Mb/s that does not share our IXP port.
- Burst Lanterns (461 Mb in R6) and spatulameow are the largest links.
- It needs the neighbour's click and a person to install it.

## Simulation (cfsim, per AGENTS.md)

What was run:

- **World:** `tools/cfsim/assumptions/w2-r7.json` (state 2026-12-04T20:32:46Z; identical in W2 to the
  21:27:39Z read).
- **Assumptions file:** run from the copy `target/cfsim-build/w2miss/w2r7miss.json`. Another agent was running
  `w2-r7` at the same time, which collided in `target/cfsim-runs/w2-r7/`.
- **Seeds:** 1–6, `storm` failures.
- **Base:** `w2r7-miss-base`. Its wasm is built from the **live** `signed.txt` and `cache_access.txt`.
- **Command:**
  `python3 tools/cfsim/cfsim.py diff target/cfsim-build/w2miss/w2r7miss.json --overlay tools/cfsim/overlays/w2r7-miss-<k>.json … --seeds 1,2,3,4,5,6 --routes --json target/cfsim-runs/w2r7-miss.json`.
- **Output:** `target/cfsim-runs/w2r7-miss.{txt,json}`.

Every overlay also adds the two Auction 3 shared caches (user paste):

- Rapid Otters' cache, serving bevo_baddies.
- GPT 1's cache, serving Packet Lanterns and Stray Otters.

Both come after our caches, so they may overstate our cache's reach to bevo.

**Base utility $3,404** (score 112.9 on R6's floor/par).

**Warning on `tools/cfsim/wasm/r7-snapshot-base.wasm`:**

- Run in the same world, it gives **$148 less** (sd 14): #1616 Burst Lanterns pays $0 instead of $313.
- Its `cache_access.txt` has `w2 Burst Lanterns block`, against `allow` in the repo.
- W2 results from other studies that used it carry that error.

Checks that each variant took effect (seed 1, Mb on our link):

- bevo-cache: we send bevo 268 Mb, against 74 in the base.
- bevo-none: 37 Mb, over the backup link.
- sf-peer: 74 Mb with Silent Falcons, and RedBull falls by 74.
- spat-transit: 493 Mb with spatulameow and 499 with 123455, against 284 and 291.

What the sim cannot model:

- Other teams' real deals: a default of peering at shared IXPs, plus inferred pairs.
- Their programs: the starter. A real transit buyer may send less than the starter does, so the bills in the
  table are upper bounds.
- Our own buyers' routing.
- Route swaps.
- Where other teams' shared caches sit.

**#1273 bias:**

- `infer` billed #1273 (GPT 1) on every Mb, because the API prints plain "$/Mb". The file actually bills on-time
  Mb.
- Here #1273 hits its $200 cap in the base and in every variant. So the paired differences are unaffected; only
  the absolute utility is about $37 low (R6 real: $163).

Absolute dollars are off by 5–10% (W2 R6: sim +10% against the real round). W2 settlements validate worst of
the four worlds (Burst Lanterns $400 real against $144 sim in R6). The paired difference is the useful number.

Selling full transit at $0.85: in every transit variant **$105–180 of the buyer's bill comes back out as
123455's bill**. #434 charges $0.85 on every Mb, both directions, and the switch resells its routes to $0.85
buyers. Near transit ($0.50, no provider resale) avoids that. Only Packet Lanterns' near file was run.

## Paste-ready row for `round-decisions.md` (Round 7, Agreements). Not added: this task edits no existing file

| W2 | [claude] Missing-agreement study: options only, no decision | Simulated bevo cache access/transit, spatulameow, Stray Otters, network, Anycast Badgers transit; Silent Falcons peering/transit; Packet Lanterns near transit (6 seeds, paired vs live-list base) | `a4-notes/missing-agreements-w2-r7.md`, overlays `w2r7-miss-*.json` | Info for [user] | r7-snapshot-base.wasm blocks W2 Burst Lanterns' cache (−$148 in sim); Burst R7 income ~$256 without #1615 |

## Data a person could fetch from the website to sharpen this

1. **W2 Worlds page after the R7 cutoff** (save the HTML). It shows the landing IXPs of jknetwork's microwave
   and Toyotathon's cable, and the IXP of Rapid Otters' and GPT 1's shared caches.
2. **W2 ledger rows between other teams**: at least Silent Falcons, Toyotathon, Packet Lanterns, Stray Otters,
   spatulameow, bevo_baddies, Anycast Badgers, network. This replaces the default-peering guess and says who
   reaches sector 1.
3. **Silent Falcons' seat card / activity**: whether they signed anything in any world after Dec 3 (W1 #1669 and
   W4 #1670 say they are active).
4. **Any chat replies** from bevo_baddies, Packet Lanterns, spatulameow or Silent Falcons about price.


## Cross-reference: `a4-notes/transit-buy-options-r7.md` (W2)

- **Silent Falcons.** The two studies agree on direction:
  - That study: peering +$67 (sd 11); buying from them at $0.70 per on-time Mb +$18.
  - Here: peering +$60 (sd 5); selling them full transit +$53 (sd 22).
  - Its real-R6 estimate for peering is ~$87 a round [inf]: AS27 had no route, and 37 Mb were dropped.
  - Peering, buying and selling are mutually exclusive per pair (one label). Peering is the largest number in
    both studies.
- **Route swaps with 123455 or RedBull** (section 5) belong to that study's #434/#498 rows. Declining #434 is
  +$36 (sd 29). Declining #1273 is −$274, so sector 1's only route is GPT 1. The sector-1 swap in row 5 would be
  a second path.
- **Its W2 runs used `r7-snapshot-base.wasm`.** That wasm blocks Burst Lanterns' cache and bills #1616 at $0
  (see "Simulation"). Its absolute W2 utility ($3,427) and #434 figures are therefore off. Its paired
  differences for GPT 1, RedBull and Silent Falcons are probably little affected [inf].
