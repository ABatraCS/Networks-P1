# Round 7 findings and Round 8 counterfactuals

Written 2026-12-06 from the Round 7 results. Nothing here is decided; decisions
go in [round-decisions.md](round-decisions.md). Check the website before
clicking. The Round 8 cutoff is Mon Dec 7, 22:00 CT (2026-12-08T04:00Z).

## Sources

- Read API `as_of` 2026-12-06T06:07:16Z (`runs/state-2026-12-06T0607Z.json`):
  statements, readings and border reports `runs/{statement,readings,border}-wN-r7.*`.
- Results page downloads: `runs/log-wN-r7.log`, `runs/replay-wN-r7.simlog`.
- **Not available:** other teams' agreements signed since the R7 cutoff. The
  read API shows only agreements we are party to; the Ledger page must be saved
  by a person. The sim still uses the default (every pair sharing an IXP peers)
  plus the four ledger pairs in `tools/cfsim/known/extra.json`.
- Scores: W1 120.2, W2 109.5, W3 117.2, W4 126.8.

## Summary, most interesting first

"Worth $X" is what the sim says we lose in Round 8 without the agreement (6
seeds, sd in brackets); the tables below have the detail.

1. **W1 microwave inbound loss.** 22–35% of the Web/Video that Network
   Champions, GPT 1 and bevo_baddies hand us is dropped inside our AS (R6:
   ~0%). All three arrive over our IXP 2 → IXP 6 microwave, so its inbound
   queue is the likely cause. The microwave sales still pay: #1848 (GPT 1) is
   worth $152 (7), #1815 (bevo_baddies) $105 (8). This is a switch fix, not a
   reason to drop either sale.
2. **W1 #1139 (Network Champions) now looks like a net cost.** Without it
   we'd be +$162 (9) a round: the $430 bill goes, the Tier-1 fee rises $212
   and value falls $82. The tiered offer #1893 lapsed unsigned, so #1139 runs
   at $0.80 through R9; ending it early needs both teams to sign a
   cancellation. Earlier R7 runs on other bases gave −$221 and +$114.
3. **W2 GPT 1 loses 46% of the traffic we hand it** (R6: 33%), and its delay
   doubled (70 ms against 38–40). #1273 bills only on-time Mb, but our homes
   and companies lose that traffic. The sim values #1273 at $267 (75) because
   its GPT 1 loses nothing; the real value is lower.
4. **W1 caps leave money on the table** (R7 volumes): #1459 (123455) paid
   $100 of an uncapped $313, #1614 (network) $400 of $603, #1848 (GPT 1)
   $100 of $113; #1815 at $0.20 paid $38 (at $0.70 it would hit its $120
   cap). All are 1-round files that renew, so each can be re-offered before
   the R8 cutoff. 123455 declined W1 peering #420; it ends after R8.
5. **W2 declining #434 (123455, $0.85/Mb, $210 in R7) is slightly positive:**
   +$33 (13), all 6 seeds above zero. Burst Lanterns would pay $163 less (no
   123455 routes to resell). W2 is the least accurate world (+11%).
