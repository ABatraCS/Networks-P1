# W3 and W4: agreements we don't have (Round 7)

Written 2026-12-04 (Fri), before the Round 7 cutoff at 22:00 CT. Options and
numbers only; the team decides. Nothing here was offered, signed, declined or
uploaded by an agent.

Out of scope here:
- **buying transit**: another session covers it in
  [transit-buy-options-r7.md](transit-buy-options-r7.md) (it covers W3 Lucky Comets and
  W4 LAN Lords/GPT 1 as sellers);
- **backup agreements**: the partner handles them.

## Sources and how to read the numbers

- **Agreements, neighbours, hardware**: read API `as_of` **2026-12-04T21:27:34Z**
  (one `na4.py state` read), re-read at **2026-12-04T23:38:21Z**: no W3/W4 file
  changed between 20:32:46Z (the state the cfsim assumptions use) and 23:38:21Z, and
  no renewal is declined on #594, #1653, #1277, #1257 or #841.
- **Volumes**: Round 6 readings and border reports (`runs/readings-wN-r6.csv`,
  `runs/border-wN-r6.csv`, read API `as_of` 2026-12-03T05:51:28Z). R4 and R5
  readings are used as a check.
- **Ledger facts** pasted by the user (Dec 4, ~15:30 CT) are marked [ledger].
- **[inf]** marks a number or fact inferred, not read.
- **Sims**: `tools/cfsim`, Round 7 world, 4 seeds, paired against our live switch.
  See [Simulations](#simulations).
- **Score**: one point is $29.96 in W3 and $28.04 in W4 ((par − floor) / 100,
  Round 6 statements).
- "$ at stake" is per round. Check every number on the website before clicking.

## The shared AS13 seat decides most W3/W4 sales

Our switch knows the world. The routing policy doesn't: it sees only AS numbers.
So a buyer line or a route swap for AS n works in **both** worlds.

| AS | W3 team, what we have | W4 team, what we have | A buyer line for this AS does |
|---|---|---|---|
| 3 | 123455: we buy #1544 | spatulameow: not a neighbour | — |
| 9 | Claude 2: peer #166, #625 | GPT 2: peer #813 + buys #897 | **Already a buyer** (W4 line): Claude 2 gets our routes free |
| 10 | Anycast Badgers: peer #622 | Bmobile: peer #594 + cache #1653 | Leaks to the other team |
| 11 | Network Champions: peer #629 | Network Champions: peer #637 | **Same team in both worlds**: no leak |
| 12 | Wi-Fighters: peer #627 | Stray Otters: peer #635 | Leaks |
| 14 | Net_doesnt_work: peer #1256 | Lucky Comets: peer #1277 | Leaks |
| 15 | jknetwork: peer #841, we buy backup #1272 | Anycast Owls: peer #640, we buy backup #1449 | Leaks |
| 16 | Stray Otters: peer #633, backup both ways #849 | boneless: peer #639, buys backup #714 | Leaks |
| 17 | Claude 1: peer #127, #624 | GPT 1: we buy #1573 | Inert in W4 (provider label; `buyer()` needs customer or peer) |
| 18 | Lucky Comets: peer #1257 | Rapid Otters: peer #636 | Leaks |
| 19 | spatulameow: peer #632 + cache #1480 | 123455: buys #509 | **Already a buyer** (W4 line): spatulameow gets our routes free |
| 20 | networkarena: peer #631, #691 | dinnyrob19: peer #812 | Leaks |
| 30 | Rapid Otters: we buy #1805 | LAN Lords: we buy #1438 | Can't sell: provider in both |

Two more couplings:

- **`PAID_PROVIDERS (13, 30, $0.80)`** prices W3 Rapid Otters ($0.20 really, #1805)
  and W4 LAN Lords ($0.80) as one row. Its comment still says "AS30 in W3 is not
  our neighbour". A buyer gets AS30's routes only if it pays at least $0.80, in
  both worlds. W3 AS3 (123455) and W4 AS17 (GPT 1) have no row, so buyers never
  get their routes.
- **Labels: the first file by id wins** (`rel()` in `src/a4/mod.rs`). A new file
  always has a higher id, so beside a running peer file the pair stays **peer**.
  For a sale that's fine: our buyer line treats them as a customer anyway. Peer
  files we could still decline before 22:00 tonight (term ends after R6):
  W3 #841 jknetwork, #1256 Net_doesnt_work, #1257 Lucky Comets, #691 networkarena
  (but #631 runs to R8); W4 #594 Bmobile (but cache file #1653 is also a peer
  link), #1277 Lucky Comets. Every other peer file runs through R8.

## Every neighbour already has an agreement

The API lists 13 W3 neighbours and 12 W4 neighbours. Each has at least one
signed file. So "missing" means a **type** we lack with a partner, not a missing
partner. No Auction 3 link lands at our W3/W4 IXPs except Rapid Otters' W3
microwave (as of 21:27Z; see [Hardware others own](#joint-arrangements-over-hardware-other-teams-own)).


## W3 candidates, sorted by $ at stake

Volumes are Round 6 Mb (both directions, readings). "Transit $" is a near-transit
file at $0.50 per Mb crossing, either way, above a free allowance. Our past
offers are from the API's file list.

| # | Partner (AS) | Missing type | $ at stake a round (R6) | Sim (paired, 4 seeds) | Pros | Cons, label trap, cross-world |
|---|---|---|---|---|---|---|
| W3-1 | spatulameow (19) | Near transit in place of cache file #1480 | 318 Mb crossed: $119 at 80 Mb free (cap $250), against $90 from #1480 today: **+$29 net**. $0.80 full tier: $191, cap-bound | **+$65** vs today ($149 transit against $84 from #1480; same traffic). Peering only: −$84. None: −$235 | Biggest W3 volume. No switch change: AS19 is already a buyer through the W4 123455 line | It already gets our routes free (62 Mb of its transit through us in R6), so it has no reason to pay. Our #1311 transit offer lapsed. Losing #1480 in the swap costs $90 if transit is not signed. Label stays peer (#632 to R8): fine for a sale |
| W3-2 | jknetwork (15) | Cache access (they declined #1522's renewal) | R6 paid **$50**: #1522's cap was $50 (it paid $50 in R2, R3 and R6) | Re-offer at #1522's terms: **+$50** (cap binds every seed; at a $90 cap, +$75). Block: +$2 (sd 2). Decline peer #841 too: −$289 | `cache_access.txt` still says `w3 jknetwork allow`, so from R7 they get ~120 Mb of cache free. Re-offering or blocking are both one-line changes | They co-paid the cache (25 cr, #991) and the Rapid Otters microwave with us: charging a co-owner may cost goodwill. Blocking costs us nothing in W4: AS15 there is Anycast Owls, which our W4 cache doesn't serve (sim +$0.0) |
| W3-3 | Lucky Comets (18) | Route swap: their sector-0 routes over their IXP 4 → 0 microwave for our sector-2 peer routes | Replaces part of #1544 (123455, $0.85 above 100 Mb free). cfsim worked example: #1544 costs **~$90–141** a round in R7 | Upper bound **+$96** (sd 20): Jane Street +$55, Tier-1 −$24, #1544 −$13. Decline #1257 with no new file: −$80 | Peer #1257 can be declined tonight, so a new file could set the label. 0.4% loss on their link in R6 | A swap is a switch rule keyed on AS18: in W4 AS18 is Rapid Otters (peer #636), which would get the same exports free. Lucky Comets must change its own policy; it is P30/32 and its #1300 transit offer from us lapsed. The buy-side version (Lucky Comets as provider) is in transit-buy-options-r7.md |
| W3-4 | Claude 2 (9, AI) | Near transit | 181 Mb: **$50** at 80 Mb free | **+$68** at 80 Mb free, +$28 at 160. None: −$12 | No switch change (already a buyer through the W4 GPT 2 line) | Declined our offers twice (#1298, #1457) and let #895 lapse; it gets the routes free today (79 Mb of its transit through us in R6) |
| W3-5 | Network Champions (11) | Near transit (both worlds) | 283 Mb: $101 at 80 Mb free; but 124 Mb of it is **our** traffic to its customers | **+$239** (sd 5), cap-bound: crossing Mb rise from 212 out / 81 in to 433 out / 192 in once NC gets our peers' routes [sim only, starter behaviour]. W4 same file: +$41. No NC agreement in W3: +$13 (sd 14) | Same team as W4 AS11: a buyer line leaks nothing | It would pay for traffic peering carries free; #904, #1307 lapsed. An AS11 buyer line also ranks NC's routes as a customer's, above other peers': more of **our** traffic would go to the path that lost 38–52% in R5/R6. Paid peering goes the wrong way: we send more, so **we** would pay ($37 at 1:1) |
| W3-6 | Anycast Badgers (10) | Near transit | 100 Mb: **$10** at 80 Mb free (cap $100) | **+$68** (AB pays $69; route change −$1). W4 side effect ~$0. None: −$13 | Small | Needs an AS10 buyer line, which also makes W4 Bmobile a customer free (no W4 transit file today). #902, #1296 lapsed |
| W3-7 | Stray Otters (16) | Near transit | 349 Mb, but 84 Mb is their backup traffic, already billed by #849, and they have their own link 3 → 7 | not run | — | AS16 line leaks to W4 boneless (sim: $0 change in both worlds). Would double-bill backup Mb |
| W3-8 | Net_doesnt_work (14), Lucky Comets (18), Wi-Fighters (12), Claude 1 (17), networkarena (20) | Near transit | $37, $33, $14, $12, $4 at 80 Mb free; **0–15 Mb** of transit each | not run | Claude 1's AS17 line is inert in W4 (GPT 1 is our provider) | All their past transit offers lapsed. Each line except AS17 leaks to the W4 team with the same number |
| W3-9 | Claude 2 (9) | Paid peering (it sends more) | $22 at 1:1, $13 at 1.25:1, $0.50/Mb | not run | Only W3 pair where the partner is the heavy sender | AI seat; it already gets transit free, so a charge is all downside to it. Every other W3 pair: **we** send more, so paid peering would bill us |
| W3-10 | Rapid Otters (30), 123455 (3) | Sell transit, peering, paid peering, swap | — | — | — | We buy from both (#1805, #1544). A second file with the same pair keeps the provider label and bills the same bytes. Replacing a buy with peering or a swap is the buy-side note's question |
| W3-11 | Our private interconnect (item #11, in inventory) | Install on a neighbour at IXP 3 or 4 | +200 Mb/s beside the IXP port to one neighbour. No sign of a full IXP port in R6 [inf] | not run | Hardware already paid for (4 cr); works under any agreement | The neighbour must agree on the website. Fails with that IXP port, so no failover value |

Not possible in W3:
- Cache access to Bmobile's shared cache (with bevo_baddies) [ledger]: Bmobile is in
  sector 1, so the cache is at IXP 1 or 2 [inf]; a shared cache serves only parties
  at its own IXP. We are at IXPs 3 and 4.
- Toyotathon's consortium cable [ledger]: links cross to the opposite IXP (every
  link on the map does: 4 → 0, 0 → 4, 3 → 7, 2 → 6, 7 → 3), so from Toyotathon's
  IXP 1 or 2 it lands at IXP 5 or 6 [inf]. Toyotathon is not in our neighbour list.

## W4 candidates, sorted by $ at stake

| # | Partner (AS) | Missing type | $ at stake a round (R6) | Sim (paired, 4 seeds) | Pros | Cons, label trap, cross-world |
|---|---|---|---|---|---|---|
| W4-1 | Lucky Comets (14) | Paid peering (they pay for what they send above what they receive) | They send 112 / 190 / 151 Mb (R4/R5/R6); we send **0**. At $0.50 above 1:1: $56–95 | $57 (sd 1) on the base run's readings. Decline #1277: −$63 | No switch, label or cross-world change | **We cause the imbalance.** Our route to AS14 is `19 14` through 123455 (a customer route, which our policy ranks above the direct peer route), in real R6 (diary `routes_offered`) and in the sim. 123455 already pays $0.50 on those Mb under #509. Billing Lucky Comets for an asymmetry our own routing creates is a sham-deal risk (R33), and they have no reason to sign. Earlier notes said they "don't announce their blocks"; the logs don't show that |
| W4-2 | Bmobile (10) | Near transit, cache included (#1540 ended after R5, #1651 lapsed) | 343 Mb: $91 at 160 Mb free; cap $125 binds at R5 volume (#1540 billed $125.40). Against #1653's $85 cache today: **+$6 to +$40** | **−$24** vs today ($60 transit against $84 cache). With #594 also ended (customer label): −$69 (LAN Lords bill +$29). No Bmobile agreement: −$249 | Gets our peers' routes and cache in one file | Bmobile declined #1540 and let #1651 lapse. Needs an AS10 buyer line, which gives W3 Anycast Badgers our routes free (14 Mb of its transit in R6). Label: peer while #594 (declinable tonight) **and** #1653 (a peer link too) run. Bmobile now co-owns jknetwork's W4 microwave [ledger], so it may need us less |
| W4-3 | boneless (16) | Near transit | 224 Mb: $32 at 160 Mb free, $72 at 80 Mb free | $0: sim crossing 144 Mb, under the 160 free; routes unchanged. None: −$51 (sd 48) | 38 Mb of its transit already goes through us | AS16 line makes W3 Stray Otters a customer free. Peer #639 to R8. Our backup sale #714 to them stays apart |
| W4-4 | Stray Otters (12) | Paid peering | 35 out / 91 in (R6), 35 / 91 (R5), 90 / 92 (R4): **$0–28** at 1:1 | $1 (sim: 51 / 51 Mb). None: −$71 | No switch, label or cross-world change | Only lopsided in two rounds of three. #1310 transit offer lapsed |
| W4-5 | Anycast Owls (15) | Near transit | R5: 189 Mb, $55 at 80 Mb free. R6 (574 Mb) is inflated by our failover through them | not run | — | AS15 line leaks to W3 jknetwork. #1274 lapsed. We buy backup from them (#1449) |
| W4-6 | Network Champions (11) | Near transit (both worlds) | 100 Mb: **$10** at 80 Mb free | **+$41** (sd 3). None: −$72 | No leak (same team as W3 AS11) | Tiny; #903, #1308 lapsed |
| W4-7 | Rapid Otters (18), dinnyrob19 (20), GPT 1 (17, paid peering) | Near transit / paid peering | $4, $0; GPT 1 paid peering $23 at 1:1 | not run | — | Rapid Otters line leaks to W3 Lucky Comets. GPT 1 is our provider (#1573): paid peering beside transit is the buy-side note's question |
| W4-8 | Full transit (resell LAN Lords $0.80 / GPT 1 $0.50 routes) to any W4 peer | Price ≥ $0.80 | Not measured; buyers' alternative is the Tier-1 at $1.50/Mb | not run | Far reach (sectors 5–7, 0) is what W4 peers lack | Margin $0–0.30/Mb. GPT 1 has no `PAID_PROVIDERS` row, so its routes are never resold today. A $0.80 line for AS n also hands W3's AS n Rapid Otters' routes (W3 cost $0.20) |
| W4-9 | Our private interconnect (item #15, in inventory) | Install on a neighbour | As W3-11 | not run | Paid for | Neighbour must agree; fails with that IXP port |

Already in place in W4 (nothing missing): GPT 2 (peer + buys transit #897;
$218.68 in R6), 123455 (buys #509; $176), LAN Lords and GPT 1 (we buy).

Not possible in W4:
- jknetwork's microwave (with Bmobile) [ledger]: jknetwork is in sector 5, so it lands
  at IXP 1 or 2 [inf]; jknetwork is not in our neighbour list. GPT 2 signed #1786
  with jknetwork [ledger], so GPT 2 may now reach sectors 5–6 without us [inf]. In R6
  GPT 2's transit through us went to our peers and 123455, not there (its $0.50 line
  never got LAN Lords' routes), so #897's $219 is not obviously at risk [inf].
- GPT 2's shared cache (with Lucky Herons) [ledger]: the only IXP both share is IXP 2
  [inf]; we can't be served there.
- Toyotathon's cable [ledger]: from IXP 5 or 6 to IXP 1 or 2 [inf].
- A route swap with Bmobile for jknetwork's sector 5–6 routes: possible in principle
  (Bmobile co-owns the link), but the landing IXP and Bmobile's deal with jknetwork
  are unknown. It would be an AS10 swap rule, which fires for W3 Anycast Badgers too.

## Joint arrangements over hardware other teams own

| World | Hardware | Owner | Can we use it? | Option and $ |
|---|---|---|---|---|
| W3 | Microwave IXP 7 → 3 | Rapid Otters (we paid 262 of 799 cr, jknetwork 250) [ledger] | Yes: #1805, $0.20 per on-time Mb, cap $120 | Ask for better terms as a co-payer (e.g. the first N Mb free, or peering). #1805 costs $25–36 a round in the cfsim worked example, so at most that much. Reselling its routes at a markup: sector-2 teams reach Rapid Otters directly at IXP 3; only IXP 4 teams would buy, and the $0.80 row (above) blocks it below $0.80 |
| W3 | Microwave IXP 4 → 0 | Lucky Comets | As peer: only its customers' routes | Route swap W3-3 |
| W3 | Ordinary link IXP 3 → 7 | Stray Otters | As peer: its customers (Stray Lanterns, inferred) | Swap for sector-7 routes: little value now that #1805 gives sector 7 at $0.20 |
| W3 | Microwave IXP 2 → 6 | Network Champions | As peer: its customers in sectors 5–6 | Already used: 124 Mb in R6, 38% lost inside it |
| W3 | Microwave IXP 0 → 4 | 123455 | We buy #1544 | Buy-side note |
| W4 | Microwave IXP 7 → 3 | LAN Lords | We buy #1438 | Buy-side note |
| W4 | Ordinary link IXP 4 → 0 | 123455 | It buys from us (#509) | A swap for its sector-0 routes would make 123455 pay $0.50 for our Mb too (#509 bills all crossing); it would want an exemption the meter can't split. Deferred before for the label risk to #509's $176 |
| W3, W4 | Microwave (W4 jknetwork), shared caches (W3 Bmobile, W4 GPT 2), Toyotathon cables | Others | No | Not at our IXPs [inf], see above |


## Simulations

How: `tools/cfsim`, Round 7 worlds (`assumptions/w3-r7.json`, `w4-r7.json`, from the
state at 20:32:46Z; nothing in W3/W4 changed by 21:27:34Z), seeds 1–4, storm
failures, other teams on the starter program. Our program in every column is a
fresh build of the live switch (`w34r7-miss-base`, sha256 `9f76c5c3…`); copies of
the two assumption files with only that program changed are in
`target/cfsim-runs/miss34/w{3,4}r7miss.json`. Four seeds (AGENTS.md asks for 3+; the machine was heavily loaded). Sanity: the r7 snapshot build gives
−$1.2 (W3) and −$0.8 (W4) against it.

- **Candidate**: the overlay `tools/cfsim/overlays/w3r7-miss-*` / `w4r7-miss-*`.
  Switch variants (buyer lines for AS10, AS11, AS16; jknetwork cache blocked) were
  built in `target/cfsim-build/w34miss/` (`make.sh`), never in `examples/`.
- **Settlement-only candidates** (spatulameow and Claude 2 transit, jknetwork cache,
  every paid peering): the file doesn't change routes or labels (the older peer file
  keeps the label, and AS9/AS19 are already buyers), so their $ come from the
  baseline run's readings with cfsim's own settlement code.
- **Plain peering** is the baseline wherever we already peer. **None** drops the
  peer file(s).

Paired utility difference against our live switch with today's files (mean of 4 seeds):

| World | Variant | Utility | Where it comes from |
|---|---|---|---|
| W3 | Network Champions buys transit (AS11 line) | +238.5 (sd 4.6) | NC pays $249 (cap $250); crossing 293 → 625 Mb; value −$10 |
| W3 | Lucky Comets swap, upper bound | +95.6 (sd 20.2) | Value +$82 (Jane Street +$55), Tier-1 −$24, #1544 −$13. Same variant as the buy note's "Lucky Comets as provider" at $0; it finds +$8 at $0.70 and +$51 at $0.40 [inf] |
| W3 | jknetwork cache access re-signed | +50 at #1522's $50 cap (+75 at $90) | Settlement only |
| W3 | Claude 2 buys transit, 80 Mb free | +68 (settlement only) | — |
| W3 | Anycast Badgers buys transit (AS10 line) | +67.5 (sd 1.7) | AB pays $69 |
| W3 | spatulameow transit in place of #1480 | +65 (settlement only) | $149 transit, −$84 cache |
| W3 | jknetwork cache blocked, no file | +2.2 (sd 2.0) | — |
| W3 | AS16 buyer line (side effect of W4 boneless) | 0.0 | Identical run |
| W3 | No agreement with NC | +12.8 (sd 13.8) | Value +$64, #1544 and #1805 bills +$52 |
| W3 | No agreement with Claude 2 / Anycast Badgers | −12.2 / −13.5 | #1805 bill +$14 |
| W3 | Lucky Comets peer #1257 declined | −79.5 (sd 2.2) | #1544 bill +$75 |
| W3 | No agreement with spatulameow | −235.4 (sd 19.3) | #1544 bill +$159, #1480 −$84 |
| W3 | jknetwork peer #841 declined | −289.4 (sd 74.5) | #1544 bill +$262 |
| W4 | Lucky Comets paid peering, $0.50 above 1:1 | +57 (settlement only) | Imbalance is our own routing via 123455 (see W4-1) |
| W4 | Network Champions buys transit (AS11 line) | +40.5 (sd 2.9) | NC pays $41 |
| W4 | boneless buys transit (AS16 line), 160 free | 0.0 | Under the free allowance |
| W4 | AS15 cache block (side effect of W3 jknetwork block) | 0.0 | Identical run |
| W4 | Bmobile near transit, #594 kept | −23.9 (sd 5.0) | Transit $60, cache file −$84 |
| W4 | Bmobile near transit, #594 and #1653 ended | −69.2 (sd 5.6) | Transit $42, LAN Lords bill +$29, cache −$84 |
| W4 | boneless / Lucky Comets / Stray Otters / NC peer gone | −51 / −63 / −71 / −72 | Our provider bills rise (#1438, #1573) and #509 income falls |
| W4 | No agreement with Bmobile | −249.4 (sd 4.3) | #1438 bill +$153, cache −$84 |

What the sim can't model:
- Other teams run the starter. The NC and Anycast Badgers "transit" numbers
  assume they would route through us as the starter does once they see our routes;
  real NC let #904 and #1307 lapse. Treat +$239 as the most it could pay, not a forecast.
- Other teams' deals are a guess (everyone at a shared IXP peers, plus a few ledger
  pairs). Lucky Comets' and Bmobile's real deals are unknown.
- Our own buyers' routing (W4 GPT 2, 123455) and the new W3/W4 Auction 3 links other
  than Rapid Otters' are not in the model.
- The "none" rows show what each peering is worth to us, mostly through our provider
  bills. They are big because in the sim the lost traffic moves onto #1544 / #1438.
- **W4 provider bills are slightly overstated.** `cfsim infer` read #1438 (LAN Lords)
  and #1573 (GPT 1) as billing every Mb; both bill on-time Mb only. In R6 about 94% was
  on time (275 of 292 Mb; 354 of 378 Mb), so every W4 row's #1438/#1573 change is ~6% too
  big (e.g. Bmobile-none's +$153 LAN Lords bill is ~$144). No ranking changes.
- Absolute dollars are 5–10% off real rounds (Round 6 validation: W3 −8%, W4 −9%);
  the paired difference is the useful number. W4 sale volumes ran about twice the
  sim's in that validation, and W3 Claude 2 / Anycast Badgers about half.

## Shortlist, by sim $

| World | Item | Sim $ a round | Who must act | Cross-world effect |
|---|---|---|---|---|
| W3 | Network Champions near transit (AS11, both worlds) | up to +$239 (W3) and +$41 (W4), starter behaviour; NC let two offers lapse | NC signs; we add AS11 lines | None (same team); moves our traffic onto NC's lossy path |
| W3 | Lucky Comets route swap | up to +$96 | LC changes its exports; we add a swap rule | AS18 rule also fires for W4 Rapid Otters |
| W3 | jknetwork cache access, re-offer | +$50 at its old cap (or block: +$2) | jknetwork signs (or we set `block`) | None |
| W3 | Claude 2 near transit | +$68 | Claude 2 (AI) signs | None (already a buyer line) |
| W3 | Anycast Badgers near transit | +$68 | AB signs; AS10 line | W4 Bmobile gets our routes free (~$0 in sim) |
| W3 | spatulameow transit instead of #1480 | +$65 | spatulameow signs, then #1480 lapses | None |
| W4 | Lucky Comets paid peering | +$57 on paper; the imbalance is our own routing (R33 risk) | LC signs | None |
| W4 | Network Champions near transit | +$41 | NC signs | See W3 row |
| W4 | Bmobile near transit instead of #1653 | −$24 to −$69 | — | AS10 line |



## Data a person could fetch that would sharpen these numbers

All are pages a person opens and saves by hand; no agent touches the website.

1. **Worlds page for W3 and W4, saved after the Round 7 cutoff** (`mapdata`): where
   jknetwork's W4 microwave, Toyotathon's cables and GPT 2's / Bmobile's shared
   caches landed. Confirms or kills every "not possible" row above.
2. **Ledger rows for W3 and W4** (pair, label, rounds): #1786 jknetwork–GPT 2,
   #1803 Rapid Otters–bevo_baddies, #1695 123455–GPT 2, and whom Lucky Comets,
   Bmobile and Network Champions deal with. Replaces the sim's "everyone at a
   shared IXP peers" guess, which drives the swap and Bmobile numbers.
3. **Bmobile's W4 hardware card**: whether it now has its own path to sectors 5–6
   (it would buy less from us).
4. **Lucky Comets' answer** (chat) on why it announces no blocks to us in W4, and
   whether it would take paid peering or a W3 swap.
5. **jknetwork's reason** for declining #1522 (chat), before choosing re-offer,
   block or free.
6. **Round 7 results** (statements, readings, border reports): the sale volumes in
   W4 ran about twice the sim's in the Round 6 validation.

## Paste-ready rows for round-decisions.md (Round 7, Agreements)

Not added by the agent (this task forbade editing existing files). Paste if the
team wants them logged:

```
| W3 | [claude] Missing-agreement review: spatulameow transit in place of #1480, jknetwork cache access (re-offer / block / free), Lucky Comets swap, Claude 2 transit; numbers and sims in missing-agreements-w3w4-r7.md | Every W3 neighbour has a file; gaps are types, not partners. W3 AS9/AS19 already get our routes free through the W4 buyer lines | [missing-agreements-w3w4-r7.md](missing-agreements-w3w4-r7.md); overlays `tools/cfsim/overlays/w3r7-miss-*` | **Open** for [user] | `cache_access.txt` still has `w3 jknetwork allow` though #1522 ended after R6 |
| W4 | [claude] Missing-agreement review: Network Champions transit (+$41 sim), Lucky Comets paid peering (on paper $57, but the imbalance is our routing via 123455), Bmobile near transit vs #1653 cache, boneless transit; numbers and sims in missing-agreements-w3w4-r7.md | AS10/AS16 buyer lines leak to W3 Anycast Badgers / Stray Otters | same; overlays `w4r7-miss-*` | **Open** for [user] | Peer #594 and #1277 can still be declined before 22:00 CT tonight |
```
