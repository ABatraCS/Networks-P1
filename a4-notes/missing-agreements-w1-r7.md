# World 1: agreements we don't have yet (Round 7)

Written 2026-12-04 (Fri), before the Round 7 cutoff at 22:00 CT (2026-12-05T04:00Z).
This note gives options and numbers. **The team decides.** A person checks every number on the website before
clicking.

Not covered here:
- **buying transit**: see [transit-buy-options-r7.md](transit-buy-options-r7.md);
- **backup agreements**: the partner handles those.

## Sources

- **Read API**, `as_of` **2026-12-04T21:27:33Z** (one `na4.py state` read): seats, neighbours, our hardware,
  every W1 agreement file, its renewal state and `would_have_paid`. Re-read once at **2026-12-04T23:30:57Z**
  for new signatures.
- **Ledger, pasted by the user** (Dec 4, ~15:30 CT): Auction 3 owners, new W1 pairs, R6 payments.
- **Round 6 files**: `runs/statement-w1-r6.json`, `readings-w1-r6.csv`, `border-w1-r6.csv`. The W1 R6 replay is
  missing (it downloaded as 0 bytes).
- **cfsim** (`tools/cfsim`), section 5. Overlays `tools/cfsim/overlays/w1r7-miss-*.json`.

Every money figure is per round. **[inf]** marks an inferred number. "R6 data" means the real Round 6 readings.

## 1. What we already have in W1

Read API, `as_of` 2026-12-04T23:30:57Z. Nothing below has a renewal decline, so all of it renews at tonight's
cutoff.

| Partner | AS | Where | Files in force for R7 | R6 money |
|---|---|---|---|---|
| Claude 1 (AI) | 1 | IXP 1 | peer #99 | — |
| Anycast Badgers | 2 | IXP 1 | peer #804 | — |
| 123455 | 3 | IXP 1 | peer #420; **buys** transit #1459 ($0.50 above 80 Mb free, cap $100, cache included) | +$100 (cap) |
| boneless | 4 | IXP 1 | peer #610; **buys** xring transit #1825 ($0.70 per on-time Mb above 80 Mb free, cap $400; signed 23:27Z) | new |
| Bmobile | 6 | IXP 1, 2 | peer #571; **buys** near transit #1531 ($0.50 above 160 Mb free, cap $250, cache included) | +$117.68 |
| Stray Lanterns | 7 | IXP 1, 2 | peer #613 | — |
| network | 8 | IXP 1, 2 | peer #1602 (to R8); **buys** full transit #1614 ($0.80 above 160 Mb free, cap $400); backup #1619 | +$400 (cap) |
| Claude 2 (AI) | 9 | IXP 2 | peer #5 | — |
| LAN Lords | 10 | IXP 2 | peer #1428 (1 round, renews); route swap W1-EXPORT-001/002 in our switch, no paid file | — |
| Silent Falcons | 11 | IXP 2 | **nothing** | — |
| networkarena | 12 | IXP 2 | peer #612 and peer #676 | — |
| Network Champions | 27 | IXP 2 (its link 6→2); IXP 6 by our microwave | **we buy** transit #1139 ($0.80 per on-time Mb, cap $600; renews for R7–R9) | −$522.56 |
| bevo_baddies | 28 | IXP 6 by our microwave | **buys** #1815 ($0.20 per on-time Mb, cap $120, from R7) | new |
| Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, GPT 1 (AI), Lucky Comets | 21–26 | IXP 6 by our microwave | **nothing**: #1816, #1818, #1820, #1821, #1822 open; GPT 1 replaced #1823 with its counter #1848 | — |

Our hardware (read API): microwave #203 (IXP 2 → IXP 6, 50 Mb/s, 12 ms, from R7, joint #1724 with bevo_baddies);
shared cache #90 at IXP 1 (serves only 123455 and Bmobile); **private interconnect #55, in inventory, not
installed**.

## 2. Top items, sorted by $ at stake

Changes at the second read (`as_of` **2026-12-04T23:30:57Z**):
- **boneless signed #1825** (xring transit, $0.70 per on-time Mb above 80 Mb free, cap $400, R7). It is no
  longer missing. Its `signed.txt` line (`transit w1 AS4 $0.70/Mb`) is still commented out.
