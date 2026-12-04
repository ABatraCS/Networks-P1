# Transit we could buy in Round 7: options with numbers

Written 2026-12-04 (Fri), before the Round 7 cutoff at 22:00 CT (2026-12-05T04:00Z).
This note gives options and numbers only. The team decides. A person checks every number on the website before
clicking. Other agreements (selling, peering, cache access, swaps) are in `missing-agreements-{w1,w2,w3w4}-r7.md`.

Sources:

- **Read API** `as_of` 2026-12-04T21:24:08Z (one `na4.py state` read): seats, neighbours, our hardware, our
  agreement files and their renewal state.
- **Ledger, pasted by the user** at about 15:30 CT on Dec 4: Auction 3 winners and new Round 7 pairs.
- **Round 6 files** in `runs/`: statements, readings, border reports, switch logs (decoded diaries) and the
  W2/W3/W4 replays.
- **World maps** of 2026-11-30 (`world-maps-2026-11-30/`) for other teams' links across the ring.
- **cfsim** (`tools/cfsim`) for the comparisons in section 5.

**[inf]** marks an inferred number. Every other number is read from one of the sources above.

## Summary (details below)

| World | Largest sim gain | Largest sim loss | Money at stake |
|---|---|---|---|
| W1 | Add GPT 1 (AS25, AI) over our microwave at ~$0.50 per on-time Mb beside #1139: **+$101** (sd 6) [inf price], needs our open sale #1823 to GPT 1 withdrawn. The gain is price-driven: about $25 a round per $0.10 of GPT 1 price, so about +$64 at its W2 price of $0.65. A lower #1139 price: $65 a round per $0.10 at R6 volume | Decline #1139 with nothing in its place: −$221 (sd 16). NCH peering instead: −$143 | #1139 renews **3 rounds** (R7–R9) at $0.80; R6 cost $523. AS19/20 unreachable today. A sector-5 seller (e.g. Packet Lanterns at $0.70 [inf]) reaches them: +$58 (sd 6) |
| W2 | Silent Falcons peering +$67 / transit at $0.70 +$18 (sim). Real R6 suggests ~$87 / ~$37 [inf]. Decline #434 (123455): +$36, but sd 29 | Decline #1273 (GPT 1): −$274. Decline #498 (RedBull): −$81 in the sim, but in real R6 RedBull was never used | GPT 1 loses 32% of what we hand it (~$78 a round of home value, R6); AS10/AS27 dropped |
| W3 | Lucky Comets transit (decline peer #1257 tonight): +$8 at $0.70, +$51 at $0.40 [inf]. Gives AS24 a route and lifts Jane Street q +0.09 | Rapid Otters peering instead of #1805: −$129 | ~$94 of avoidable Tier-1 fee (R6); in R7 only AS24 is unreachable |
| W4 | No new seller adds anything. Today's two providers: in the sim, declining LAN Lords costs $342 and declining GPT 1 $374 | Lucky Comets transit: −$78 (adds no reach) | #1438 free 30 Mb: ~$24 a round. Each $0.10 off: ~$27 |

Not reachable this round in any world:

- **Toyotathon** (cables) and **jknetwork** (W2/W4 microwaves): not in our neighbour list at 21:24Z.
- Every team we peer with through R8: Network Champions and Stray Otters in W3; Claude 1/2 and 123455 in W1.

## 1. What we buy today, and what renews

All rows are from the read API (`as_of` 2026-12-04T21:24:08Z). None has a renewal decline recorded, so each one
renews at tonight's cutoff unless a person declines it first.

| World | File | Seller | Terms | Term after renewal | R6 paid | R6 billed Mb |
|---|---|---|---|---|---|---|
| W1 | #1139 | Network Champions (AS27) | $0.80 per on-time Mb, cap $600 | **3 rounds, R7–R9** | $522.56 | 653.2 on time (749.4 crossed) |
| W2 | #1273 | GPT 1 (AS1, AI) | $0.65 per on-time Mb, cap $200 | 1 round | $163.12 | 251.0 on time (352.6 crossed) |
| W2 | #434 | 123455 (AS19) | $0.85 per Mb crossed; $10 back if under 70% on time; cap $800 | 1 round | $258.33 | 303.9 crossed |
| W2 | #498 | RedBull (AS14) | $0.85 per Mb crossed, cap $300 | **2 rounds, R7–R8** | $40.12 | 47.2 crossed |
| W3 | #1544 | 123455 (AS3) | $0.85 per Mb above 100 Mb free, cap $800 | 1 round | $0 | 76.5 crossed (inside the free 100) |
| W3 | #1805 | Rapid Otters (AS30) | $0.20 per on-time Mb, cap $120 | new, R7 only, then renews | — | — |
| W4 | #1438 | LAN Lords (AS30) | $0.80 per on-time Mb, cap $800 | 1 round | $219.90 | 274.9 on time |
| W4 | #1573 | GPT 1 (AS17, AI) | $0.50 per on-time Mb, cap $250 | 1 round | $176.96 | 353.9 on time |

I checked the billing basis against the R6 readings. On-time Mb × price equals what was paid for #1139, #1273,
#1438 and #1573. Mb crossed × price equals it for #434 and #498. (The API's `terms` field prints all six as
"$/Mb".)

