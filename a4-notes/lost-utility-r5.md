# Lost utility in Round 5, and what Rounds 6–9 can recover

Written 2026-12-02 from `runs/statement-wN-r5.json`, `readings-wN-r5.csv` and
`replay-wN-r5.simlog`, with agreements from `runs/state.json` (read API
`as_of` 2026-12-02T23:00:19Z, 5 h before the Round 6 cutoff at 04:00Z). This
is an independent check of [money-audit-r5.md](money-audit-r5.md). Figures
are one round, in dollars. [inf] marks an inference that the data does not
show directly. Check every number on the website before clicking.

Method: home loss = (offered − on-time Mb) × price, split using the replay.
"No route" is outbound Policy drops at the steady per-second rate.
"Failure" is the excess drops in the seconds when links were down (W1:
crossing at 0.9–2.2 s and an IXP port at 5.7–7.2 s; W2: two links; W4:
crossing at 6.0–7.3 s; W3: none). Company loss assumes our q rises to 0.97
while the other three ASes' Σq² stays fixed. Points = $ ÷ ((par − floor)/100),
using Round 5's par and floor (W1 24.3, W2 27.0, W3 29.3, W4 26.8 $/pt),
which move each round.

## Per world: Round 5 losses by bucket ($)

| Bucket | W1 | W2 | W3 | W4 |
|---|---|---|---|---|
| Home Web+Video, no route (Policy drop) | 68 (Silent Falcons 37, AS19/AS20 30) | 53 (Silent Falcons 37, Net_doesnt_work 16) | 168 (11 far ASes) | 293 (19 far ASes) |
| Home, failure windows | 78 | 82 | 0 | 20 WV + 50 Calls |
| Home, rest [inf] | 223: loss after the border, inbound that never arrived | 244: GPT 1 path loses 84 Mb out | 297: far ASes' inbound ~108, NC path loss ~93 | 187: far ASes' inbound ~169 |
| Home Calls late over the Tier-1 | 318 (all network AS8) | 10 | 0 | 10 |
| Companies Amazon+Netflix+Zoom vs q 0.97 | 210–282 (q 0.70; network gap) | 0 | 0 | 10 |
| Tier-1 fee for other teams' traffic | 223 (network 124, SF 50, AS20 23) | 100 (SF 50, NDW 22) | 108 (far 88) | 186 (far 180) |
| Tier-1 fee for external content (cache-bound) | 269 | 159 | 268 | 268 |
| Settlements paid for nothing | 0 | 0 | 0 | 70 (#1278 $46, #1438 $24) |
| **Lost, excl. external content** | **~1,170** | **~490** | **~570** | **~830** |
| Recoverable per round, realistic (EV) | ~$300 from R7 | ~$40 | ~$130 from R7 | ~$210 |
| **Recoverable R6–R9 (EV)** | **~$930 (38 pt), low** | **~$150 (6 pt), low** | **~$400 (14 pt), medium** | **~$850 (32 pt), medium** |
| Ceiling if every deal lands | ~$3,000 | ~$600 | ~$900 | ~$2,000 |

Jane Street is left out of the table. Our q is 0.23, 0.46, 0.40 and 0.31,
and the other ASes are weak too: W1's others have Σq² = 0.13. At q 0.5
we'd gain $291, $25, $79 and $143 a round. But Trading needs paths under
30 ms; transit doesn't provide them, so this doesn't count as recoverable.
The W4 cable might [inf].

W4 fell $246 from Round 4 to Round 5 mostly because sector-mates
improved. Our Jane Street share went 250 → 130 and Zoom 573 → 448 at the
same q, so our position is falling, not just our traffic.

## Per agreement: what each paid agreement cost and returned (Round 5)

| W | # | Partner | Paid | Mb billed | Returns | Verdict |
|---|---|---|---|---|---|---|
| W1 | 1139 | Network Champions | 234 | 292.6 on-time | Only route to sector 6; 84–87% on time out | Keep; #1422 is the substitute [inf] |
| W2 | 1273 | GPT 1 | 136 | 208.8 on-time | Delivers 59% out (lost 84 Mb); nets $0.21/Mb sent | Keep |
| W2 | 434 | 123455 | 124 | 145.6 (every Mb, incl. 3.8 late Trading) | Nets ~$15 in home value, plus the fee on 59 Mb in if it would otherwise take the Tier-1 | Keep; ask for per-on-time or $0.50 |
| W2 | 498 | RedBull | 81 | 95.6, inbound only | +$9 vs drop; +$62 vs Tier-1; 4.1 Mb on-time Trading | Keep |
| W2 | 1270 | bevo backup | 46 | 43 Mb returned (failure) | ~$71 saved | Keep (partner's area) |
| W4 | 1449 | Anycast Owls backup | 44 | 39 Mb returned (failure) | ~$85 saved (1.36 Mb Calls) | Keep (partner's area) |
| W4 | 1278 | Rapid Otters | 46 | 92.3 on-time | **Nothing**: peer #636 beside it, only AS18's own routes | Already declined; saves $46 a round from R6 |
| W4 | 1438 | LAN Lords | 24 | 29.5 on-time | **Nothing**: peer #1101 beside it, route to AS30 only | Decline #1101 (or #1438) tonight |
| W3 | 1544 | 123455 | 0 | 58.7 (< 100 free) | Nothing yet: #1060 beside it, route to AS3 only | Routes from R7 [inf] |

I checked the label trap in `routes_offered.csv` (`a4_diary`), not just
taken from the audit. In W4, AS30, AS17 (GPT 1) and AS18 offer only their
own prefix, each as `peer`. In W3, AS3 does the same. Income in Round 5 was
$148, $256, $231 and $543.

## Top recoverable items, ranked by expected $ over Rounds 6–9

| # | Item | $/round | Rounds | EV total | Conf. | Fix | Effort |
|---|---|---|---|---|---|---|---|
| 1 | W1 peering with network (#1602 open): companies +210–280, Calls +~300, Tier-1 fee −124 | ~650 | 3 (R7–9) | ~600 (ceiling 1,950) | low: 5 files lapsed | Agreement; sign #1422 first as goodwill | 3–4 |
| 2 | W4 sign GPT 1 transit #1573, decline peer #82 | −53 to +190 [inf] | 4 | ~300 | medium | Agreement, our clicks only | 1 |
| 3 | Second shared cache, W3 and W4 (Auction 3, idle credits): 0.4 × 179 Mb × $1.50 | 107 per world | 3 | ~350 for both | medium | Hardware, joint bid | 2 |
| 4 | W1 consortium cable #1422 (our 160 cr): free peering at IXP 6 can replace part of the $234 NC bill | 100–150 [audit, inf] | 3 | ~250 | medium | Hardware | 1 (plus LAN Lords) |
| 5 | W4 LAN Lords: decline #1101 so #1438 carries routes to sectors 6, 7, 0; otherwise decline #1438 | +75 [inf] or +24 sure | 4 | ~150 | medium | Agreement, our click | 1 |
| 6 | W3 123455 #1544 routes once #1060 ends (to sectors 7, 0, 1) | ~90 [inf] | 3 (4 if 123455 co-signs a cancel) | ~160 | medium | Agreement | 1–3 |
| 7 | Repair crew (Auction 3, min 121 cr) where credits are idle; Round 5 failures cost W1 ~$100, W2 ~$80, W4 ~$70 | 30–50 [inf] | 3 | ~100 per world | low (failures vary) | Hardware | 1 |
| 8 | W4 consortium cable at IXP 3: far reach plus Jane Street under 30 ms | 250–400 [audit] | 3 | ~150 | low: needs 2–3 partners | Hardware | 4 |

Smaller items:

- W1 switch: stop sending Calls over the Tier-1. Saves $11 a round ($44),
  certain, and is moot if item 1 lands.
- Silent Falcons in W1 and W2: $87 a round per world, but the odds are
  about 0.1.
- W2 #434: re-price to $0.50 per on-time Mb, saving about $50 a round.

Items 2 and 5 reach the same far ASes, and so does item 8. Their totals
don't add; after Round 6, keep whichever delivers more on time.

## Where I disagree with money-audit-r5.md

- **Agree.** All of its statement lines, the missed home money, q, Tier-1
  sources and drop tables match my recomputation to within $1. So do its
  #1459 figure (uncapped $222–223), the $107 cache figure (rules.json
  `shared_cache.share` 0.4; W2 179 → 106 Mb), and its "keep" verdicts on
  RedBull, GPT 1 W2 and NC W3. The last one I confirmed: NC is our only
  route to AS21–32 in W3.
- **Rounds.** Item 1 (network) counts 4 rounds ($2,400), but network has not
  signed #1602 five hours before the cutoff. Use 3 rounds, weighted by the
  odds, which gives about $600 expected. Its "$3,000–3,500 expected" total
  adds overlapping W4 items and partner items at full value. I get about
  $2,300 (90 points) expected.
- **W1 companies.** Holding the others fixed I get +$282; the audit's +$210
  allows for network's own q rising. Both are within the range.
- **W2 cache gate.** It drops 388.7 Mb, not 248. Subnets 75/76 add
  another 141 Mb to Burst Lanterns and bevo_baddies.
- **W4 Calls loss ($59.5).** About $50 of it is 1.8 Mb of Calls to Lucky
  Comets lost through customer 123455 in the 5–10 s epoch, during the
  crossing failure. This is not a routing fault: Lucky Comets offers us no
  route at all (peer #1277 is in force), so 123455 is the only path.
  Messaging Lucky Comets to announce their prefixes would make it direct.
- **Missed by the audit: free transit in W3.** About 424 Mb a round of
  traffic between peers crosses our W3 AS, all of it touching AS9 (Claude 2),
  AS10 (Anycast Badgers) or AS19 (spatulameow). Round 4 carried none.
  `examples/a4_switch/signed.txt` added `shared-seat-ok` lines for W4's AS9,
  AS10 and AS19 on Nov 30 (commit 4424b8d). Our seat is AS13 in both W3 and
  W4, so W3's peers with those numbers are treated as transit buyers [inf].
  That line asserts we hold no agreement with the W3 team, which is false.
  - Direct dollar cost: about $0 (only ~5 Mb of QueueFull).
  - It gives away what we are trying to sell: the planned Claude 2 near
    transit ($112 a round) is worthless while Claude 2 gets it free.
  - Any fix must keep the $543 a round that W4's buyers pay.
- **Missed by the audit: failure windows.** Round 5 failures cost W1 about
  $100 (no backup in W1), W2 about $80 and W4 about $70. Backup deals are the
  partner's; the repair crew is item 7.
- **Missed by the audit: dollars wasted on agreements.** In Round 5, #1278
  ($46) and #1438 ($24) paid for traffic that free peering already carried.
  #1278 is declined; #1101 and #1438 are both still renewing as of 23:00Z.

## Reproduce

Run the audit's "Reproduce" commands for each world (our AS 5, 29, 13, 13).
Then:

- run `transit.py W.jsonl AS` on Rounds 5 and 4 in W3;
- run `in_drops.py W.jsonl AS t0 t1` with the failure window;
- use `a4_diary` `routes_offered.csv` to read `rel` and `as_path` by first
  hop;
- get the per-second drop split by bucketing `PacketDropped` on our home
  apps (subnets 1, 2, 129, 130) by `int(at_ns/1e9)`.
