# Switch: open decisions from the agreements (Round 7 cutoff and Round 8)

Written Fri Dec 4, 21:40 CT. Agreements from the read API: W1 `as_of`
2026-12-05T03:38:55Z, W2–W4 03:23:14Z. Switch tables as on `p4-main` at
42284fb2 plus the working tree. Sims are cfsim paired differences (see
[counterfactual-sim.md](counterfactual-sim.md) and the
`missing-agreements-*-r7.md` notes). A person checks every agreement on the
website before building and uploads the build.

**This machine's `submission/switch.wasm` is the Round 6 build (`53981b73`).**
Karmanyaah's `521e479a` (17:45 CT) has bevo_baddies and boneless but not
items 1–2. Rebuild here, copy the build to `~/Downloads/` with time and sha,
upload, check the dry run.

`make test` on `p4-main` (21:40 CT): 171 passed, 1 failed. The failure is
the known Round 6 one: `a_buyer_gets_every_network_its_transit_file_names`
wants `w3_123455_near_transit` back in `submission/sell/README.md`. It is not
caused by any line here, but it stops `make test && make program` at the
first step, so run `make program` on its own after checking that only this
test fails.

## A. Tonight, before 22:00 CT

### Already decided (the "uncomment once signed by both" rule)

| # | World | Change | Why |
|---|---|---|---|
| 1 | W1 | Uncomment `transit w1 AS1 $0.70/Mb` (`signed.txt`, Claude 1) | #1826 signed by both, in force R7 |
| 2 | W1 | Uncomment `transit w1 AS25` **and set it to `$0.50/Mb`**, not the `$0.70` written there | #1848 (GPT 1's counter: $0.50 per on-time Mb, cap $100) signed by both, in force R7. At $0.50 GPT 1 gets no Network Champions routes (cost $0.80). Sim with this line: +$149 (sd 5) |

### Open: the team decides

| # | World | Decision | Options | Numbers | Recommendation |
|---|---|---|---|---|---|
| 3 | W3 | 123455 (AS3, #1544, $0.85 above 100 Mb free) as last-resort provider | Add `(13, 3)` to `LAST_RESORT_PROVIDERS`, or leave | +$46 a round (sd 6; all 6 seeds +$34 to +$52). Moves destinations 1, 3, 4, 6 to Rapid Otters (#1805, $0.20). Inert in W4 (AS3 is not our neighbour there) | Add it |
| 4 | W3 | jknetwork's cache traffic: they declined #1522's renewal, but `cache_access.txt` still says `allow` | `block` (no signed file, no cache: the Bmobile/bevo_baddies rule) or `allow` | Block: +$2. It gives a Round 8 re-offer (+$50 a round) a reason to be signed. Risk: they decline peer #841 at R8 (sim −$289 a round) | Block, then message them after the cutoff |
| 5 | W1 | LAN Lords route swap `W1-EXPORT-001/002` (`PEER_SWAP_EXPORTS`) | Keep, or delete both entries and their tests | No signed file backs it: LAN Lords never signed the paid-peering file. It gives LAN Lords our sector-0 routes free, which is what open sale #1828 ($0.70) sells. Its own test fails on `p4-main`, and a `make test-site` routes test expects it gone | Leave it tonight (in every build since R4; editing tests now is the risk). Delete it for R8 unless LAN Lords signs #1828 |
| 6 | W1 | Microwave queueing (PR #55, branch `w1-microwave-queueing`) | Merge with Equal or Price mode, or leave out | Saturation in the sim needed all 7 microwave buyers; 2 have signed (bevo_baddies #1815, GPT 1 #1848). No website dry run yet | Leave out tonight; revisit for R8 if more IXP 6 buyers sign |
| 7 | W1 | Network Champions volume rate #1893 (we signed; they have not) | If they sign before 22:00: decline #1139's renewal before 22:00. The `PAID_PROVIDERS` AS27 row stays $0.80 | Above 300 Mb the marginal cost would be $0.40, so the $0.50/$0.70 buyers could get Network Champions' routes at a profit, but [user] "don't hand far teams our cross-ring routes" | No switch change; keep the $0.80 row |

Nothing else in W2–W4 needs a switch change tonight. Every buyer line and
cache line there still matches a file that renews into Round 7.

## B. For the Round 8 build (after tonight's results)

| # | World | Decision | Notes |
|---|---|---|---|
| 8 | W1 | Buyer lines for any re-offered sale that gets signed | Open offers #1816, #1818, #1820, #1821, #1822 (IXP 6), #1824, #1828–#1831 (neighbours) lapse at 22:00 if unsigned. One line per signed file, at its signed price |
| 9 | W1 | #420 (123455 peering) ends after R8 (123455 declined) | From R9 123455 is a customer only (#1459). The line `transit w1 AS3 $0.50/Mb` already covers it; no change |
| 10 | W2 | bevo_baddies cache | Stays `block` until a file is signed. Cache access: `allow`. Full transit: `allow` plus a buyer line at $0.85 |
| 11 | W2 | Burst Lanterns cache comment | #1615 ended; #1616 (full transit, cache included) keeps `allow`. Fix the comment only |
| 12 | W3 | jknetwork | If they sign a cache file: `allow` again |
| 13 | W3/W4 | `PAID_PROVIDERS (13, 30, $0.80)` prices W3 Rapid Otters ($0.20, #1805) and W4 LAN Lords ($0.80, #1438) as one row | Keep $0.80: a lower price would give the W4 $0.50 buyers (AS9, AS19) LAN Lords' routes at a loss. Fix the comment "AS30 in W3 is not our neighbour" |
| 14 | W3/W4 | No `PAID_PROVIDERS` row for W3 123455 (AS3) or W4 GPT 1 (AS17) | Their routes are never resold. W4 buyers pay $0.50 = GPT 1's $0.50: reselling breaks even. No change unless a buyer pays more |
| 15 | All | Border filter (dumping, blackholing and throttling allowed through R9) | Not built. R6: no dumping on us. Read the R7 border reports before building it |
| 16 | All | Rerun `tools/sync_sales.py` after R7 results | Its block is from R6 state. It flips W1 123455 and W2 Rapid Otters to `block` (buyer-uploaded transit files): set them back to `allow` by hand |