Two changes from the brief:

- **W1 #1139 renews for 3 rounds (R7–R9)**, not 1, because its term was 3 rounds.
- **W3 #1060 (123455 peering) has ended.** From R7, #1544 makes 123455 our provider, and its routes reach sectors
  0 and 1.

## 2. Money at stake: traffic on the Tier-1 or dropped for lack of a route

The Tier-1 fee is $1.50 per Mb, each way (`tier1_fee_per_mb`). Our switch drops Web and Video that could only
leave over the Tier-1, so a destination with no route loses its home pay. Its traffic towards us still arrives
over the Tier-1, and we pay the fee on it.

**External content (AS201) can't be moved by any seller.** It is 106 of 172 Tier-1 Mb in the W2 replay and 179
of 250 in W3. The W4 replay shows 179 of 302, but that replay disagrees with the W4 statement (see the note below).

| World | R6 Tier-1 Mb (fee) | Tier-1 Mb a seller could move [inf] | Destinations with no route, R6 (diary) | R6 Mb lost to them | No route in the R7 sim |
|---|---|---|---|---|---|
| W1 | 235.8 ($353.70) | ~55–65 [inf]: no W1 replay, external share assumed like W2–W4 | AS11, 19, 20 | ~15 Mb each way per AS [inf] | AS19, AS20 |
| W2 | 158.4 ($237.60) | ~52 ($79) | AS10, AS27 | Out: 52.8 Web/Video and 1 Trading dropped (replay). In: 47.6 over the Tier-1 (AS27 33.0, AS10 14.6) | none (the sim reaches 10 and 27 via RedBull, which the real R6 did not) |
| W3 | 241.8 ($362.65) | ~63 ($94) | AS1, 4, 5, 7, 8, 24, 27, 28, 30 | Out: 168 Web/Video and 5.4 Trading dropped (replay; the replay also lists 6 and 31). In: ~72 over the Tier-1 | AS24 only (123455's routes and #1805 close the rest) |
| W4 | 200.2 ($300.30) | ~21 ($32) [inf] | AS27 | ~15 Mb [inf] | none |

Per destination, our homes send about 15.4 Mb of Web/Video a round. Roughly as much comes back (replay). Here is
what a transit route at price p per on-time Mb is worth per destination [inf]:

- outbound: about 15 × (1 − p);
- inbound, moved off the Tier-1: about 15 × (1.5 − p).

That is about $13 per destination at $0.80, and $22 at $0.50.

**The W4 replay doesn't match the real round.** It shows our own traffic to 19 far ASes dropped by our switch:
293 Mb, the R5 figure. The real R6 data says otherwise:

- The R6 diary has provider routes to all of those ASes, via LAN Lords and GPT 1.
- The border report shows 132 Mb carried beyond LAN Lords and 131.5 Mb beyond GPT 1.
- The statement's on-time Web and Video is 90%, which is impossible if 293 Mb had been dropped.

So W4 numbers here come from the diary, readings and border report, not the replay.

**What this means:** after tonight's renewals, reach is nearly complete in every world. The gaps are W1 AS19 and AS20,
W2 AS10 and AS27 (real R6), W3 AS24 and W4 AS27. The money is mostly in **price and delivery
quality** of what we already buy: W1 #1139 costs $523 a round, and W2 GPT 1 loses 32% of what we hand it.

## 3. Label traps (one label per pair)

File states are from the read API, `as_of` 2026-12-04T21:24:08Z.

The platform labels a pair by its first file by id. Two traps follow:

- **We peer with the seller.** If that peering file has a lower id than the transit file, the pair stays "peer",
  and the seller passes us only its own customers' routes.
- **We sell to the seller.** One transit file each way can't coexist usefully: the first file sets the label.

A peering file **in force through R8** can't be ended before then without a cancellation both sides sign, as
#1060 showed. A file whose term ended after R6 can still be declined before tonight's cutoff.

| World | Blocked through R8 (peering in force R3/R6–R8) | Can be declined tonight | We sell to them (blocks a buy) |
|---|---|---|---|
| W1 | Claude 1 #99, Claude 2 #5, 123455 #420, boneless #610, networkarena #612, Stray Lanterns #613, Anycast Badgers #804, network #1602 | LAN Lords #1428 (peer), Bmobile #571 (peer), networkarena #676 (2nd peer) | 123455 #1459, Bmobile #1531, network #1614, bevo_baddies #1815; open offers #1816–#1831 to the six other IXP 6 teams and to eight W1 neighbours |
| W2 | bevo_baddies #330, Anycast Badgers #616, GPT 2 #617, Rapid Otters #618, spatulameow #620, Stray Otters #621, network #1604 | Packet Lanterns #264, Burst Lanterns #454 | GPT 2 #894, Rapid Otters #1542, Burst Lanterns #1616, spatulameow (cache file #1529, labelled peer) |
| W3 | Claude 1 #127/#624, Claude 2 #166/#625, Anycast Badgers #622, Wi-Fighters #627, **Network Champions #629**, networkarena #631, spatulameow #632, **Stray Otters #633** | **Lucky Comets #1257**, Net_doesnt_work #1256, networkarena #691, jknetwork #841 | spatulameow (cache #1480), Stray Otters (backup #849) |
| W4 | Stray Otters #635, Rapid Otters #636, Network Champions #637, boneless #639, Anycast Owls #640, dinnyrob19 #812, GPT 2 #813 | **Lucky Comets #1277**, Bmobile #594 | 123455 #509, GPT 2 #897, Bmobile (cache #1653, labelled peer) |

## 4. Candidate sellers, per world

"Can deal" is the API's `neighbours` list (`as_of` 21:24:08Z). It already includes our W1 microwave's far side,
IXP 6. Links across the ring are from the 2026-11-30 maps plus Auction 3.

**Toyotathon** (consortium cable in all four worlds) and **jknetwork** (microwaves in W2 and W4) appear in no
world's neighbour list. Their links can't land at our IXPs in any world, installed or not:

- Every link across the ring on the maps runs to the opposite IXP (+4): 0↔4, 1↔5, 2↔6, 3↔7.
- Toyotathon's home IXPs are 3/4 (W1), 1/2 (W2, W3) and 5/6 (W4). jknetwork's are 5/6 (W2, W4).
- Their far ends are therefore 7/0, 5/6, 5/6 and 1/2, never ours (W1 1/2, W2 7/0, W3/W4 3/4).
- W4 #1786 (jknetwork–GPT 2) fits a landing at IXP 2.

We can't buy from them directly. (W3 jknetwork is a sector-mate, but the W3 microwave belongs to Rapid Otters.)

Prices that other teams charge each other are not in the API. Each price below is what that team offered or sold
**to us**, in any world. A price from another world is marked [inf].

R6 quality is from `border-wN-r6.csv`:

- **Lost:** the share of what we handed them that was lost inside their network.
- **Video ms:** how long they held our Video, against their average for everyone else.

### W1 (AS5, sector 1; IXPs 1 and 2; our microwave IXP 2 → IXP 6 from R7)

| Seller | Where we meet | Reach it adds | Known price | R6 quality | Trap |
|---|---|---|---|---|---|
| **Network Champions** (AS27, s6), today's provider | IXP 2 (its link 6 → 2), and IXP 6 over our microwave | Sectors 5, 6 and 7: in R6, provider routes to 18, 21–28 and 30–32 | $0.80 per on-time Mb (#1139); our $0.70 counter (#1233) was never resolved | 398 Mb handed; 12.6% lost; Video 30.9 ms (others 19.7) | None. Renews R7–R9 |
| **GPT 1** (AS25, s6, AI) | IXP 6 over our microwave | Sector 6 and what it hears at IXP 6/7 [inf]. No link across the ring | $0.50 (W4 #1573) or $0.65 (W2 #1273) per on-time Mb [inf] | No W1 link in R6. W4: 0% lost. W2: 32% lost (congested) | **Our open sale offer #1823 to GPT 1.** If it signs, GPT 1 is our customer. Withdraw #1823 before offering a buy |
| **123455** (AS3, s0) | IXP 1 | Its link 0 → 4 lands at IXP 4, next to AS19 and AS20, our only unrouted W1 destinations. Sector-5 teams reach them too, at IXP 5 | $0.85 (#863, R2, withdrawn) | 614 Mb handed; 2.2% lost; held our Video 138.6 ms (others 50.8) | **Blocked**: peer #420 in force to R8, and it buys from us (#1459) |
| Claude 1 / Claude 2 (AS1/AS9, AI) | IXP 1 / IXP 2 | Nothing across the ring | $0.25 per Mb (Claude 1, R2 #1122); $0.20 offers in R1 | 0% lost | **Blocked**: peers #99 and #5 to R8 |
| LAN Lords (AS10, s2) | IXP 2 | No link across the ring in W1 | $0.25/Mb paid peering (#1266, R3) | 0% lost (via peering) | Peer #1428 (can decline tonight). Our open sale #1828 |
| Silent Falcons (AS11, s2) | IXP 2 | Co-paid Toyotathon's cable and peers with Toyotathon (#1669, R7–9). Its reach depends on that deal [inf] | None known | No link | Our open sale #1830. Has never answered us |
| Sector 5/6 teams (Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, Lucky Comets, bevo_baddies) | IXP 6 over our microwave | None owns a W1 link across the ring. The sector-5 teams also sit at IXP 5, which gives a route to **AS19/AS20** (sim, AS22: +$58) | — | — | We sell to them (#1815 signed; #1816–#1822 open) |

### W2 (AS29, sector 7; IXPs 7 and 0)

| Seller | Where we meet | Reach it adds | Known price | R6 quality | Trap |
|---|---|---|---|---|---|
| **GPT 1** (AS1, s0, AI), today | IXP 0 | Microwave 0 → 4. R6 provider routes to 14 ASes (sectors 1–5) | $0.65 per on-time Mb (#1273) | 240 Mb handed; **32.3% lost** (77.6 Mb; queues full); Video 40 ms (others 33) | None |
| **123455** (AS19, s4), today | IXP 0 (its link 4 → 0) | R6 routes to 13, 16, 18, 19, 22, 23 | $0.85 per Mb crossed (#434) | 155 Mb handed; 0.2% lost; Video 39 ms (others 22.7) | None |
| **RedBull** (AS14, s3), today | IXP 7 (its microwave 3 → 7) | Sectors 2–4; the sim adds 10 and 27 via RedBull | $0.85 per Mb crossed (#498); asked $1.20 in R2 (#854), sold at $0.80 (#918) | Paid $40.12 for 47 Mb (inbound) | None. Last resort in our switch. Renews R7–R8 |
| **Silent Falcons** (AS27, s6) | IXP 7 | Its own blocks (37 Mb of Web/Video dropped in R6, 33 Mb inbound over the Tier-1). Toyotathon cable partner [inf] | None known | No link | None (no file). Peering offer #1605 unsigned |
| network, GPT 2, Rapid Otters, spatulameow, Stray Otters, Anycast Badgers, bevo_baddies | IXP 7 / 0 | — | — | — | **Blocked**: peers to R8, and some buy from us |
| Packet Lanterns (AS2, s0) | IXP 0 | No link across the ring | — | 0% lost | Peer #264 (can decline tonight) |
| jknetwork (W2 microwave), Toyotathon (W2 cable) | — | — | — | — | Not in our neighbour list |

### W3 (AS13, sector 3; IXPs 3 and 4)

| Seller | Where we meet | Reach it adds | Known price | R6 quality | Trap |
|---|---|---|---|---|---|
| **123455** (AS3, s0), today | IXP 4 (its microwave 0 → 4) | From R7 (#1060 ended): sectors 0 and 1 (sim: 1, 3–8) | $0.85 per Mb above 100 Mb free (#1544) | 45 Mb handed; 0% lost; Video 34 ms (others 13.8) | None from R7 |
| **Rapid Otters** (AS30, s7), today | IXP 3 (its microwave 7 → 3, which we co-paid) | Sector 7 (sim: 27, 28, 30) | $0.20 per on-time Mb (#1805) | No R6 link | None |
| **Lucky Comets** (AS18, s4) | IXP 4 | Microwave 4 → 0: sectors 7 and 0 [inf] | $0.70 per Mb (#1135, R2) | 80 Mb handed; 0.4% lost; Video 17 ms (others 12) | **Peer #1257**: decline tonight, or a buy stays "peer" |
| Network Champions (AS11, s2) | IXP 3 | Microwave 2 → 6: sectors 5–6, **incl. AS24**, our only unrouted W3 destination | $0.80 (W1) [inf] | **38% lost** (67.7 of 178 Mb; queues full) | **Blocked**: peer #629 to R8 |
| Stray Otters (AS16, s3) | IXP 3/4 | Ordinary link 3 → 7 | — | 1.1% lost | **Blocked**: peer #633 to R8; backup #849 |
| jknetwork (AS15), Toyotathon (AS5, cable) | IXP 3/4 / — | jknetwork has no link of its own in W3. Toyotathon is not a neighbour | — | 0% lost | jknetwork: peer #841 |

### W4 (AS13, sector 3; IXPs 3 and 4)

| Seller | Where we meet | Reach it adds | Known price | R6 quality | Trap |
|---|---|---|---|---|---|
| **LAN Lords** (AS30, s7), today | IXP 3 (its microwave 7 → 3) | Sectors 7, 0 and 6: R6 routes to 1–4, 25, 26, 29–32 | $0.80 per on-time Mb (#1438) | 146 Mb handed (132 beyond them); 6.7% lost; Video 26 ms (others 15) | None |
| **GPT 1** (AS17, s4, AI), today | IXP 4 | Sectors 1 and 5: R6 routes to 5–8, 21–24, 28 | $0.50 per on-time Mb (#1573) | 166 Mb handed (131.5 beyond); 0% lost; Video 17 ms (others 8.6) | None |
| Lucky Comets (AS14, s3) | IXP 3/4 | No link across the ring in W4. Our AS27 gap: Lucky Comets peers with Silent Falcons? unknown | $0.70 (W3, R2) [inf] | Direct link barely used in R5/R6 | Peer #1277 (decline tonight) |
| 123455 (AS19, s4) | IXP 4 | Ordinary 4 → 0 | — | 0% lost | **Blocked**: buys from us (#509) |
| Rapid Otters, Network Champions, Stray Otters, boneless, Anycast Owls, dinnyrob19, GPT 2 | — | — | — | — | **Blocked**: peers to R8 |
| jknetwork (W4 microwave, with Bmobile), Toyotathon (cable) | — | — | — | — | Not in our neighbour list |

## 5. cfsim comparisons (Round 7, seeds 1–3, paired against "today")

Setup:

- World files are `tools/cfsim/assumptions/wN-r7.json`, built from state 20:32Z. Nothing that matters here changed
  by 21:24Z, apart from #1815, which the W1 overlays add.
- Our program is the R7 snapshot. W1 uses `r7-sell-mw.wasm`, which has the microwave buyer lines.
- Failures are `storm`. Other teams run the starter and peer with everyone at their IXPs.
- Overlays are `tools/cfsim/overlays/wNr7-buy-*.json`. Each one repeats that world's "today" edits:
  - W1: the microwave IXP 2 → 6, #1815, and #1139 billed on on-time Mb;
  - W2: #1273 billed on time;
  - W4: #1438 and #1573 billed on time.
- Each difference is variant minus `wNr7-buy-base` on the same seed. The sd is across the three seeds.
- "Settlements" is net money in (+ = we pay less or receive more).
- A hypothetical price is marked [inf]. The sim can't know whether the seller would sign it.

The run directories are `target/cfsim-runs/wN-r7-<label>/`. To reproduce W3, for example:

```sh
python3 tools/cfsim/cfsim.py diff tools/cfsim/assumptions/w3-r7.json \
  --overlay tools/cfsim/overlays/w3r7-buy-base.json --overlay tools/cfsim/overlays/w3r7-buy-lco.json \
  --overlay tools/cfsim/overlays/w3r7-buy-lco-p40.json --overlay tools/cfsim/overlays/w3r7-buy-no1544.json \
  --overlay tools/cfsim/overlays/w3r7-buy-123455-peer.json --overlay tools/cfsim/overlays/w3r7-buy-rot-peer.json \
  --seeds 1,2,3 --jobs 3 --routes --json out.json
```

Pair against the `-base` column, not the first one: the first column is the raw assumptions file, without the
base edits. The runs took about 25 minutes, with other agents' sims on the same machine.

### W1

Today in the sim: utility $3,486. #1139 costs $305 (real R6: $523). Tier-1: 209 Mb, $313. Jane Street q 0.40.
AS19 and AS20 have no route except in the sector-5 variant (`w1r7-buy-s5`, run separately on the same seeds).

| Variant | Utility | Value | Settlements | Tier-1 fee | Jane Street $ | Routes that change |
|---|---|---|---|---|---|---|
| Decline #1139, no NCH deal | **−221** (sd 16) | −239 | +312 | +293 (+195 Mb) | −100 | 11, 21–27 and 30–32 lose their route (28 is our customer bevo_baddies) |
| NCH plain peering instead of #1139 | **−143** (sd 14) | −185 | +311 | +270 | −60 | Only AS27 itself kept |
| **Also buy from GPT 1** (AS25, over the microwave) at $0.50 per on-time Mb [inf]; #1139 kept | **+101** (sd 6) | −2 | +103 (#1139 −$229 cheaper; GPT 1 bill $124) | 0 | +38 | 21–26 and 30–32 move from NCH to GPT 1 (same path length; the lower AS wins the tie) |
| GPT 1 at $0.50 **instead of** #1139 | +36 (sd 2) | −73 | +165 | +57 | −1 | GPT 1 covers all but 11 and 27 |
| GPT 1 plain peering; #1139 kept | +7 (sd 7) | −42 | +50 | 0 | −15 | GPT 1's own blocks only |
| **Buy from a sector-5 team** (Packet Lanterns, AS22, over the microwave to IXP 6) at $0.70 per on-time Mb [inf]; #1139 kept | **+58** (sd 6) | +25 | −15 (#1139 −$143 cheaper; AS22 bill $155) | −48 (−32 Mb) | +35 | **AS19 and AS20 get a route** (22 → 19/20); 21–24 move to AS22 |

The price of #1139, worked out by hand (the routes don't change):

- Each $0.10 off saves $38 a round at the sim's volume, or **$65 a round at the real R6 volume** (653 on-time Mb).
- At $0.60, that is $131 a round, or $392 over the 3-round renewal.

Caveats:

- The GPT 1 gain depends on GPT 1 really exporting sectors 5–7 to us over IXP 6. The sim gives it the starter
  and default peerings. In W2, the real GPT 1 lost 32% of our traffic.
- Our open sale offer #1823 to GPT 1 has a lower id. If GPT 1 signs it, the pair is labelled customer and a buy
  file does nothing. One of the two must go.
- **Any sector-5 team would do for AS19/20.** Jumbo Comets, Packet Lanterns, jknetwork and dinnyrob19 all sit at
  IXP 5 with sector 4. Each has an open sale offer from us (#1816, #1818, #1820, #1821). If it signs that, it is
  our customer, and a buy file from it does nothing.
- The GPT 1 gain is price arbitrage on a guessed price. About 248 on-time Mb move from NCH to GPT 1, so each
  $0.10 of GPT 1's price is worth about $25 a round: +$64 at $0.65 [inf].
- **Switch effect unverified.** `PAID_PROVIDERS` in `policy_rules.rs` has no W1 AS25 entry, so GPT 1's routes
  would be withheld from our transit buyers (network #1614, 123455 #1459). The W1 wasm also has a buyer line for
  AS25 (for sale offer #1823). In the sim, #1614's bill didn't change, but a real buy would need a
  `PAID_PROVIDERS` line for it.
- **The W1 sim wasm lacks network's buyer line.** `r7-sell-mw.wasm` has no line for `w1_network_full_transit`
  (#1614), so the sim treats network as a plain peer, and it gets none of NCH's routes. The real switch has the
  line (`examples/a4_switch/signed.txt`). In reality, more of network's traffic rides NCH, and #1139's bill is
  higher. Every W1 variant that moves Mb off NCH (GPT 1, sector-5 seller, a lower #1139 price) therefore
  understates its saving. Declining #1139 also costs network routes it pays us for, which the sim doesn't see.
  This is a direction, not a number.
- The on-time billing of #1139, #1273, #1438 and #1573 is set in every `wNr7-buy-*` overlay, overriding the
  assumptions files, which bill those four on every Mb (`infer` reads the API's plain "$/Mb").
- The sim halves the real #1139 bill. The real resale through network (#1614, cap $400) and 123455 (#1459, cap
  $100) adds NCH Mb that the sim doesn't fully reproduce.

### W2

Today in the sim: utility $3,427. GPT 1 #1273 hits its $200 cap (real R6: $163). #434 costs $97 (real $258).
#498 costs $135 (real $40). Tier-1: 108 Mb, $162. Jane Street q 0.48.

**The sim is kinder to two of our sellers than the real round was:**

- **GPT 1:** in the sim it loses almost nothing; in real R6 it lost 32% of what we handed it.
- **RedBull:** in the sim it is the first hop for 10 and 27 (it is last resort, but no other provider offers them). In real
  R6 our switch never chose a RedBull route (diary). We paid it $40 for 47 Mb of inbound traffic, and AS10 and
  AS27 had no route.

| Variant | Utility | Value | Settlements | Tier-1 fee | Jane Street $ | Routes that change |
|---|---|---|---|---|---|---|
| Decline #498 (RedBull; renews R7–R8 otherwise) | −81 (sd 7) | −137 | +135 | +79 | −89 | 10 and 27 lose their route (as in real R6) |
| RedBull plain peering instead of #498 | −26 (sd 8) | −82 | +135 | +79 | −35 | Same |
| Decline #434 (123455) | +36 (sd 29) | −14 | +97 | +46 | +6 | GPT 1 takes 19 and 21; 22 and 23 lose their route |
| 123455 plain peering instead of #434 | +25 (sd 14) | −25 | +97 | +46 | −2 | Same |
| Decline #1273 (GPT 1) | **−274** (sd 81) | −97 | −85 (123455 and RedBull bills rise $285) | +92 | −94 | 5–8 lose their route; the rest move to 123455/RedBull |
| GPT 1 plain peering instead of #1273 | −204 (sd 66) | −86 | −26 | +92 | −78 | Same, plus AS1 direct |
| **Buy from Silent Falcons** (AS27) at $0.70 per on-time Mb [inf] | +18 (sd 9) | +6 | +12 (RedBull bill −$62; SFA bill $50) | 0 | 0 | 27 direct instead of via RedBull |
| Silent Falcons plain peering | +67 (sd 11) | +6 | +62 | 0 | 0 | Same |

**Real R6 gives a different reading for Silent Falcons [inf]:**

- AS27 had no route in real R6: 37 Mb of Web/Video dropped, and 33 Mb inbound over the Tier-1.
- Buying at $0.70 would be worth about 37 × 0.3 + 33 × 0.8 ≈ **$37 a round**.
- Peering would be worth about 37 + 50 ≈ **$87 a round**.

The sim's numbers are smaller because it already reaches AS27 via RedBull.

Caveats:

- The #434 differences are inside the seed spread (sd 29).
- #434 also carries Burst Lanterns' resold traffic (break-even at $0.85). The sim's Burst Lanterns volume is
  well below real (R6 validation).
- 123455's 4 → 0 link is our only route to 22 and 23.

### W3

Today in the sim: utility $3,137. #1544 costs $141 (inside the sim, 123455 now carries sectors 0–1). #1805 costs
$25. Tier-1: 193 Mb, $290. Jane Street q 0.49. AS24 has no route.

| Variant | Utility | Value | Settlements | Tier-1 fee | Jane Street $ | Routes that change |
|---|---|---|---|---|---|---|
| **Buy from Lucky Comets** (AS18) at $0.70 per on-time Mb [inf; its R2 price], declining peer #1257 | +8 (sd 5) | +95 | −111 (LC bill $100) | −24 | +61 | **AS24 gets a route** (18 → 24); AS2 moves to 123455 |
| The same at $0.40 [inf] | **+51** (sd 5) | +95 | −68 (LC $57) | −24 | +61 | as above |
| Lucky Comets plain peering | 0 | — | — | — | — | Today: #1257 is peering and renews |
| Decline #1544 (123455) | +10 (sd 18) | −29 | +110 | +71 | +17 | Rapid Otters takes 1, 3, 4, 6; AS5, 7 and 8 lose their route |
| 123455 plain peering instead of #1544 | +48 (sd 11) | 0 | +119 | +71 | +36 | Same losses; 123455's own customers kept |
| Rapid Otters plain peering instead of #1805 | **−129** (sd 21) | −106 | +24 | +47 | −62 | 27 and 28 lose their route |

Caveats:

- The Lucky Comets gain is mostly Jane Street (+$61, q +0.09), the line the sim is least sure of (W3 R6 Jane
  Street: sim −$60 against real).
- #1257 can be declined before tonight's cutoff. If it isn't, a Lucky Comets buy file is labelled peer and does
  nothing until #1257's next term ends.
- 123455 has never offered free peering in W3 (we declined #1060 ourselves).
- AS2 moves to 123455 in the LC variants for a simple reason: with Lucky Comets as a provider, its route to AS2
  ties with 123455's on rank and length, and the lower AS path wins. That adds a little to #1544's bill (−$13).

### W4

Today in the sim: utility $3,406. #1438 costs $260, #1573 $165. Tier-1: 177 Mb, $266. Jane Street q 0.70.

| Variant | Utility | Value | Settlements | Tier-1 fee | Jane Street $ | Routes that change |
|---|---|---|---|---|---|---|
| Decline #1438 (LAN Lords) | **−342** (sd 17) | −330 | +247 | +259 | −206 | 1–4, 25–27 and 29–32 lose their route |
| LAN Lords plain peering instead of #1438 | −277 (sd 14) | −288 | +247 | +236 | −178 | Only AS30 itself kept |
| Decline #1573 (GPT 1) | **−374** (sd 8) | −269 | +140 | +246 | −134 | 5–8 and 21–24 lose their route |
| GPT 1 plain peering instead of #1573 | −242 (sd 5) | −209 | +155 | +189 | −108 | Only AS17 itself kept |
| Buy from Lucky Comets (AS14) at $0.70 [inf], declining peer #1277 | −78 (sd 3) | −2 | −76 | 0 | 0 | None: Lucky Comets adds no reach in W4 |

Price levers, worked out by hand:

- #1438 with the first 30 Mb free saves about $24 a round (proposed in R6, never built).
- Each $0.10 off #1438 saves about $27 a round at R6 volume (275 on-time Mb).


## 6. What the sim can't model

- **Other teams' deals.** They are a default (every two other ASes that share an IXP peer) plus a few ledger pairs.
  A seller's real route set can be smaller (W2: the sim reaches AS10 and AS27 via RedBull; the real R6 did not)
  or larger.
- **Other teams' programs.** Every other seat runs the starter. Real sellers congest (W2 GPT 1 loses 32%, W3
  Network Champions 38%), filter, throttle or drop. Since R6, race control allows dumping, blackholing and
  throttling. The sim's loss inside a seller is far below the real loss.
- **Whether a seller will sign, and at what price.** GPT 1 is an AI seat and acts on its own schedule.
- **Our own buyers' routing.** Their volumes decide how much provider traffic we resell (W1 network and 123455
  above their caps).
- **Failures** are a seeded sample, not the round's schedule.
- **Absolute dollars** are off by 5–10% against real rounds (R6 validation: W1 +5%, W2 +10%, W3 −8%, W4 −9%).
  The paired difference on the same seeds is the useful number.

## 7. Data a person could fetch to sharpen these numbers

All of these are pages a person opens and saves (or reads) by hand. None needs an agent on the website.

1. **Ledger page, every world**: each pair, label (who buys from whom), rounds and the payment per round. This
   would replace the "everyone peers" guess, and it would show what each seller charges others (no price for
   Silent Falcons, Lucky Comets or GPT 1 in W1 is known).
2. **Worlds page (`mapdata`), every world, after tonight's installs**: where Toyotathon's cables and jknetwork's
   W2/W4 microwaves land. A landing at IXP 1/2 (W1), 7/0 (W2) or 3/4 (W3/W4) adds a seller.
3. **W1 Round 6 replay** (it downloaded as 0 bytes): W1 Tier-1 traffic by source and Mb dropped per destination.
4. **Network Champions' answer** on a lower #1139 price, before the cutoff, since #1139 renews for 3 rounds.
5. **Round 7 border reports** (after results): loss inside each provider, to confirm GPT 1 W2 and the new W3
   providers.