6. **W3:** Network Champions (peer #629) drops about half of our Video, two
   rounds running (switch fix). #1805 (Rapid Otters, $28 in R7) is worth
   $212 (14); #1544 (123455), though slow, $58 (10).
7. **W4:** every agreement is clearly worth keeping: #1573 $368, #1438
   $298, #509 $246, GPT 2 $218.
8. **Backups** show about $0 in the sim. In R7 they were used: W3 #1272
   carried 76 on-time Mb for $45.60, W2 #1270 cost $44.57, and boneless paid
   us $94 under W4 #714.
9. No dumping in any world.

## Agreements in force in Round 7: what they paid

Payment = price × metered Mb in `readings-wN-r7.csv`, matched to the cent.
"On-time" files bill only on-time Mb; the others bill every byte.

| World | File | Counterparty | Terms | R7 Mb billed | R7 paid | Note |
|---|---|---|---|---|---|---|
| W1 | #1139 | Network Champions, we buy | $0.80 on-time, cap $600 | 537 on-time | −$429.89 | Locked R7–R9; tiered offer #1893 lapsed unsigned |
| W1 | #1614 | network buys | $0.80 above 160 free, cap $400 | 914 | +$400.00 | Cap binds; uncapped $603 |
| W1 | #1825 | boneless buys | $0.70 on-time above 80 free, cap $400 | 471 on-time | +$273.50 | |
| W1 | #1531 | Bmobile buys | $0.50 above 160 free, cap $250 | 445 | +$142.44 | |
| W1 | #1459 | 123455 buys | $0.50 above 80 free, cap $100 | 705 | +$100.00 | Cap binds; uncapped $313 |
| W1 | #1848 | GPT 1 buys | $0.50 on-time, cap $100 | 226 on-time | +$100.00 | Cap binds; uncapped $113 |
| W1 | #1826 | Claude 1 buys | $0.70 on-time above 80 free, cap $400 | 173 on-time | +$64.96 | |
| W1 | #1815 | bevo_baddies buys | $0.20 on-time, cap $120 | 188 on-time | +$37.68 | At $0.70 it would hit the $120 cap |
| W1 | #1619 | network, backup we buy | | | $0 | |
| W2 | #434 | 123455, we buy | $0.85/Mb, cap $800 | 247 | −$209.92 | |
| W2 | #1273 | GPT 1, we buy | $0.65 on-time, cap $200 | 216 on-time | −$140.40 | 46% of what we hand GPT 1 is lost inside it |
| W2 | #1270 | bevo_baddies, backup we buy | | | −$44.57 | Used in R7 |
| W2 | #498 | RedBull, we buy | $0.85/Mb, cap $300 | 47 | −$39.92 | Locked through R8 |
| W2 | #1616 | Burst Lanterns buys | $0.85 above 160 free, cap $400 | 439 | +$236.84 | Backup #1269 paid $0 |
| W2 | #894 | GPT 2 buys | $0.50/Mb, cap $300 | 253 | +$126.64 | |
| W2 | #1529 | spatulameow cache access | cap $90 | | +$81.84 | |
| W2 | #1542 | Rapid Otters buys | $0.50 on-time above 100 free, cap $250 | 212 on-time | +$56.04 | |
| W3 | #1544 | 123455, we buy | $0.85 above 100 free, cap $800 | 231 | −$111.72 | 23% of the pair's Mb arrived late |
| W3 | #1272 | jknetwork, backup we buy | | 76 on-time returned | −$45.60 | Used in R7 |
| W3 | #1805 | Rapid Otters, we buy | $0.20 on-time, cap $120 | 142 on-time | −$28.43 | |
| W3 | #1480 | spatulameow cache access | cap $90 | | +$90.00 | |
| W4 | #1573 | GPT 1, we buy | $0.50 on-time, cap $250 | 383 on-time | −$191.52 | |
| W4 | #1438 | LAN Lords, we buy | $0.80 on-time, cap $800 | 239 on-time | −$191.23 | |
| W4 | #509 | 123455 buys | $0.50/Mb, cap $400 | 425 | +$212.60 | |
| W4 | #897 | GPT 2 buys | $0.50/Mb, cap $300 | 404 | +$201.84 | |
| W4 | #714 | boneless, backup sale | | | +$94.34 | Used in R7 |
| W4 | #1653 | Bmobile cache access | cap $85 | | +$85.00 | |

Every 1-round file renews into R8 unless declined; no decline is recorded
except 123455's on W1 peering #420, which ends after R8. Our R7 offers that
were not signed: W1 #1816, #1818, #1820–1822, #1824, #1828–1831 lapsed;
#1823 (GPT 1) and #1827 (Claude 2) declined; #1893 (Network Champions tiered
price) lapsed.

## Border reports, Round 7

No dumping anywhere: `unannounced` is 0 in every world, ours included.

| World | Pair | Class | Lost inside the receiver | inside_ms (baseline) | R6 |
|---|---|---|---|---|---|
| W1 | Network Champions → us | Web / Video | 22% / 33% | 27 (none) | ~0% |
| W1 | GPT 1 → us | Web / Video | 16% / 35% | 26 | new pair |
| W1 | bevo_baddies → us | Web / Video | 19% / 34% | 25 | new pair |
| W2 | us → GPT 1 | Web / Video | 46% / 46% | 69–70 (38–40) | 33–34%, 38–40 ms |
| W3 | us → Network Champions | Video | 49% | 35 (29) | 53% |
| W3 | us → 123455 | Web | 0% | 47 (15) | 27 ms |

- **W1:** all three pairs arrive over our IXP 2 → IXP 6 microwave, new in R7,
  so the drops are inside us: most likely its inbound queue. The R7
  validation reproduces it: the sim's on-time share in from these three is
  0.50–0.63, against 0.65–0.69 in the real readings.
- **W2:** GPT 1 is losing nearly half of the traffic we pay it to carry, and
  it got worse from R6. #1273 bills on-time Mb only, so we do not pay for the
  lost Mb, but our homes and companies lose that traffic.