- **GPT 1 countered #1823 with #1848**: $0.50 per on-time Mb, cap $100, 1 round, renews. It is signed by GPT 1
  and waits for us. GPT 1 says it declines #1823 and would sign only #1848.

"Sim" is the paired utility difference against today's status quo: the microwave, #1815 and our live buyer list.
It is the mean of seeds 1–3, with the sd in brackets (section 5). "R6" is arithmetic on the real Round 6 readings.

| # | Item | Partner | $ a round, our side | Main risk |
|---|---|---|---|---|
| 1 | Microwave transit to the **six IXP 6 teams** (#1816, #1818, #1820–#1822 open; GPT 1's counter #1848 at $0.50, cap $100, waits on us) | Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, GPT 1, Lucky Comets | Sim: all six **+$480 (18)**; one (Packet Lanterns) **+$197 (22)**. Peering instead: all six **+$202 (18)**, one **+$47 (6)**. About $280 of the all-six gain is a smaller Network Champions bill | The microwave saturates (96–99% busy with all six): our homes lose $176, and bevo_baddies pays $36 less |
| 2 | Replace #1614 with a **$0.70 tier without Network Champions' routes**, or a higher cap | network | Sim **+$321 (15)** for the $0.70 tier. At real R6 volume about **+$190** [inf]. R6: a $650 cap at $0.80 bills **+$237** | network may decline and keep #1614, which renews at the $400 cap |
| 3 | Replace #1459 with a **higher cap** ($250–350) | 123455 | R6: **+$150 to +$223** (uncapped $322.60). Not simulated | 123455 may decline: it wrote #1459 itself |
| 4 | **LAN Lords transit #1828** (open), or **paid peering** | LAN Lords | Sim transit **+$169 (22)**. Paid peering at $0.25 above 1.25:1: **+$52** (R6 and sim). No agreement at all: sim **−$38 (20)** | It gets our routes free today through the one-way swap |
| 5 | **Silent Falcons transit #1830** (open), or peering | Silent Falcons | Sim transit **+$157 (24)**; peering **+$111 (17)** | It has never answered us |
| 6 | Other open xring offers: Stray Lanterns #1831, networkarena #1829, Anycast Badgers #1824, Claude 2 #1827, Claude 1 #1826 | — | R6 `would_have_paid`: $98.90, $114.52, $61.60, $44.91, $7.67. Not re-simulated (an earlier sweep had two model errors, section 5) | Each has peering beside it, so the pair stays labelled peer |
| 7 | Bmobile: **full tier** (microwave reach) replacing near transit #1531 | Bmobile | R6: $0.70 above 160 Mb free = $164.78, against $117.68 today: **+$47** | Bmobile turned down price rises in W4 |
| 8 | Cache unbundling (Bmobile) | Bmobile | ≤ **+$60** [inf] | Same file as item 7: pick one |
| 9 | networkarena paid peering (instead of #1829) | networkarena | R6: **+$4.56** | Small |

## 3. Per partner

R6 Mb are from `readings-w1-r6.csv`, as out (us → them) / in (them → us). "Transit in" is the border report's
`announced` column: what they sent us for third parties.

**Label rule.** The kit labels a pair by its first file by id (`src/a4/mod.rs` `rel()`). On the website, an older
peer file beside a newer transit file kept the pair "peer" (W3 #1060/#1544, W4 #1101/#1438). A newer peer file
beside an older transit file has never been tested on the website [inf].

**How #1139 is billed.** #1139 bills $0.80 per **on-time** Mb (its text; R6: 653.2 on-time Mb × $0.80 = $522.56).
`tools/cfsim/assumptions/w1-r7.json` models it as every byte, so the sim's own `settle_1139` is too high. Every
sim number in this note recomputes #1139 from the run's on-time readings, as min($0.80 × Mb, $600). In the status
quo it comes to $560, under the cap.

### network (AS8): peer #1602 to R8, buys #1614 ($0.80 above 160 Mb free, cap $400), backup #1619

- **R6:** out 472.5 / in 483.3 Mb, of which 406.5 Mb was transit in. #1614 billed (955.8 − 160) × $0.80 = $636.60.
  The cap held it to $400, which left $236.60 unbilled.
- **Sim, status quo:** network crosses 1,453 Mb (real R6: 956), so the sim over-states network's volume. #1614
  pays $400 (cap) and #1139 costs us $560.
  network's resold Network Champions traffic also rides the microwave inbound (86% busy, 39 of 100 intervals over
  95%).

| Candidate | Sim, paired vs today | What changes | Traps |
|---|---|---|---|
| **$0.70 tier, no Network Champions routes** (every Mb above 160 free, cap $400) | **+$321 (15)**: #1139 −$256, still +$400 from network, Jane Street +$29, homes +$29. At real R6 volume [inf]: about 595 Mb is left once network's ~360 Mb through Network Champions goes, which bills $305 at $0.70 (−$95), while #1139 saves ~$288. Net **about +$190** | network loses the far-side routes Network Champions sells; it keeps our peers, our customers and the microwave | One transit file per pair: offer the new file, and decline #1614 only once it is signed. #1614 says "includes the routes JalebiStreet buys across the ring", so dropping its buyer line while #1614 runs breaks that line |
| Same #1614, cap $650 | R6 arithmetic **+$237**; sim uncapped bill $1,034 | Nothing on the routes | Network Champions stays at its cap |
| End #1614, keep peering #1602 (= plain peering) | **−$27 (15)** | −$400 income, −$256 Network Champions bill, +$110 value | — |
| (Switch only) keep #1614 but drop network's buyer line | **+$282 (57)** (the `oldbase` run) | Like the $0.70 tier, but network pays only $309 | Breaks #1614's text (above) |

### 123455 (AS3): peer #420 to R8, buys #1459 (its own file, $0.50 above 80 Mb free, cap $100, cache included)

- **R6:** out 614.3 / in 110.8 Mb. #1459 would bill $322.60; it paid **$100 (cap)**. 378.1 Mb of what we send
  them is transit to their customers.
- **Candidate:** a replacement with a higher cap: $250 is +$150, $300 is +$200, $350 is +$222.60 (R6 volume).
  The sim's status quo has 937 Mb crossing, so its uncapped bill is $428.80.
- **Paid peering** is not a fit: we send more, so we would be the payer ($119 at $0.25 above 1.25:1).
- **Traps:** two transit files would bill the same Mb, so decline #1459 only once the new file is signed. 123455
  held our Video at 138.6 ms in R6, against 50.8 ms for everyone else.

### LAN Lords (AS10): peer #1428 (1 round, renews); one-way swap W1-EXPORT-001/002 in our switch

- **R6:** out **0** / in 209.2 Mb, of which 170.6 Mb was transit in (to sector 0 by the swap, and to our customers).
- **Sim, status quo:** out 0 / in 206.5.

| Candidate | $ a round | Notes |
|---|---|---|
| Transit #1828 (open: $0.70 per on-time Mb above 80 Mb free, cap $400) | Sim **+$169 (22)**, of which #1828 pays $139. R6 `would_have_paid` **$77.78** | Beside #1428 the label stays peer. Needs the `transit w1 AS10 $0.70/Mb` line |
| Paid peering, $0.25 above 1.25:1 (its own 2026-11 terms; file built at `submission/paid_peering/w1_lan_lords_paid_peering.*`, cap $100) | **+$52.30** (R6), **+$51.60** (sim). At $0.50: $104.60, so the $100 cap binds | Routes unchanged. Replaces #1428 rather than sitting beside it |
| No agreement (decline #1428's renewal) | Sim **−$38 (20)** | Our traffic to LAN Lords' routes moves to Network Champions (+$40 on #1139). Their traffic into our capped customers (123455, network) earns us nothing extra |
| Plain peering (today) | 0 | — |

### Silent Falcons (AS11): no file at all

- **R6:** no link. Our traffic to AS11 goes through Network Champions (sim route `provider:27>11`). The
  transit-buy note lists AS11 as unrouted in R6.
- **Transit #1830** (open, $0.70 above 80 Mb free): sim **+$157 (24)**. #1830 pays $102 and #1139 falls $58.
- **Peering:** sim **+$111 (17)**. #1139 falls $112: our AS11 traffic leaves Network Champions. The sim doesn't
  price Silent Falcons' Toyotathon reach.
- Peering file #1603 lapsed unsigned in R6.

### The six IXP 6 teams (AS21–26), over our microwave: no file

- **R6:** no link (the microwave is new).
- Open: #1816 Jumbo Comets, #1818 Packet Lanterns, #1820 jknetwork, #1821 dinnyrob19 and #1822 Lucky Comets, each
  $0.70 per on-time Mb, cap $250. GPT 1 countered #1823 with **#1848** ($0.50, cap $100).
- [user, 2026-12-04] Decided not to peer with them. Peering numbers are given for comparison only.

| Variant (sim) | Paired vs today | Microwave busy, out / in | Lines that move |
|---|---|---|---|
| Packet Lanterns only, transit | **+$197 (22)** | 78% / 91% | #1818 pays $164.50 (cap $250 doesn't bind); #1139 −$66; homes −$33; bevo_baddies −$7 |
| Packet Lanterns only, peering | **+$47 (6)** | 64% / 90% | #1139 −$58; homes −$17 |
| All six, transit | **+$480 (18)** | **96% / 99%** (89 and 95 of 100 intervals over 95%) | six pay $58–68 each ($377); #1139 −$277; homes −$176; bevo_baddies −$36; Jane Street −$9 |
| All six, peering | **+$202 (18)** | 91% / 97% | #1139 −$283; Bmobile +$60; homes −$118. Paid peering at $0.25 above 1.25:1 would add $9–20 each, $84 in all |

- **Shared capacity:** the microwave carries 50 Mb/s (500 Mb a round each way). Our own Network Champions
  traffic, network's resold traffic, bevo_baddies and every new IXP 6 customer share it. Each customer we add
  earns less than the one before, and costs our homes and bevo_baddies' on-time share.
- **GPT 1's #1848 at $0.50, cap $100:** at the sim's single-team volume (~235 on-time Mb) it bills ~$117, so the
  $100 cap binds [inf]. With all six signed, it bills ~$41 [inf: the $0.70 sim figure × 5/7].

### Bmobile (AS6): peer #571, buys near transit #1531 ($0.50 above 160 Mb free, cap $250, cache included)

- **R6:** out 193.2 / in 202.2 Mb (395.4 Mb) → $117.68.
- **Full tier at $0.70** (microwave reach, no Network Champions routes): $164.78 at R6 volume, +$47 [needs a new
  file and buyer line].
- **Unbundled cache:** ≤ +$60 [inf]. Pick one replacement file, not both.

### Stray Lanterns, networkarena, Anycast Badgers, Claude 2, Claude 1: peering only; xring offers open

| Partner | R6 out / in Mb (transit in) | Open file | R6 `would_have_paid` | Paid peering at $0.25 above 1.25:1 (R6) |
|---|---|---|---|---|
| networkarena (AS12; two peer files, #612 and #676) | 104.6 / 149.0 (113.5) | #1829 | $114.52 | they pay $4.56 |
| Stray Lanterns (AS7) | 152.0 / 149.3 (74.6) | #1831 (160 Mb free) | $98.90 | $0 |
| Anycast Badgers (AS2) | 91.5 / 76.5 (38.2) | #1824 | $61.60 | $0 |
| Claude 2 (AS9, AI) | 66.8 / 83.5 (45.8) | #1827 | $44.91 | $0 |
| Claude 1 (AS1, AI) | 53.2 / 37.8 (0) | #1826 | $7.67 | we'd pay $1.48 |

- `would_have_paid` prices today's traffic. A signed buyer also gets our microwave routes, so it will likely send
  more [inf].
- Each pair keeps its older peer file, so the label stays peer. Our switch treats the buyer as a customer only if
  its `signed.txt` line is uncommented.

### Network Champions (AS27) and bevo_baddies (AS28)

- **Network Champions:** we buy #1139. Selling or peering beside it adds nothing: #1139 comes first by id and
  keeps the provider label [inf]. Its price is in the transit-buy note.
- **bevo_baddies:** #1815 ($0.20 per on-time Mb, cap $120) runs R7. Sim: it pays $56; it falls to $20 with all
  six IXP 6 teams signed, because the microwave fills up. A re-price at $0.70 would bring ~$197 [inf: $56 × 3.5].
  It co-paid 200 cr for the link on a $0.20 understanding.

## 4. Categories with nothing (or little) to add

### Cache access: no new candidate

- Our shared cache #90 serves only the teams in its joint bid (`docs/a4-auction-2-items.md`): 123455 and
  Bmobile at IXP 1 (read API `places`). No other team can be served, whatever it signs.
- Both already get it inside their transit files (#1459, #1531).
- What's left is **unbundling** (R6 finding E): the cache's ~120 Mb a round [inf] sits inside Bmobile's 160 Mb free
  allowance. A replacement Bmobile file that bills the cache outside the allowance is worth up to ~$60 a round
  [inf] at $0.50. 123455's cap already binds, so unbundling adds nothing there unless the cap rises too.
- GPT 2's new W1 shared cache (with jknetwork) serves only its bid's parties. We're not one, so it can't serve us.

### Route swaps

| Swap | What exists | Numbers | Notes |
|---|---|---|---|
| **LAN Lords** (W1-EXPORT-001/002) | In our switch, with only free peering #1428 behind it | R6: LAN Lords sent us 209.2 Mb (170.6 Mb of it transit), and we sent it **0 Mb** | The swap runs one way. Options are in the LAN Lords row of section 3: paid peering, transit #1828, or deleting the two entries (a switch change) |
| 123455's link IXP 0 → 4 | 123455 is our customer (#1459), so it already announces its customers' routes to us | Sim routes AS13/AS14 via 123455 | Nothing to add by a swap. Its cable lands where **AS19 and AS20** are, our only unrouted W1 destinations (see transit-buy note); routes to them would be a buy, not a swap |
| IXP 6 teams (mutual: their sector-5/6 peers for our sector-0/2 peers) | None | Not simulated | It is free transit both ways. [user, 2026-12-04] decided not to hand far teams our cross-ring routes free. Listed for completeness |
| boneless over Toyotathon's cable | None | Unknown | The landing IXP is unknown. Toyotathon is not in our neighbour list (read API), so the cable doesn't land at IXP 1 or 2. Data request in section 6 |

### Joint arrangements over hardware other teams own

| Hardware (owner) | Can it help us? |
|---|---|
| Consortium cable (Toyotathon, with Silent Falcons and boneless) | Not directly: Toyotathon isn't our neighbour. Only through boneless or Silent Falcons, as a buy (see transit-buy note) or a swap. The landing IXP is unknown |
| Shared cache (GPT 2, with jknetwork) | No. It serves only its parties |
| Network Champions' link IXP 6 → 2 | Already used through #1139 |
| 123455's link IXP 0 → 4 | Already used: 123455 is our customer |
| Rapid Otters, Stray Otters and spatulameow microwaves (IXP 3→7, 3→7, 4→0) | None lands at IXP 1, 2 or 6 |

### Our own hardware that needs a partner

- **Private interconnect #55**, in inventory, not installed (read API). It adds 200 Mb/s to one neighbour at one
  IXP, beside the 200 Mb/s port, and needs that neighbour to agree on the website.
- It helps only where an IXP port is full. The R6 data shows no port near full: network, our largest neighbour,
  carried 955.8 Mb in 10 s, about 48 Mb/s each way. Value today: about $0 [inf].

## 5. Simulation

**Setup.**
- **World:** `tools/cfsim/assumptions/w1-r7.json` (R6 world; every R6 file assumed renewed, including #1139 for
  R7–R9; network `others_isolated`; `storm` failures). Seeds 1, 2 and 3.
- **Overlays:** each one is self-contained (microwave IXP 2 → 6 + #1815 + the change), and each is paired with
  `w1r7-miss-base` on the same seed.
- **Switches:** built from the live `examples/a4_switch/signed.txt` plus the AS28 line (`r7-miss-base.wasm`), with
  per-variant buyer lines (`tools/cfsim/wasm/r7-miss-*.wasm`).
- **Microwave load:** read from our replay in each run (sim scale).
- **Paid peering:** computed afterwards from the sim's readings. Routes don't change, because the label stays
  peer.

#1139 is recomputed on on-time Mb in every row (section 3). The raw `cfsim` output, billed on bytes, is in
brackets after it.

| Overlay | Utility vs status quo (sd) [per seed] | Settlements that move | Jane Street | Microwave busy out / in |
|---|---|---|---|---|
| `base` (status quo) | 3,204.0 (raw 3,164.3) | #1139 −560, #1614 +400 (cap), #1459 +100 (cap), #1531 +67, #1815 +56 | 236.5 | 44% / 86% |
| `oldbase` (same, without network's buyer line, as `w1r7-tb-base` runs) | +281.7 (57.3) [+241 +241 +363] (raw +267) | #1139 +256, #1614 −91 | +81 | 42% / 68% |
| `net-070` | +320.7 (14.8) [+341 +307 +313] (raw +306) | #1139 +256, network still $400 | +29 | 42% / 68% |
| `net-none` | −27.2 (14.7) [−6 −38 −37] (raw −42) | #1614 −400, #1139 +256 | +81 | 42% / 68% |
| `ll-x` | +169.4 (22.1) [+158 +200 +150] (raw +170) | #1828 +139 | +10 | 44% / 86% |
| `ll-none` | −38.0 (20.2) [−10 −54 −50] (raw +2) | #1139 −40 | +1 | 42% / 86% |
| `sf-x` | +157.2 (24.3) [+183 +125 +163] (raw +99) | #1830 +102, #1139 +58 | 0 | 47% / 86% |
| `sf-peer` | +111.4 (17.0) [+123 +87 +124] (raw +3) | #1139 +112 | 0 | 47% / 86% |
| `pl-x` | +197.1 (21.7) [+227 +187 +177] (raw +132) | #1818 +165, #1139 +66, Bmobile +10, bevo_baddies −7 | −2 | 78% / 91% |
| `pl-peer` | +46.6 (6.1) [+50 +38 +52] (raw −11) | #1139 +58, Bmobile +11 | −1 | 64% / 90% |
| `ix6-x` | +480.3 (18.4) [+506 +468 +466] (raw +246) | six files +377, #1139 +277, Bmobile +53, bevo_baddies −36 | −9 | 96% / 99% |
| `ix6-peer` | +202.1 (17.6) [+223 +180 +203] (raw +103) | #1139 +283, Bmobile +60, bevo_baddies −24 | +1 | 91% / 97% |

**Not simulated (arithmetic on real R6 instead):**
- 123455's cap;
- Bmobile's tier;
- the cap-only network variant;
- paid peering. Paid peering was also computed on the sim readings, where routes don't change: LAN Lords $51.60.

**What the sim can't tell us:**
- **Other teams' deals and programs.** Every other seat runs the starter, and other pairs are guessed as "peer if
  they share an IXP". The IXP 6 teams' real alternatives (Network Champions, GPT 1 elsewhere) aren't in it.
- **How much each buyer actually sends.** In the R6 validation, network's settlement was $400 real against $238
  in the sim.
- **Absolute dollars** are 5–10% off real rounds. **The paired difference is the number to use.**
- **Sd from 3 seeds** is rough.

**Tooling findings.**
1. `tools/cfsim/assumptions/w1-r7.json` (and `w1-r6.json`, from the same `infer`) gives #1139 the bytes-based
   `transit` model. #1139 bills on-time Mb, so every W1 run overstates our Network Champions bill, and with it
   any saving from moving traffic off Network Champions. The R6 validation of W1 settlements carries the same
   error.
2. `tools/cfsim/wasm/r7-sell-*.wasm` (used by `w1r7-sell-*` and `w1r7-tb-base`) were built from
an old `signed.txt` that has **no `w1_network_full_transit` line**. Those runs model network as a plain peer.
Against our live list that is worth +$282 a round (`oldbase` above), so their absolute W1 numbers are off.

## 6. Data a person could fetch to sharpen these numbers

A person reads each of these on the website. None needs an agent there.

1. **network's answer on price and cap.** Would it sign a $0.70 tier without Network Champions' routes, or a higher
   cap at $0.80? Either one decides the largest item.
2. **123455's answer on a higher cap** ($250–350) for #1459's replacement.
3. **LAN Lords' answer.** Do they take paid peering ($0.25 above 1.25:1, their own 2026-11 terms) or transit #1828?
   And do they know we send them 0 Mb?
4. **Replies from the six IXP 6 teams** to the $0.70 offers: any counter-price. Also whether any of them already
   buys from Network Champions or GPT 1, and at what price (their alternative).
5. **Silent Falcons**: any reply at all. It has signed with Toyotathon (#1669), so it is active.
6. **Worlds page, W1, after tonight's cutoff** (the `mapdata`): where Toyotathon's consortium cable and GPT 2's
   cache are installed, and whether our microwave shows at IXP 2 → IXP 6.
7. **The W1 Round 6 replay** (it downloaded as 0 bytes). It would show what share of network's 483 Mb inbound
   transit goes to Network Champions, which is the number the network item rests on.
8. **The ledger rows for W1** (other teams' pairs and labels), to replace the sim's guess that every two other
   teams at one IXP peer.
