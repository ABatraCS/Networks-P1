# Round 7: status and handoff

Written Fri Dec 4, 17:30 CT. The Round 7 cutoff is **tonight, 22:00 CT**
(2026-12-05T04:00Z). The full decision log is the Round 7 section of
[round-decisions.md](round-decisions.md). Check every number on the website
before clicking.

## 1. Before 22:00 CT (a person clicks)

| # | What | Where |
|---|---|---|
| 1 | **Upload `submission/switch.wasm`** (sha256 `521e479a…`, built 17:45 CT) and check its dry run. It adds the buyer lines for bevo_baddies (#1815) and boneless (#1825) | Programs page |
| 1b | **GPT 1 countered #1823 with #1848**: $0.50 per on-time Mb, cap $100, 1 round. GPT 1 has signed; it waits on us. Sign, or leave #1823 open (GPT 1 says it declines #1823) | W1 agreements page |
| 2 | Install the W1 microwave (item #203) at our IXP 2 hub, facing IXP 6, if it isn't installed yet. All the W1 sales below ride on it | W1 hardware page |
| 3 | When another W1 sale file shows signed by both sides, uncomment its line in `examples/a4_switch/signed.txt`, then run `make test && make program` and upload again | — |
| 4 | Decide: add `transit w1 AS8 $0.80/Mb` to `signed.txt`? network pays us under #1614 (it hit its $400 cap in R6), but with no buyer line our switch gives it only peer routes, not the transit it pays for | `signed.txt` |
| 5 | Decide: W3 option B, one line `(13, 3)` in `LAST_RESORT_PROVIDERS` (sim: +$46 a round) | round-decisions, Switch table |

## 2. What we offered this round (W1, over our microwave)

All sent by Karmanyaah on Dec 4. Signed so far: bevo_baddies (#1815) and boneless (#1825). GPT 1 countered (#1848).

| Buyers | Price | Cap | Status |
|---|---|---|---|
| bevo_baddies (AS28) | $0.20 per on-time Mb | $120 | **Signed #1815**; line on |
| IXP 6: Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, GPT 1, Lucky Comets | $0.70 per on-time Mb | $250 | Offered; may want to negotiate |
| Near neighbours: Claude 1, Anycast Badgers, boneless, Stray Lanterns, Claude 2, LAN Lords, Silent Falcons, networkarena | $0.70 per on-time Mb, above 80 Mb free (Stray Lanterns: 160) | $400 | Offered. No Network Champions routes |

W3: we buy from Rapid Otters over their microwave (#1805, $0.20, cap $120;
we co-paid 262 cr of it).

## 3. Sim results for those offers (cfsim, 3 seeds, paired)

Details are in [counterfactual-sim.md](counterfactual-sim.md), section "W1
Round 7 sales". Our utility per round, against no sale:

- One IXP 6 buyer alone: +$185–227. bevo_baddies at $0.20: +$40.
- **All 7 microwave buyers: +$362 total.** The 50 Mb/s microwave saturates:
  each buyer pays only $65–77, and our own value falls $291.
- The near-neighbour files: +$144–219 each, +$980 for all 8. Most of that bills
  traffic their free peering carries today, so expect pushback.
- All 15 sign: +$1,510.
- The sim assumes buyers send everything we announce, so treat these figures as
  an upper bound.

## 4. Built, not yet live

- **PR #55, microwave queueing** (https://github.com/ABatraCS/Networks-P1/pull/55).
  - It ships off. Equal mode shares the microwave fairly between buyers; Price
    mode serves the higher payers first.
  - To turn it on: one line in `examples/a4_switch/src/microwave.rs`, then
    rebuild.
  - It has had no website dry run yet. Relevant because the sim shows the link
    saturating.
- **Two test failures share one cause:** the W1 LAN Lords route swap
  (`PEER_SWAP_EXPORTS` W1-EXPORT-001/002). Its own test fails on p4-main, and a
  `make test-site` routes test expects the swap not to exist. Keep the swap
  (and fix the tests), or delete it? LAN Lords never signed the paid-peering
  file.

## 5. Agents still running (results land in these files)

| Agent | Output file | Covers |
|---|---|---|

**All agents have finished** (19:00 CT); their files are in section 5b.

## 5b. Finished analyses

- [missing-agreements-w1-r7.md](missing-agreements-w1-r7.md). Top items, sim
  paired against today:
  - all six IXP 6 teams buying: +$480;
  - network moved to a $0.70 tier without Network Champions' routes: +$321;
  - 123455 cap raised to $250–350: +$150–223 (R6 arithmetic);
  - LAN Lords transit: +$169;
  - Silent Falcons transit: +$157.
- [transit-buy-options-r7.md](transit-buy-options-r7.md): who to buy transit
  from, all worlds (API 21:24Z). Sim, paired against today:
  - **W1:**
    - #1139 (Network Champions) **renews for 3 rounds, R7–R9**; each $0.10 off
      its price saves ~$65 a round, so ask for a lower price before tonight.
    - Declining it with nothing in its place: −$221.
    - Adding GPT 1 at $0.50 beside it: +$101 [inf price]. That clashes with our
      open sale #1823 to GPT 1, and would need a `PAID_PROVIDERS` line.
  - **W2:**
    - Silent Falcons peering: +$67 (transit at $0.70: +$18).
    - Keep GPT 1 #1273: declining it costs −$274.
    - #498 (RedBull) renews for R7–R8.
  - **W3:** Lucky Comets transit at $0.40: +$51 [inf]. It needs peer #1257
    declined tonight.
  - **W4:** no new seller helps. Keep #1438 and #1573 (declining costs −$342
    and −$374).
  - Toyotathon and jknetwork can't sell to us in any world: their cables don't
    land at our IXPs.
- [missing-agreements-w2-r7.md](missing-agreements-w2-r7.md): W2, sim
  against a base rebuilt from the live switch, 6 seeds:
  - bevo_baddies cache access ($0.75 × 192 Mb, cap $144): +$136;
  - bevo_baddies full transit: +$149 (but our 123455 bill rises $160);
  - Silent Falcons peering: +$60;
  - spatulameow full transit in place of cache access #1529: +$55;
  - Packet Lanterns near transit: +$23;
  - Anycast Badgers full transit: −$11 (it loses money).
  - Pattern: full transit at $0.85 resells 123455's $0.85-every-Mb routes, so
    $105–180 of each buyer's bill goes straight back out. Near transit ($0.50)
    avoids that.
  - `tools/cfsim/wasm/r7-snapshot-base.wasm` wrongly blocks Burst Lanterns'
    cache, so W2 absolute numbers built on it run ~$148 low (paired diffs are
    fine).
- [missing-agreements-w3w4-r7.md](missing-agreements-w3w4-r7.md): W3/W4
  (every neighbour already has a file; the missing items are agreement types).
  - W3 Network Champions near transit (an AS11 line, safe in both worlds): up
    to +$239. That's an upper bound, and it moves our traffic onto a lossy
    path.
  - W3 Lucky Comets route swap: up to +$96.
  - W3 Claude 2 and Anycast Badgers near transit: +$68 each. The Anycast Badgers
    line also makes W4 Bmobile a customer for free.
  - W3 spatulameow transit replacing cache file #1480: +$65.
  - **W3 jknetwork declined #1522, but `cache_access.txt` still allows them:**
    from R7 they get our cache free (they paid $50 in R6).
  - The switch's `PAID_PROVIDERS (13,30,$0.80)` row prices W3 Rapid Otters
    ($0.20 really) and W4 LAN Lords alike. AS3 (W3) and AS17 (W4) have no row.
  - Peer files that can still be declined tonight: W3 #841, #1256, #1257, #691;
    W4 #594, #1277.
- **Sim caveat:** cfsim bills Network Champions #1139 (and W2 #1273, W4 #1438,
  #1573) on every Mb instead of on-time Mb, because the API prints plain "$/Mb".
  That overstates savings from moving traffic off them. The W1 analysis
  corrected for it; the earlier sales-sim numbers (section 3) did not.

## 6. Done today (all pushed)

- Auction 3: won the W1 microwave; co-paid the W3 microwave (Rapid Otters owns
  it); lost W2 and W4. See [auction-3-table.md](auction-3-table.md) and
  [credit-balances-estimate.md](credit-balances-estimate.md).
- The counterfactual simulator, `tools/cfsim`. AGENTS.md now requires a sim
  run for every agreement we're about to propose.
- Cleanup commits:
  - cache gate: a W3/W4 block that clashes with the other world becomes allow;
  - sync_sales: any team paying us for transit keeps cache access;
  - site tabs: Trading, partner exposure, interconnect;
  - shared-cache and routing notes;
  - the Round 5 deal review.
- [tips.md](tips.md): in Round 9, don't pay providers to carry traffic from
  transit customers whose files have no on-time clause.