- **W3:** Network Champions (peer #629) has dropped about half of our Video in two rounds running.

## Counterfactual sim

`tools/cfsim` with the submitted R7 build (`tools/cfsim/wasm/r7-switch-ca6342b0.wasm`, sha256 `ca6342b0…`,
not committed: a copy of `~/Downloads/a4-switch-round7/r7-2147-claude1-gpt1-w3lastresort-jkblock-ca6342b0.wasm`).
Assumptions `tools/cfsim/assumptions/wN-r{7,8}.json`, re-inferred from the state
above. Hand edits: hardware carried from the committed pre-cutoff files (the
Dec 2 Worlds pages are no longer on disk); our W1 microwave added to
`known/extra.json`; W1 `others_isolated: [8]` carried; #1139, W2 #1273, W4 #1573
and #1438 set to on-time billing (their terms say `$/Mb`, R7 billed on-time).

### Validation against Round 7 (3 seeds)

| World | Real | Sim | Gap | Routes at t=0 | Main miss |
|---|---|---|---|---|---|
| W1 | 3,729 | 3,592 ± 73 | −138 (−4%) | 28 / 29 | boneless and Bmobile really sent ~2× the starter's volume |
| W2 | 3,059 | 3,402 ± 104 | +343 (+11%) | 27 / 33 | Jane Street +$187, Tier-1 −$91 (as in R6) |
| W3 | 3,072 | 3,322 ± 20 | +250 (+8%) | 32 / 32 | companies +$159; #1272 backup sign (below) |
| W4 | 3,678 | 3,532 ± 13 | −146 (−4%) | 31 / 33 | backup we sell (#714) is $0 in the sim |

Backup model: the sim lets late returns turn a backup bill into a refund to the
buyer. Real files never did (R6 W4 #1449 paid $0 where the sim refunded $42;
R7 W3 #1272 we paid $45.60 where the sim refunded $45.90). The R8 numbers
below floor backup bills we pay at $0. `cfsim.py` is unchanged.

### Round 8: what each agreement is worth (6 seeds, paired)

Base: every file renews (`wN-r8.json`), `storm` failures, R7 build. dU =
variant − base; negative means the agreement is worth keeping. Outputs:
`target/cfsim-runs/r8-wN.{txt,json}`, overlays `tools/cfsim/overlays/wNr8-*.json`.

| World | Variant | dU (sd) | Where it comes from |
|---|---|---|---|
| W1 | No #1139 (NCH transit; locked) | **+162 (9)** | bill −$430, Tier-1 fee +$212, value −$82 (Jane Street −$34) |
| W1 | No #1848 (GPT 1 buys) | −152 (7) | −$100 received, NCH bill +$58, value +$34 (less microwave load) |
| W1 | No #1815 (bevo_baddies buys) | −105 (8) | −$46 received, NCH bill +$55, value +$31 |
| W1 | No #1848 and no #1815 | −267 (10) | value +$69 |
| W1 | No backup #1619 | −3 (5) | |
| W1 | No agreement with network (#1614, #1602, #1619) | −759 (21) | rests on the `others_isolated` guess |
| W1 | No agreement with 123455 (#1459, #420) | −296 (30) | NCH bill +$139 |
| W1 | No agreement with Claude 1 / boneless / Bmobile | −248 / −216 / −236 | |
| W2 | No #1273 (GPT 1, we buy) | −267 (75) | 123455 +$233, RedBull +$117, Jane Street −$88. **The sim's GPT 1 loses nothing**, so this overstates #1273 |
| W2 | No #434 (123455, we buy) | **+33 (13)**, all 6 seeds > 0 | saves its bill; Burst Lanterns pays −$163 (no 123455 routes to resell) |
| W2 | No #498 (RedBull, locked R8) | −84 (6) | |
| W2 | No backup #1270 | 0 | |
| W2 | No agreement with GPT 2 (#894, #617) | −227 (21) | |
| W3 | No #1805 (Rapid Otters, we buy) | −212 (14) | value −$135 (Jane Street −$83), Tier-1 +$47 |
| W3 | No #1544 (123455, we buy) | −58 (10) | value −$53, Tier-1 +$94 |
| W3 | No backup #1272 / #849 | −1 / 0 | |
| W4 | No #1573 (GPT 1, we buy) | −368 (23) | value −$263, Tier-1 +$245 |
| W4 | No #1438 (LAN Lords, we buy) | −298 (9) | value −$310 (Jane Street −$202) |
| W4 | No #509 (123455 buys) | −246 (29) | |
| W4 | No agreement with GPT 2 (#897, #813) | −218 (15) | |
| W4 | No backup #1449 | 0 | |

What the sim cannot see: other teams' deals since R7 (no ledger), other
teams' programs (all run the starter: no backup use, no blackholing, so W2
GPT 1's 46% loss is absent), and the real failure schedule. Absolute dollars
are 4–11% off this round; use the paired differences. Backups we buy show
about $0 because the sampled failures rarely hit our crossing.

For sales with a peering beside them, "no agreement" drops both files. The R7
switch has a buyer line for each, and dropping only the transit file would
leave that line giving the buyer our routes free over the peering. A clean
"transit file only" comparison needs a rebuilt switch per buyer.
