# Round decision log

One section per round, newest first. Each row is one decision: what we chose,
why, where it lives (agreement file #, commit, file), and what must be undone
or revisited later. Status words: **done** (a person confirmed it on the
website), **to do** (a person still has to click), **proposed** (not yet agreed
by the team), **reverted**. API numbers carry their `as_of`; a person checks
the website before clicking.

Agents: add a row whenever a decision is made or its status changes, and move
every open "Revisit" item into the next round's section when that round starts.

## Round 9 (cutoff 2026-12-10T04:00Z, Wed 22:00 CT; last round)

Read API `as_of` 2026-12-10T00:41:18Z. Open items carried from Round 8 are in
[round-9-todo.md](round-9-todo.md).

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W4 | [user] Sign GPT 1's #2105 (we buy at $0.50 per on-time Mb, cap $200, 1 round), then decline #1573's renewal ($0.50, cap $250) ourselves | Same terms below $200; GPT 1's bills R6/R7/R8 were $176.96 / $191.52 / $186.44, so it saves $0 at past volumes but caps any rise. GPT 1 promises to decline #1573, but nothing enforces that: with both in force we would pay twice | #2105, #1573 | **done** (Karmanyaah; read API `as_of` 2026-12-10T00:57:20Z: #2105 signed by both, in force R9; #1573 in force R6–R8 only) | — |
| W2 | Burst Lanterns proposed #2174 (20:05 CT): no links, `total_credit` $144, cap $144, 2 rounds; credits up to $144 against #1616's fee ($0.85/Mb above 160 Mb, cap $400) for the R6 duplicate cache fee (#1615 + #1616 both billed in R6). Re-ask of #2017, which we declined in R8 and countered with a $72/round split that was never signed | Their claim was accepted as real in R8 (row in Round 8). R9 is the last round, so signing pays up to $144 in R9, limited to #1616's R9 fee (R8 #1616 paid us $120.70, so likely about all of it). Website `would_have_paid`: R6 we pay $144, R7 $0, R8 $0 (the R7/R8 zeros are unexplained; wasm not checked) | #2174, #1616; read API `as_of` 2026-12-10T02:08:51Z | [user] ~20:20 CT: **decline #2174** (option 3). **To do** (person): click decline on W2 Agreements | Watch #1616 until 22:00: if Burst Lanterns declines its renewal, pull their buyer line and cache access (`signed.txt`) before the cutoff, or they get our routes and cache free in R9 |
| W1 | [user] Decline GPT 1's #2107 (same as #1848 but cap $50 instead of $100), offered as a trade for a future W4 $150-cap file | #1848 paid us $87.84 in R8 (uncapped; R7 $113). Trade at R8 volume: W1 −$37.84, W4 +$36.44 → us −$1.40, gap to GPT 1 −$2.80; with #2105 ($200) instead of a $150 file, −$37.84. The $150 file did not exist and its posting was not binding | #2107; #1848 renews | **done** (Arnav declined #2107, per Karmanyaah) | — |
| W2 | [claude] sim, info for [user]: RedBull #498 alternatives (6 seeds, `w2r9-buy-redbull-*`) | On-time version +$8 (sd 5); no file −$83 (12); plain peering −$19 (9). Sim overstates #498 volume 3x vs R8 | `a4-notes/counterfactual-sim.md` "Round 9 buys" | info | — |
| W2 | [claude] sim, info for [user]: 123455 #434 alternatives (`w2r9-buy-123-*`) | $0.85 on-time version +$25 (8); no file +$36 (21); plain peering +$30 (19); both lose $163 of Burst Lanterns #1616 in the sim (overstated) | same | info | — |
| W2 | [claude] sim, info for [user]: Silent Falcons AS27 (`w2r9-buy-sf-*`) | Buy $0.50 on time +$31 (11); $0.80 +$11 (10); plain peering +$64 (13); gain is a smaller RedBull bill (27 reached directly) | same | info | — |
| W3 | [claude] sim, info for [user]: 123455 #2021 alternatives (`w3r9-buy-123-*`) | Fully on-time version +$6.5 (4); no file −$64 (10); plain peering −$42 (8) | same | info | — |
| W2 | [claude] built, to offer (person): on-time replacement for RedBull #498 | Same $0.85 per Mb both ways and $300 cap, but only on-time Mb billed; 1 round. Real readings R6/R7/R8: #498 $40.12/$39.92/$40.32, new $39.92/$39.03/$39.51. Protects against R9 blackholing (race control) | `submission/ontime/w2_jal_buys_from_redbull_ontime.{rs,wasm}`, wasm sha256 `3fb1b13e…`; `tests/a4_ontime_replacements.rs` 3/3 | **To offer (person)** | Only after both sign: decline #498's renewal (in force R3–R8, so declining stops R9), or both bill. Unsigned by ~21:45: withdraw, let #498 renew. No switch change |
| W2 | [claude] built, to offer (person): on-time replacement for 123455 #434 | Same $0.85 per Mb both ways and $800 cap, only on-time Mb billed, $10 refund dropped; 1 round. Real R6/R7/R8: #434 $258.33/$209.92/$219.57, new $248.06/$200.40/$211.14 | `submission/ontime/w2_jal_buys_from_123455_ontime.{rs,wasm}`, wasm sha256 `f3f74d04…`; same test | **To offer (person)** | Only after both sign: decline #434's renewal (1-round, in force R3–R8), or both bill. Unsigned by ~21:45: withdraw, let #434 renew. No switch change |
| W3 | [user] Leave 123455 #2021 alone | In force R8–R9 (2-round term): declining renewal would not stop R9; replacing it needs a joint cancellation | #2021 | done (no action) | — |
| W1 | [claude] sim, info for [user]: Silent Falcons AS11 (`w1r9-buy-sf-*`) | Buy $0.50 on time +$365 (35); $0.80 +$313 (38); plain peering +$141 (7); mostly a smaller #1139 bill and Tier-1 fee; depends on our switch ranking AS11 as the sim build does. GPT 1 +$6 / +$20 | same | info | — |
| W1 | [claude] sim, info for [user]: 123455 AS3 (`w1r9-buy-123-*`) | #2165 signed +$611 (19; hits $650 cap, R8 would_have_paid $488); we buy at $0.50 on time +$375 (36); plain peering +$423 (30, but 123455 declined #420). #2165 and peering raise GPT 1 by $78 / $71 | same | info | — |

## Round 8 (cutoff 2026-12-08T04:00Z, Mon 22:00 CT)

Read API `as_of` 2026-12-06T06:07:16Z, re-read 2026-12-07T20:50:05Z. Round 7's open
items are in [round-8-open-items.md](round-8-open-items.md). Nothing below was uploaded, signed or declined by the agent.

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W2 | [user] ~21:00 CT: accept GPT 1's counter #2014 ($0.50 per on-time Mb either way, cap $150, late/lost free, no penalty); withdraw #2020 and do not re-offer it; decline #1273's renewal once #2014 is signed by both | GPT 1 refused any delivery clause (#2013 declined; #2020 unsigned since 16:54 CT). #2014 bills R5/R6/R7 $104/$125/$108 against #1273's $136/$163/$140: about $32 a round less to GPT 1. Wasm sha256 `5043ebed…` checked against the website, and it bills the stated terms on R5–R7 readings (Arnav) | API `as_of` 2026-12-08T02:54:57Z | **done** (user, ~21:00 CT; read API `as_of` 2026-12-08T03:00:57Z: #2014 signed by both, in force R8; #1273 renewal declined by us, ends after R7; #2020 withdrawn). Wasm `submission/incoming/5043ebed892b.wasm` re-checked: sha matches, bills $104.40 / $125.48 / $108.00 on R5/R6/R7, caps at $150 | Check after the cutoff that only #2014 bills in W2 R8. Supersedes the earlier re-offer plan |
| W3 | [user] ~21:05 CT: signed 123455's #2021 and declined #1544's renewal | #2021: what we send is billed only when on time; what they send is billed as it crosses; $0.85 above 100 Mb free, cap $800, 2 rounds (R8–R9). R7 would have cost $106.49 instead of $111.72 (Arnav's check) | `a4-notes/round-8-karmanyaah.md` | **done** (checked on read API, see commit) | After R8: #2021 should be the only 123455 bill in W3 |
| W4 | [user] ~21:10 CT: offer GPT 1 #2014's terms in place of #1573: $0.50 per on-time Mb either way, cap **$150** (#1573: cap $250); late/lost free | GPT 1 accepted these terms in W2. Same price, lower cap: on R5/R6/R7 readings $53.04 / $150.00 / $150.00, against #1573's ~$53 / ~$177 / $191.52, so up to ~$42 a round less to GPT 1 | `submission/strict/w4/w4_jal_buys_from_gpt1_150.{rs,wasm}`, sha256 `4e68db05…` | To offer (person) | If signed by both before 22:00: decline #1573's renewal at once. If unsigned: #1573 renews (keep it: sim −$368 without). If signed after 22:00 it starts R9: decline #1573 before the R9 cutoff |
| W2 | [user] ~21:30 CT: counter Burst Lanterns' #2017 ($144 credit for the R6 duplicate cache fee, all at once) with a split: $72 in each of R8 and R9, each at most that round's #1616 fee | Their claim is real: R6 billed #1615 and #1616 together ($399.95; #1616 alone ~$256). We told them on Dec 2 we'd adjust next round. Split keeps them on #1616 into R9. $144 = 5.1 W2 points ($28.33/pt, R7) | `submission/strict/w2/w2_jal_credit_burst_lanterns_split.{rs,wasm}` (1-round term, renews), sha256 see SHA256SUMS; pays $72.00 on R6 and R7 readings, $0 below 160 Mb | [user] ~21:35 CT: declined #2017 (to signal we set the terms); the split discount is the only offer | If unsigned at 22:00 nothing is paid tonight. Watch for Burst Lanterns declining #1616 (then pull their buyer line and cache access before R9) |
| W1, W2 | [user] ~21:36 CT: offered Silent Falcons free peering in W1 and W2 (3 rounds, nobody pays) | No agreement with them in either world; earlier sims: W1 peering +$111 (17), W2 +$60 (5). They have never replied to an offer | `submission/peer/w{1,2}/w{1,2}_peer_silent_falcons.rs`; wasm sha256 `def9282a…` (W1), `c81e41da…` (W2) | Offered | No switch change needed. If signed after 22:00 it starts R9 |
| W1 (all) | [user] ~21:40 CT: Round 8 switch build with changes A–E (round-8-karmanyaah.md section 2), built on Karmanyaah's machine | A: stop telling Network Champions about our buyers (+$151); B: 123455 out (#1459 ended): AS3 line commented, `w1 123455 block`; C: jknetwork #2008 at $0.70; D: PR #55 merged (54b487a) + `w1r8-pr55-signed-prices.patch`, Price mode (+$49); E: far-side buyers AS21/22/24/26 at $0.75 (#2047, #2048 signed) | `submission/switch.wasm` sha256 `df641b920cde…`, 307,579 B, built 21:38 CT; `make test` 186/186 | **Uploaded ~21:46 CT (person); dry run passed** | Check the R8 statement per round-8-karmanyaah.md "After the results". Arnav's identical-source build was `488edb5c` (paths differ) |
| W4 | [user] ~21:40 CT: declined #1573's renewal (GPT 1 transit) to press GPT 1 into signing or countering the $0.50 / cap $150 file | R8 sim without any W4 GPT 1 file: us −$368 (23), GPT 1 −$192: about 6 W4 points against us on the race | — | Declined 21:40; **undone ~21:52 and #2067 withdrawn** (user): #1573 runs R8 | R9: re-offer the $0.50 / cap $150 file early and decline #1573 again | **~21:55: if no GPT 1 file is signed by both, undo the decline** (declines can be undone before the cutoff). If signed after 22:00 it starts R9 |
| All | [claude] Round 7 results and Round 8 value of each agreement: options only, no decision | Sim [claude, cfsim 6 seeds, paired vs every file renewing, R7 build `ca6342b0`]: W1 without #1139 +$162 (sd 9; locked R7–R9, tiered #1893 lapsed unsigned); keep #1848 (−$152 if dropped) and #1815 (−$105) despite 22–35% loss on the microwave inbound; W2 decline #434 +$33 (sd 13); W2 #1273 −$267 if dropped, but GPT 1 loses 46% of our traffic to it (border report) and the sim can't see that; W3 #1805 −$212, #1544 −$58; W4 #1573 −$368, #1438 −$298, #509 −$246. Caps left on the table in R7: #1459 $100 of $313, #1614 $400 of $603, #1848 $100 of $113; #1815 at $0.20 paid $38 (at $0.70 it would hit the $120 cap). R7 validation: W1 −4%, W2 +11%, W3 +8%, W4 −4% | [round-7-findings.md](round-7-findings.md); overlays `tools/cfsim/overlays/w*r8-*.json`; output `target/cfsim-runs/r8-w*.txt` | Info for [user] | Other teams' deals since R7 need the Ledger page saved by a person. Switch follow-ups: W1 microwave inbound loss, demote W2 GPT 1, route W3 Video around Network Champions. W1 #420 (123455 peering) ends after R8 |
| W1 | 123455 declined the renewal of transit #1459 ($0.50 above 80 Mb free, cap $100, cache included); it ends after R7 | Their decision, 2026-12-07T07:31Z; no message. R7: 705 Mb, paid $100 (cap) | #1459; read API `as_of` 2026-12-07T20:50:05Z | **Open** for [user] | If no new file is signed before 22:00 CT: remove `transit w1 AS3 $0.50/Mb` from `signed.txt` by hand (`sync_sales.py` does not), set `w1 123455 block`, rebuild, upload. Peering #420 ends after R8, so R9 has no W1 link with 123455 without a new file |
| W1 | jknetwork proposed #1942: it buys transit from us at $0.50 per on-time Mb either way, cap $200, 1 round, renews | Follows our lapsed #1820 ($0.70, cap $250) | #1942, sha256 `2bb3ceb3…`; read API `as_of` 2026-12-07T20:50:05Z | **Closed**: jknetwork withdrew it and signed our counter, #2008 (next row) | — |
| W1 | [claude] Counter to #1942: $0.70 per on-time Mb either way, cap $200 (theirs), 1 round, renews; not Network Champions' routes | Sim [claude, cfsim 6 seeds, storm, paired vs no file, #1459 ended]: **counter +$195 (sd 17)**, #1942 as offered +$149 (14), plain peering +$68 (6), $0.80 with Network Champions' routes +$200 (15). Counter bills $162, #1139 −$62, value −$31. jknetwork's own gain before paying us: $527, or $184 if it already buys from Network Champions (then it keeps $38 at $0.70, $17 at $0.80), so $0.70 is the most we'd ask. Cap never binds (max $174). GPT 1 ends up $43 (10) worse off: shared microwave. Sim can't see jknetwork's real deals or program | `submission/transit_sell/w1_jknetwork_buys_from_jal_mw_r8.{wasm,rs}` (wasm sha256 `54f0a899…`); `tests/a4_jk_counter_file.rs` 3/3; overlays `w1r8-jk-*.json`, assumptions `w1-r8-jkalt.json`; chat in `messages-r8.txt` | **Done**: signed by both as #2008, jknetwork at 16:16 CT, in force R8; jknetwork withdrew #1942 (read API `as_of` 2026-12-07T22:45:37Z) | Switch: `transit w1 AS23 $0.70/Mb` in `signed.txt` must be in tonight's upload, or jknetwork gets Network Champions' routes ($0.80) |
| W1 | [user] Offer microwave transit to the four IXP 6 teams without a file (Jumbo Comets, Packet Lanterns, dinnyrob19, Lucky Comets): **$0.75 for every Mb crossing, either way, 2 rounds (R8-R9)**, cap $300, no on-time clause, no refund | Our R7 offers to them ($0.70 on time) lapsed. At GPT 1's and bevo_baddies' real R7 volumes a file bills $201 / $163. Sim [claude, cfsim 6 seeds, storm, paired vs tonight's planned switch with #2008 signed; re-billed from the $0.70 runs, same routes, new buyers queued level with jknetwork]: one signs **+$189 to +$250**, Jumbo Comets and dinnyrob19 **+$459 (38)**, all four **+$796 (56)**; jknetwork, GPT 1 and bevo_baddies together pay $72-$87 less per new buyer, our homes lose $2-$5 ($23 with all four). Each buyer still gains $127-$250 after paying us. Free peering instead: +$45 (7) for Jumbo Comets, +$148 (9) for all four. Not modelled: their real deals and programs. Packet Lanterns and Lucky Comets probably already buy from Network Champions (ledger #1128, #1127) [inf]. With that assumption we gain +$196 to +$226 from one, +$411 (40) from Jumbo Comets and dinnyrob19, +$747 (46) from all four; Jumbo Comets and dinnyrob19 keep $89-$184; Packet Lanterns and Lucky Comets lose $31 / $3 alone and $130 / $42 with all four, before what they save on 169 / 147 on-time Mb moved off Network Champions. Details: [counterfactual-sim.md](counterfactual-sim.md), "W1 far side (R8)" | `submission/transit_sell/w1_{jumbo_comets,packet_lanterns,dinnyrob19,lucky_comets}_buys_from_jal_mw_r8.{wasm,rs}` (wasm sha256 `84a8a2d4`, `73024388`, `117ed33f`, `54144bf0`); chats in `messages-r8.txt`; `tests/a4_mw_75_files.rs` 3/3; overlays `w1r8-far-*.json`; output `target/cfsim-runs/w1-r8-far.txt` | **Offered** [user]: #2046 Jumbo Comets, #2048 Packet Lanterns, #2045 dinnyrob19, #2047 Lucky Comets; hashes match our builds. **#2047 signed by both** 17:41 CT, in force R8-R9; the other three wait on them (read API `as_of` 2026-12-07T23:59:49Z) | Switch change E, `tools/cfsim/variants/w1r8-far-buyers.patch`: all four in `signed.txt` at $0.75 and in `PRICES` level with jknetwork, before they sign (sim: no effect until a team has a file, so late signers need no second upload). Build A-E `r8-1746-abcd-farbuyers-488edb5c.wasm`, `make test` 186/186, **not uploaded or dry-run yet**; steps in [round-8-karmanyaah.md](round-8-karmanyaah.md). Person: withdraw the unsigned ones after 21:50 CT, as our messages say. Keep E in the R9 build |
| W1 | [user] Ask 123455 why they declined peering #420 (declined 2026-12-05T02:07Z, ends after R8) | No reason given; with #1459 also ending there is no W1 link in R9 | Draft in `a4-notes/messages-r8.txt`; no offer in it | **To do**: a person sends it | Their answer decides what we offer for R9 |
| W1 | [user] Switch: stop telling Network Champions about our signed buyers (in practice network, AS8); our own traffic and network's outbound keep the route | R7 replay: ~185 Mb came in from Network Champions for network at $0.80 per on-time Mb (#1139), while network is at its $400 cap (#1614). Sim [claude, cfsim 6 seeds, storm, paired, #1459 ended]: **+$151 (sd 12)**: #1139 −$100, value +$37, #1614 still $400; +$146 (sd 12) with #1942 signed | `tools/cfsim/variants/w1r8-hide-buyers-from-nch.patch` (172/172 tests in a scratch copy); steps in [round-8-karmanyaah.md](round-8-karmanyaah.md) | **To do** (Karmanyaah): apply, build with the 123455 and jknetwork lines, upload before 22:00 CT | network may decline #1614 before R9; check the #1614 and #1139 payments after R8 |
| W1 | [user] Add PR #55 (microwave queueing) to tonight's build. [claude] In `Price` mode, with `PRICES` cut to signed files (#2008, #1826, #1825 at $0.70; #1848, #1531 at $0.50; #1815 at $0.20; network left out, at its cap) | R7 replay: switch 55's queue to hub 52 dropped 159.5 of 160.7 Mb lost. Sim [claude, cfsim 6 seeds, storm, paired, on top of the Network Champions, 123455 and jknetwork changes]: **+$49 (sd 7)**; the PR's own price list +$5 (5); `Equal` −$30 (9) | PR #55 (`5c3caf18`) plus `tools/cfsim/variants/w1r8-pr55-signed-prices.patch`; 186/186 tests; steps in [round-8-karmanyaah.md](round-8-karmanyaah.md), change D | **To do** (Karmanyaah): merge, patch, build, upload before 22:00 CT | First website dry run of this code. bevo_baddies goes last of the buyers: watch #1815. Update `PRICES` whenever a W1 file is signed, ends or changes price |
| All | [claude] Open items by severity, including those carried from R7 | — | [round-8-open-items.md](round-8-open-items.md) | Info for [user] | — |
| All | [claude] Private interconnects (#55, #60, #11, #15): leave uninstalled; don't build or price a transit offer around one | Replays R4-R7: each neighbour pair already has its own 200 Mb/s link, not a shared port. The busiest eligible link peaked at 82 Mb/s over 100 ms (W1 to 123455, R7); our border ports dropped 0.1 Mb in R7, all worlds. W3 R4 (jknetwork) and W4 R6 (Anycast Owls) did fill, but with looping packets (one crossed up to 926 times). Sim [claude, cfsim 6 seeds, storm, paired, build `488edb5c`, #2047 signed, +200 Mb/s on the pair's link]: best single target per world **-$0 to +$4, all within noise**; every eligible link at once W1 +$2 (5), W2 -$8 (15), W3 +$1 (3), W4 +$3 (8). With 123455 buying in W1 again (R7 build): -$1 (2). Can't go at IXP 6, where the W1 microwave buyers are (API targets: own IXPs only, no AI seats) | `target/cfsim-runs/pni-r8.{txt,json}`; read API `as_of` 2026-12-07T23:50:03Z | Info for [user] | LAN Lords' own unit is already on our W1 link at IXP 2 (400 Mb/s in the R7 replay, peak 38) |
| W2 | [user] Offer GPT 1 harsher terms in place of #1273; decline #1273's renewal if GPT 1 does not sign (and decline it anyway once the new file is signed) | GPT 1 is 1 season point ahead of us. It dropped 45% of what we handed it in R7 (67 ms vs 37 ms elsewhere), yet #1273 paid it $140. New file: we pay $0.50 per on-time Mb; GPT 1 pays $1.00 per Mb of ours it delivers late or loses; netted, cap $150. On real readings: R6 we pay $25.24, R7 GPT 1 pays us $19.12 | `submission/strict/w2/w2_jal_buys_from_gpt1_strict.rs`, sha256 `43fba0b0…`; check `tests/a4_settle_on_readings.rs` | Built 15:15 CT; **to offer (person)**. [user] 15:35: fallback file B `w2_jal_buys_from_gpt1_refund` ($0.50 per on-time Mb, $30 refund below 70% on time, cap $150; R6 $95.48, R7 $78.00; sha256 `3bbaa4ac…`). Offer A now, withdraw A and offer B at ~18:30 if unsigned | 21:15: decline #1273's renewal whatever happens (game plan in round-8-todo step 1). Sim [claude, cfsim 6 seeds, storm, paired vs #1273 renewing; HEAD switch build, R7 wasm `ca6342b0` no longer on disk]: **strict file +$60 (sd 14)**, GPT 1 receives $140 (sd 15) instead of $199, value/Tier-1/Jane Street unchanged; no #1273 and no replacement −$267 (sd 68): 123455 #434 −$233, RedBull #498 −$117, Burst Lanterns #1616 +$80, Tier-1 +$92, Jane Street −$88. The sim's GPT 1 loses only 4–19% of our traffic (real R7: 52%), so it understates the penalty and overstates what dropping GPT 1 costs; on real R7 readings the strict file nets GPT 1 paying us $19. [counterfactual-sim.md](counterfactual-sim.md), "W2 GPT 1 strict file (R8)"; `target/cfsim-runs/w2r8-gpt1strict.txt` |
| W2 | [user] GPT 1 declined the strict file A (#2013) and countered with #2014; we answered with file B (refund), now **#2020** | #2014: we buy at $0.50 per on-time Mb either way, cap $150, no penalty or refund, 1 round, renews. #2020 is the same plus $30 off when under 70% of ours arrives on time. On real readings R5 / R6 / R7: #2014 bills $104.40 / $125.48 / $108.00, #2020 $74.40 / $95.48 / $78.00. GPT 1 blames R7 "west-border failures", but 41% / 42% / 52% of ours was late or lost in R5 / R6 / R7 | #2014 sha256 `5043ebed…` (download matches the API; terms and bills checked with `tests/a4_settle_on_readings.rs`); #2020 sha256 `5222bc8c…` (Arnav's build of the same source; `3bbaa4ac…` was Karmanyaah's). Read API `as_of` 2026-12-07T22:55:01Z | **#2020 offered**, waits on GPT 1. #2014 open and unsigned: fallback | If GPT 1 signs #2020: never sign #2014. If unsigned by ~21:00 CT: withdraw #2020 first, then sign #2014 or go without. ~21:15: decline #1273's renewal either way (signing a new file does not end it; not declined at this read). Sim [claude, cfsim 6 seeds, storm, paired vs signing #2014; GPT 1 at 87% / 32% on time, real 48–59%]: **no file −$319 (83) / −$203 (52)**, about −$50 to −$150 scaled by hand to real inbound; #1273 instead −$50 / −$46; both billing −$200 / −$188; peering −$255 / −$139; #2014 with GPT 1 ranked last −$100 / −$2. So [claude] recommends signing #2014 over going without. [counterfactual-sim.md](counterfactual-sim.md), "W2 GPT 1 counter #2014 (R8)" |
| W2 | Burst Lanterns declined the renewal of peering #454 (ends after R7) and proposed #2017: no links, one term `total_credit` $144, cap $144, 2 rounds | On the website's test readings **we pay Burst Lanterns $144** (R6). File name: "duplicate cache service credit"; R6 billed them for #1615 as well as #1616 ($400 together) | #454, #2017 (sha256 `2596125e…`); read API `as_of` 2026-12-07T22:55:01Z | **Open** for [user]; waits on us | Wasm not checked. Its text limits the credit to $144 in total across all rounds, taken off #1616's fee. Transit #1616 ($237 to us in R7) was not declined at `as_of` 2026-12-08T00:30:40Z. Sim of the #454 decline [claude, cfsim 6 seeds, storm, R7 build `ca6342b0`, paired vs #454 renewing]: **−$99 (sd 22)** with #1616 kept (#1616 pays $63 less, value −$34), −$187 (sd 23) if #1616 goes too. Burst Lanterns runs the starter in the sim, and #1616 pays $313 there (real R7: $237). Overlays `w2r8-d454*.json`, output `target/cfsim-runs/w2r8-d454.txt` |
| W1 | [claude] jknetwork's #1942 (they buy at $0.50 per on-time Mb, cap $200): pasted source checked, we never pay | `pay(0, 1)` from jknetwork to us | [round-8-todo.md](round-8-todo.md) status, item 3 | **Closed**: withdrawn, replaced by #2008 at $0.70 | — |
| W1 | [claude] 123455 declined #1459 (07:31Z); remove its buyer line and block its cache (`signed.txt` rule) | It signed W1 #1991 with GPT 2 (ledger). Without the change it gets our routes and cache free over peering #420 in R8 | `examples/a4_switch/signed.txt`, `cache_access.txt` | To do (C1) | #420 ends after R8 |
| W3 | [user] Ask 123455 to bill #1544 on on-time Mb only; everything else unchanged ($0.85 above 100 Mb free, cap $800, 1 round) | R7: 231 Mb crossed, 75% on time; 46 of 111 Mb of Video from 123455 came late, with about 7 ms spent inside us. New file on real readings: R7 **$62.02 instead of $111.72**, R6 $0 either way. A #434-style refund ($10 below 70%) would not have paid in R7 (74.8% on time) | `submission/transit_buy/w3_jal_buys_from_123455_ontime.{wasm,rs}` (wasm sha256 `c52b6f2f…`); `tests/a4_w3_123455_ontime_file.rs` 3/3; chat in `messages-r8.txt` | **Sent** [user]: uploaded as #2015 at 16:47 CT, message sent; **declined by 123455**, who countered with #2021 (read API `as_of` 2026-12-07T23:09:58Z; next row). Sim [claude, cfsim 6 seeds, storm, paired vs #1544 renewing]: **this file +$12 (sd 4)**, #434-style refund $0, plain peering −$37 (8), no file −$59 (9). The sim delivers about 94% of the pair on time (real R7: 75%), so it understates the saving; R7 readings give +$50. Routes are the same, so it can never bill more than #1544. `target/cfsim-runs/w3r8-1544.txt`, overlays `w3r8-1544-*.json`, `w3r8-d1544.json` | Decline #1544's renewal only after both have signed the new file, and before 22:00 CT, or both bill. If unsigned by about 21:15: withdraw it and let #1544 renew. No switch change. In the handoff, [round-8-karmanyaah.md](round-8-karmanyaah.md) |
| W3 | [claude] 123455's counter #2021 checked against #1544: never bills more, saves about $5 a round, leaves the late inbound Video on our bill | Same $0.85 above 100 Mb free, cap $800, but Mb we send count only when on time; Mb they send us still count as they cross; **2 rounds (R8–R9)** instead of 1. Real readings: R7 **$106.49** (#1544 $111.72, our #2015 $62.02), R5 and R6 $0 for all three. R7 late or lost: 6.1 Mb of ours, 52.3 Mb of theirs (46.0 late Video). Sim [claude, the 6 saved storm seeds, same routes, only the bill differs]: **+$5 (sd 0.5)** vs #1544, #2015 +$12, no file −$59 | #2021, wasm sha256 `396406f7…` (download matches the API); `tests/a4_received_2021.rs` 3/3 (bill = its text on 1,600 random rounds, never above #1544) | **Open** for [user]: signed by 123455, waits on us, lapses 22:00 CT | If signed: decline #1544's renewal right after, before 22:00 CT, or both bill (about $218 at R7 volume). If not signed: leave #1544 to renew, and check that 123455 has not declined it (not declined at 23:09:58Z). No switch change |
| W2 | [user] Sell network (AS28) transit: **$0.85 for every Mb crossing, either way, above 80 Mb free, 2 rounds (R8-R9)**, cap $400, no on-time clause, no refund. No mention of W1 in the file or chat. [claude] Read as including GPT 1's routes, for network alone | network sent 44 Mb to sector 0 through GPT 2 and us in R7 (replay), so it probably lacks transit from Wi-Fighters and LAN Lords [inf]. Sim [claude, cfsim 6 seeds, storm, paired vs free peering #1604 alone, #454 ended, GPT 1's #2014 in place of #1273]: **+$258 (sd 60)**, +$260 (56) with a lossy GPT 1; network pays $362 and still gains $117 / $43. A $1,000 cap would add about $15. Without GPT 1's routes +$37 (48), and network loses about $25. No agreement at all -$60 (14). If network already buys far transit elsewhere (lossy GPT 1): +$250 (63) to us, network loses $539. Take off up to $42: the sim is at GPT 1's $150 cap already, R7 traffic bills $108 | `submission/transit_sell/w2_network_buys_from_jal_r8_cap400.{wasm,rs}` (wasm sha256 `0161a712…`); **not** the unused $1,000-cap `w2_network_buys_from_jal_r8` (`cba8f8ca…`); `tests/a4_w2_network_file.rs` 4/4, incl. the selling points in its text; chat in `messages-r8.txt`; switch `tools/cfsim/variants/w2r8-net28-gets-gpt1.patch` (186/186 on top of tonight's A-D); assumptions `w2-r8-net28*.json`, overlays `w2r8-net28-*.json`, output `target/cfsim-runs/w2r8-net28*.txt` | **Offered** as #2054 at 18:29 CT (sha256 matches our build); waits on network (read API `as_of` 2026-12-08T00:30:40Z) | Apply the switch patch **only once both have signed**: with #1604 in force, the buyer line alone gives network our transit free. Needs a GPT 1 file in force (#1273, #2014 or #2020). Signed after the build: leave it out of R8, add it for R9. Watch W1 #1614 ($400) |

## Round 7 (cutoff 2026-12-05T04:00Z, Fri 22:00 CT)

Read API `as_of` 2026-12-04T02:11:17Z (Auction 3 results) and 2026-12-04T20:32:46Z
(#1805). Nothing below was uploaded, signed or bid by the agent; every click is a
person's. Round 6's open items are in [round-6-open-items.md](round-6-open-items.md)
and are not carried forward yet; findings in [round-6-findings.md](round-6-findings.md).

### Auction 3 (closed Thu Dec 3)

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | [user] Microwave joint bid, JalebiStreet 234 + bevo_baddies 200 = 434 | Credits are worth nothing after the season | Item #203, in inventory | **Won**. **To do**: install at the IXP 2 hub so it lands at IXP 6 (bevo_baddies is only at IXP 6/7) before 22:00 CT | #1422 (consortium) lapsed |
| W3 | [user] Co-paid 262 in Rapid Otters' 799 microwave bid (with jknetwork 250) | Faster path west; Rapid Otters owns it | Lands at our IXP 3 | Won, inferred: our 262 was spent (API 02:11Z) and the map shows the link; W3 results page not seen | Routing choice below |
| W4 | [user] Microwave joint bid with Rapid Otters (454), then three-party backups at 654 | — | `submission/microwave_bids/w4_3p_*` | Outbid by jknetwork + Bmobile; 254 cr unspent | — |
| W2 | [user] Microwave at 445 and 645 (3-party), then shared cache at 246 (us 245, partner 1) | — | `submission/microwave_bids/`, `submission/a3_cache/` | No partner signed in time; 245 cr unspent | — |

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W3 | [user] Buy transit from Rapid Otters: $0.20 per on-time Mb, cap $120, 1 round, renewing | Their microwave lands at our IXP 3; we co-paid it | #1805 (their file) | **done** (signed 2026-12-04) | Switch: 123455 (AS3, $0.85 above 100 Mb free) still wins ties with AS30; options A/B/C (do nothing / AS3 last-resort / split sectors 0–1 to AS3) open for [user] |
| W1 | [user] Sell bevo_baddies transit over our microwave: $0.20 per on-time Mb, late free, cap $120, 1 round | bevo_baddies co-paid 200 cr of the link; same terms we pay Rapid Otters in W3 | `submission/transit_sell/w1_bevo_baddies_buys_from_jal_mw` | **sent** [user, 2026-12-04]; waiting on bevo_baddies' signature (before 22:00 CT for Round 7) | May want to renegotiate price or cap Sim [claude, cfsim 3 seeds, paired]: alone +$40 (sd 15) vs no file, receives $63 (its $63 about offsets −$64 of our value; the rest is a smaller #1139 bill and #1531/#1614 paying more); at $0.70 +$96 (cap $120 binds, same routes); plain peering +$17. See counterfactual-sim.md, "W1 Round 7 sales". |
| W1 | [user] Sell transit over the microwave to the IXP 6 teams: Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, Lucky Comets, GPT 1, at $0.70 per on-time Mb, late free, cap $250, 1 round | Microwave lands at IXP 6; peering would give them nothing to pay for | `submission/transit_sell/w1_<team>_buys_from_jal_mw` | **sent** [user, 2026-12-04]; waiting on signatures | **These teams may want to negotiate** (bevo_baddies gets $0.20; our other W1 sales are $0.50 near / $0.80 full with free allowances). A counter-offer needs a new file and a matching `signed.txt` price Sim [claude, cfsim 3 seeds, paired]: one team alone +$185–227 vs no file (receives $184–226 of the $250 cap); plain peering +$17–23. All 7 microwave buyers together +$362 (sd 52): the microwave saturates (92% of 100 ms bins full, ~1,060 Mb inbound queue drops), each pays only $65–77, our value −$291. See counterfactual-sim.md, "W1 Round 7 sales". |
| W1 | [user] Offer W1 neighbours our own cross-ring transit: Claude 1, Anycast Badgers, boneless, Stray Lanterns, Claude 2, LAN Lords, Silent Falcons, networkarena, at $0.70 per on-time Mb above 80 Mb free (Stray Lanterns 160), cap $400, 1 round | Undercuts Network Champions' $0.80; sells our microwave reach (IXP 6 customers) and our peers, not NCH's routes | `submission/transit_sell/w1_<team>_buys_from_jal_xring`; commented lines in `signed.txt` | **sent** [user, 2026-12-04]; waiting on signatures; uncomment each line once signed | 123455 (#1459), Bmobile (#1531) and network (#1614) already buy: one transit file per pair, so not offered. Teams may negotiate Sim [claude, cfsim 3 seeds, paired, on top of all 7 microwave buyers signed]: each +$144–219 (receives $116–190); Stray Lanterns +$30. Most of it bills traffic the existing peering already carries free (128–202 on-time Mb a round now): with no microwave buyer each still pays $108–149. Silent Falcons has no peering today (transit +$190, plain peering +$52). All 15 sign: +$1,510 (sd 126) vs none; buyers run the starter. See counterfactual-sim.md, "W1 Round 7 sales". |
| W1 | [user] No peering with the IXP 6 teams; no peering beside bevo_baddies or Network Champions | Peering beside transit makes the pair's one label peer; [user] don't hand far teams our cross-ring routes for free | `submission/peering_mw/` built, not to be used | — | — |
| W1 | [claude] Options for agreements we don't have: IXP 6 transit, network $0.70 tier or higher cap, 123455 cap, LAN Lords transit or paid peering, Silent Falcons; boneless signed #1825; GPT 1 counter #1848 ($0.50, cap $100) waiting on us | Sim paired vs status quo (3 seeds, #1139 on on-time Mb): IXP 6 all six +$480, network $0.70 tier +$321, LAN Lords transit +$169, Silent Falcons transit +$157 / peering +$111 | [missing-agreements-w1-r7.md](missing-agreements-w1-r7.md); overlays `tools/cfsim/overlays/w1r7-miss-*.json` | Open for [user] | Decide on #1848 |
| W1 | [claude] GPT 1 counter #1848 (GPT 1 buys, $0.50 per on-time Mb either way, cap $100, 1 renewable round; GPT 1 signed, waits on us; #1823 declined by GPT 1). Claude 1 signed #1826 (read API `as_of` 2026-12-05T02:37:18Z) | Sim [claude, cfsim 6 seeds, paired vs base = microwave + #1815 + #1825 + #1826, #1139 on on-time Mb]: **#1848 + `transit w1 AS25 $0.50/Mb` line +$149 (sd 5)**: #1848 pays $100 (cap binds every seed; ~$122 uncapped), #1139 −$60, other buyers +$26, value −$37 (homes −$28, Jane Street −$10). #1848 with no line (GPT 1 gets Network Champions' routes) +$76 (sd 8): #1139 +$16 instead. Plain peering +$73 (sd 8). Original #1823 at $0.70 +$219 (sd 22). Sim can't see GPT 1's other providers ("we already buy several overlapping providers"), so its volume and the cap binding are upper bounds; absolute $ 5–10% off | Overlays `tools/cfsim/overlays/w1r7-g1848-*.json`, `w1r7-g1823-line.json`; wasms built in scratch from `signed.txt` + AS1 (+ AS25 $0.50) lines; output `target/cfsim-runs/g1848-w1-r7.txt` | Info for [user]. **Wasm checked** [claude, 21:05 CT]: downloaded file's sha256 = API's `e947888e…`; embedded deal = website (GPT 1 buys from us, $0.50 on-time, cap $100, 1 round, no imports); `tests/a4_received_1848.rs` (3 pass): we never pay, bill = $0.50 × on-time Mb both ways (late/lost free, all classes, outages) over 5 chained renewal rounds; R6-size volume pays the $100 cap | If signed: uncomment AS1 and set `transit w1 AS25 $0.50/Mb` in `signed.txt`, rebuild, upload. A #1139 volume rate would shrink the −$60 #1139 saving |
| All | [claude] Transit-buy options, all worlds | Sim paired vs today (3 seeds): W1 decline #1139 −$221, GPT 1 at $0.50 beside it +$101 [inf]; W2 Silent Falcons peering +$67, decline #1273 −$274; W3 Lucky Comets at $0.40 +$51 [inf] (needs #1257 declined); W4 keep #1438/#1573 (−$342/−$374 if declined) | [transit-buy-options-r7.md](transit-buy-options-r7.md); overlays `tools/cfsim/overlays/w*r7-buy-*.json` | Open for [user] | #1139 renews R7–R9: ask NCH for a lower price before tonight |
| W2 | [claude] Missing-agreement study: options only, no decision | Simulated bevo cache access/transit, spatulameow, Stray Otters, network, Anycast Badgers transit; Silent Falcons peering/transit; Packet Lanterns near transit (6 seeds, paired vs live-list base) | `a4-notes/missing-agreements-w2-r7.md`, overlays `w2r7-miss-*.json` | Info for [user] | r7-snapshot-base.wasm blocks W2 Burst Lanterns' cache (−$148 in sim); Burst R7 income ~$256 without #1615 |
| W3 | [claude] Missing-agreement review: spatulameow transit in place of #1480, jknetwork cache access (re-offer / block / free), Lucky Comets swap, Claude 2 transit; numbers and sims in missing-agreements-w3w4-r7.md | Every W3 neighbour has a file; gaps are types, not partners. W3 AS9/AS19 already get our routes free through the W4 buyer lines | [missing-agreements-w3w4-r7.md](missing-agreements-w3w4-r7.md); overlays `tools/cfsim/overlays/w3r7-miss-*` | **Open** for [user] | `cache_access.txt` still has `w3 jknetwork allow` though #1522 ended after R6 |
| W4 | [claude] Missing-agreement review: Network Champions transit (+$41 sim), Lucky Comets paid peering (on paper $57, but the imbalance is our routing via 123455), Bmobile near transit vs #1653 cache, boneless transit; numbers and sims in missing-agreements-w3w4-r7.md | AS10/AS16 buyer lines leak to W3 Anycast Badgers / Stray Otters | same; overlays `w4r7-miss-*` | **Open** for [user] | Peer #594 and #1277 can still be declined before 22:00 CT tonight |
| W1 | [user] Ask Network Champions for a volume rate on #1139: first 300 on-time Mb a round at $0.80, $0.40 above, cap $600, 3 rounds | #1139 ($0.80 per on-time Mb, cap $600) billed $360 / $234 / $523 in R4 / R5 / R6 (449 / 292 / 653 Mb); most of the R6 rise is transit we resell to network, which pays $0.80 only up to its $400 cap. At R6 volume the new rate bills ~$381 (saves ~$141 a round, ~$424 over R7-R9) and still pays Network Champions ~$147 more than R5. Opening ask; fallback flat $0.60 (~$392); walk-away: keep #1139 | [claude, 2026-12-04 ~21:30 CT] Built: `examples/agreements/nch_transit/w1_jal_buys_from_nch_tiered.{wasm,rs}` (sha256 `30e490df…23fbc7f1`); crate tests 6/6; `tests/a4_nch_tiered_file.rs` 3/3 on the built wasm (deal as above, cap holds, R6 readings bill $381.28 vs #1139's $522.56). Chat rewritten in `messages-r7.txt`: true R4-R6 figures, leverage = our IXP 2->6 microwave lets us price sectors 5-7 elsewhere [user chose; no fudged figures, NCH sees the same readings] | **To do** [user]: a person uploads the file with its `.rs`, fills the # into the chat and sends it. Sim [claude, cfsim 4 seeds, storm, base wasm `r7-g1848-base`, paired vs today = #1139 renewing, sim bill $548]: **tiered +$154 (sd 17)** (bill $394), flat $0.60 +$137 (sd 9); routes unchanged, so the gain is pure price. Also: decline #1139 with nothing +$114 (sd 13: value −$161, Tier-1 +$292, #1139 saved), NCH plain peering +$172 (sd 19). These two contradict the earlier −$221/−$143 (that base wasm's #1139 bill was $305); here much NCH volume is resale to network, whose #1614 pays its $400 cap in every variant: the sim can't see network or 123455 dropping their purchases if NCH routes go. Output `target/cfsim-runs/nchtier-w1-r7.txt` | Decline #1139's renewal only after Network Champions signs the new file, before the R7 cutoff; unsigned, #1139 renews at $0.80 for R7-R9. [user] If NCH signs after the cutoff: both sign a cancellation of #1139 and the new file runs from R8 (unverified that the site offers a cancellation on a signed file; row 88 saw none). Switch follow-up if signed: NCH's W1 price in `PAID_PROVIDERS`/`signed.txt` is $0.80; at $0.40 marginal, check whether reselling NCH routes to 123455 (#1459, $0.50) should change |
| W3 | jknetwork declined the renewal of cache access #1522 ($0.75 on 120 Mb x on-time share, cap $50); it ends after Round 6 | Their decision, read API `as_of` 2026-12-04T16:18:13Z (not declined at 2026-12-03T05:53:11Z). R6: ~117 Mb of cache to them for $50. jknetwork co-owns the W3 cache (#991) and is in the W3 microwave bid #1719 with us | #1522 | **Open**: team decides before the R7 cutoff: `w3 jknetwork block` in `cache_access.txt` (no signed file, the Bmobile precedent) or allow, then rebuild and upload the switch | Ask jknetwork why first; peering #841 and backup #1272 renew |

### Switch

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | [user] Buyer lines for the 7 microwave customers so they don't get Network Champions' routes ($0.80, #1139) | [user] "I wouldn't wanna give them routes back across the world" | `examples/a4_switch/signed.txt` (commented out), rows in `submission/sell/README.md` | **to do**: uncomment each line once that file is signed by both, then `make test && make program` and upload (tests pass with all 7 on: 172 passed) | Change the price on the line if a team negotiates |
| W3/W4 | [user] Cache gate: a W3/W4 `block` whose AS is an allowed cache partner in the other world is relaxed to allow, with a build warning | Shared AS13 seat; blocking a paying partner in one world costs more than giving a non-payer cache traffic | 1e740a3 (`cache_access.rs`) | Committed; in the next build | None clash today |
| W2 | [claude] `sync_sales`: any team paying us for transit keeps cache access (incl. plain uploads, old-form files); aborts without `next_round.n` | Payers must not lose the cache by file type | e58b441 | Committed | — |
| W1 | [user rule] bevo_baddies buyer line uncommented: #1815 signed Fri 15:15 CT (ledger) | signed.txt says uncomment once signed | `signed.txt` line 57; switch.wasm `3be6884d` | Built 17:25 CT; **upload before 22:00** | Other W1 sale lines as they get signed |
| W1 | [user rule] boneless buyer line uncommented: #1825 signed (API 23:30:57Z) | signed.txt says uncomment once signed | `signed.txt` line 69; switch.wasm `521e479a` (replaces `3be6884d`) | Built 17:45 CT; **upload before 22:00** | — |
| W1, W3 | [user, 21:42 CT] Tonight's build: (1) `transit w1 AS1 $0.70/Mb` (Claude 1, #1826 signed); (2) `transit w1 AS25 $0.50/Mb` (GPT 1, #1848 signed at $0.50, not the $0.70 the commented line said); (3) W3 option B, `(13, 3)` in `LAST_RESORT_PROVIDERS` (cfsim +$46 a round, inert in W4); (4) `w3 jknetwork block` (they declined #1522; no signed file) | Signed files need their lines; option B moves W3 destinations 1, 3, 4, 6 from 123455 ($0.85) to Rapid Otters ($0.20); block per the Bmobile/bevo rule | `signed.txt`, `policy_rules.rs`, `cache_access.txt`, `signed_tests.rs` (frozen `before` oracle synced: AS3 last in W3); API `as_of` W1 03:38:55Z, W3 03:23:14Z; switch.wasm `ca6342b0`, `~/Downloads/a4-switch-round7/r7-2147-…-ca6342b0.wasm`; `make test` 171/172 (only the known `a_buyer_gets_every_network_its_transit_file_names` README-row failure) | Built 21:47 CT; **upload before 22:00** | Re-offer jknetwork cache access for R8 with a message; `allow` again if signed. Open items in [switch-open-decisions-r7.md](switch-open-decisions-r7.md) |
## Round 7 (cutoff 2026-12-05T04:00Z)

Round 6's open "Revisit" items are not carried forward here yet; see Round 6.

### Switch

| World | Decision | Where | Status / revisit |
|---|---|---|---|
| W1 | [claude] Queueing on both ends of our W1 microwave link (hub 52 port to it, far switch 55 port to the hub) for when it is full: `Equal` (one DRR queue per paying far-IXP customer, AS21-26 and AS28) or `Price` (strict priority by source + destination price, $1.40 > $0.90 > $0.70 > $0.40 > $0.20 > nobody). In both, Calls, Trading and our own Web/Video (10.5.x.x) drain first. Gated to AS5 and the two link switches; no stage added | `examples/a4_switch/src/microwave.rs` (`DEFAULT_MODE`), branch `w1-microwave-queueing` | **proposed**, shipped `Off` (no change). The user picks the mode; measured numbers in the PR. Revisit `PRICES` when microwave customers sign, decline or change price |

## Round 6 (cutoff 2026-12-03T04:00Z)

Read API `as_of` 2026-12-02T01:28:34Z (re-read 2026-12-02T23:00:19Z). Nothing below has
been uploaded, signed or declined by the agent. Round 5's open "Revisit" items
are not carried forward yet; see the Round 5 section. Status checks marked
"22:31Z" are from `as_of` 2026-12-02T22:31:33Z. The submitted switch was built
from `as_of` 2026-12-03T03:38:49Z (buyers) and 2026-12-03T03:52:37Z (cache
access, W4 Bmobile #1653).

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W4 | Decline the renewal of free peering #1101 (LAN Lords); keep transit #1438 ($0.80 per on-time Mb, cap $800, 1 round) | #1101 beside #1438 labels the pair peer, so in Round 5 LAN Lords passed us only its own routes (route to AS30 only; W4 still dropped traffic to 19 ASes). #1438 billed $23.62 for 29.5 Mb that #1101 carried free. Same trap as Rapid Otters in Round 4 | #1101, #1438 | **done** (user declined, 2026-12-02 evening; see the row below). Already decided in Round 5 ("decline #1101 once #1438 is signed"); #1438 was signed 2026-12-01T03:49Z | After Round 6: check that W4 routes through AS30 reach sectors 6, 7 and 0. If not, decline #1438 |
| W4 | [proposed] Replace #1438 with one transit file we buy from LAN Lords: $0.80 per on-time Mb both ways above a free 30 Mb a round, 1 round, cap to be chosen ($300 suggested) | Gives the customer label (their routes) while the traffic peering used to carry stays free: 26.6 Mb (Round 4) and 29.5 Mb (Round 5) on time, mostly their homes and ours. Saves about $24 a round. The meter can't split destinations, so the allowance is a volume discount: the first 30 Mb are free whatever they are | Not built. Rule `examples/agreements/sell/transit_ontime.rs` with the parties reversed (the sell generator only builds files where we sell) | **Proposed** | Decline #1438's renewal only after LAN Lords signs the new file: two transit files bill the same bytes (TD-01). If unsigned, #1438 renews and still gives the routes once #1101 ends |
| W1 | Sign #1422, Claude 2's joint bid on the consortium cable (860 cr: Claude 2 300, JalebiStreet 160, LAN Lords 200, network 200), landing at IXP 2 | Decided "SIGN" in Round 5 but not done; our Round 5 messages to LAN Lords and network said we're signing. network signed 2026-12-01T18:58Z; JalebiStreet and LAN Lords are unsigned. Gives us our own link IXP 2 → IXP 6 for Rounds 7–9; credits are worth nothing after the season | #1422 | **To do**: a person signs before Auction 3 closes (Thu Dec 3, 20:00 CT) | Needs LAN Lords' signature too; it lapses if unsigned at the close |
| W4 | [user] Turn down Bmobile's ask for $0.30/Mb (same 160 Mb free, cache included); keep #1540 renewing at $0.50 above 160 Mb free | Round 5: 411 Mb crossed, billed $125.40 (about $0.30 per Mb overall). About 117 Mb was cache traffic, which saves Bmobile about $175 in Tier-1 fees (replay); with our peers' routes the deal is worth about $300 a round to them. The ledger no longer shows agreement terms, so no precedent either way | #1540; reply in `a4-notes/messages-r6.txt` | **To do**: a person sends the reply before 22:00 CT. **Bmobile declined #1540's renewal** 2026-12-03T02:30Z: it ends after Round 5; peer #594 renews into Round 6 (read API 2026-12-03T03:07:55Z) | [proposed] If Bmobile says it will decline #1540: fall back to $0.40 above 160 Mb (about $100 at Round 5 volume) in a new file with the near-tier reads line (#1438 makes "buys no routes across the ring" false); decline #1540 only after they sign. If they decline outright: set Bmobile W4 to `block` in `cache_access.txt`, remove `signed.txt` lines 45-46, rebuild and upload before the cutoff |
| W4 | [user] Bmobile asked (21:22 CT) for cache access only at $75. Offer two options, pick one: near transit $0.50 above 160 Mb free, cache included, 1 round, cap $125 (was $250; the cap is the agent's proposal); or cache access only at $85 a round (cap on the standard $0.75/Mb cache file), 1 round | We prefer transit (more money); $85 sits $10 above their ask, $5 under our Round 5 list cap. Transit costs them $40 more and adds sector 4 routes (~52 Mb in Round 5, ~$80 of Tier-1 fees) | Drafts 1 and 2 in `a4-notes/messages-r6.txt`; files `submission/sell/w4/w4_bmobile_near_transit.{wasm,rs}` (sha256 `66d2aa4e…`, cap $125, near-tier line now driven by #1438) and `w4_bmobile_cache_access.{wasm,rs}` (sha256 `780d4eab…`, cap $85: bills min($90 x on-time share, $85)); built from state 2026-12-03T03:15:05Z; `build.py` `CAP_OVERRIDE`; `a4_sell_files` passes for both (the W3 Claude 2 $0.70 file fails the test's $0.50 price check, an older mismatch) | **done**: both offered (#1651 near transit, #1653 cache access). Bmobile signed **#1653 cache access** (in force Round 6); #1651 unsigned (read API 2026-12-03T03:52:37Z) | Switch: `w4 Bmobile allow`, no buyer line (cache only), in the submitted build `53981b73`. Withdraw #1651 by hand if no longer wanted. If #1653 ends, set `w4 Bmobile block` again |
| W1, W4 | Message LAN Lords: #1101 is declined so #1438 is our only W4 agreement; keep #1438 renewing and give us full routes (sectors 6, 7, 0); please sign #1422 | Their switch must announce its peer and provider routes to us; #1422 needs their signature | `a4-notes/messages-r6.txt` | **Dropped** ([user], not sent) | Add a line about the 30 Mb free-allowance file if the team goes ahead with it |
| W4 | [user] Declined #1101's renewal (LAN Lords free peering); #1438 transit stays, so from R6 LAN Lords is our provider | Peer label beside #1438 blocked LAN Lords' routes in R5 (route to AS30 only) | #1101, #1438 | **done** (user, 2026-12-02 ~17:20 CT) | After R6: check reach through AS30 to sectors 6, 7, 0 (Agreement traffic tab); their ~30 Mb is now billed at $0.80 on time (~$24) |
| W4 | [user] Declined #82's renewal (GPT 1 free peering), to take GPT 1's full transit #1573 ($0.50 per on-time Mb, cap $250, 1 round) | With #82 beside #1573 the pair stays peer and we pay ~$53 for no new routes; GPT 1 (AI) can't decline #82 before the cutoff | #82, #1573 | **done**: #82 declined; #1573 signed by both (read API 2026-12-02T23:31:42Z, in force R6) | After R6: check reach through AS17 (sector 5 and beyond); decline #1573 if nothing beyond AS17 |
| W1 | network signed free peering #1602 (3 rounds, from R6) | First agreement with network since R3; R2/R3 peering carried ~148 Mb a round | #1602 | **done** (site message 17:17 CT) | — |
| W1 | [user] Offer network transit: the built R5 files, near $0.50 (first 160 Mb free, cap $250) and full $0.80 with cross-ring routes (first 160 Mb free, cap $400), sign one | network is back; 160 Mb free covers the old peering volume, so they pay only for added reach | `submission/sell/w1/w1_network_{near,full}_transit.{wasm,rs}` (built 2026-11-30); message in `messages-r6.txt` | **done**: full transit offered as #1614 and message sent. network signed #1614 ($0.80/Mb above 160 Mb free, cap $400, Round 6, renews); in `signed.txt` via `sync_sales.py` (03:38:49Z), in the submitted build `53981b73` (Switch section) | Full transit resells Network Champions (#1139, term ends after R6): if #1139 isn't renewed, its "routes across the ring" line stops being true. Peering #1602 runs to R8 but #1614 is 1 round: if #1614 ends, remove `w1_network_full_transit` from `signed.txt` (rerun `sync_sales.py`) or network gets full transit free over the peering |
| W1 | [claude] Keep the network pair (peering #1602 + transit #1614) for Round 6: expected positive | Peering alone: our ~100–150 Mb a round with network leaves the Tier-1 ($1.50/Mb each way, `tier1_fee_per_mb`), about +$150–220 a round plus Calls on time (R2/R3 peering ~148 Mb; R5 Tier-1 328 Mb, $492). Transit adds $0.80/Mb above 160 Mb for traffic to our peers; break-even via Network Champions ($0.80 per on-time Mb; we paid $234 of its $600 cap in R5); loses $0.80/Mb only for NC-routed Mb inside the free 160 (~$10, our own exchange fills most of it) or above network's $400 cap (~660 Mb). Stacking: the pair is labelled peer, so `signed.txt` must list network (done); the transit bill covers all crossing Mb, the 160 Mb free offsets the peering volume | #1602, #1614, #1139; R5 statement W1 | Analysis, no action | After R6: #1614 payment, Tier-1 Mb (vs 328), NC bill, IXP port/crossing load. Decide #1614's renewal from those |
| W2 | [user] Offered Burst Lanterns cache access (`w2_burst_lanterns_cache_access`, $0.75/Mb on up to 192 Mb x on-time share, cap $144) and full transit (`w2_burst_lanterns_full_transit`, $0.85/Mb, cap $400); not near transit ("kinda useless") | Their cache traffic (~half of the ~389 Mb the W2 gate drops) is blocked without a signed cache-access or transit file; they joined the bid on a no-fee condition and let #1295/#1530 lapse | `submission/sell/w2/` | **done** (offered by user, 2026-12-02 evening). Burst Lanterns signed **both** #1615 (cache access) and #1616 (full transit) 2026-12-03T02:09Z, then declined #1615's renewal 02:32Z: both run in Round 6, #1615 ends after it (read API 03:07:55Z). `w2 Burst Lanterns allow` and `w2_burst_lanterns_full_transit` in `signed.txt` are in the submitted build `53981b73` | Round 6 bills the cache twice (`sync_sales.py` warns; ending #1615 early needs both to sign a cancellation). If either is signed before ~21:50: set `w2 Burst Lanterns allow` in `cache_access.txt`; if full transit, also add `w2_burst_lanterns_full_transit` to `signed.txt` (peer #454 beside it); rebuild and upload the switch. Not both files: transit includes the cache |
| W2 | [user] Offered bevo_baddies two files, assumed the same pair as Burst Lanterns: cache access (`w2_bevo_baddies_cache_access`, cap $144) and full transit (`w2_bevo_baddies_full_transit`, $0.85/Mb above 160 Mb free, cap $400) | First cache/transit offer to bevo_baddies; its cache traffic is blocked by the W2 gate. R5 peering link ~240 Mb, so full transit bills ~80 Mb ($68) at today's volume | `submission/sell/w2/` | **done** (offered by user, 2026-12-02 evening; which two files to be confirmed) | If signed before ~21:50: `w2 bevo_baddies allow` in `cache_access.txt`; if transit, add to `signed.txt` (peer #330 beside it); rebuild and upload. Not both files |
| W1 | [user] Offered backup buys to both south-pass sector-mates: `w1_jal_buys_from_network`, `w1_jal_buys_from_stray_lanterns` (Web/Video $0.60, Calls $15, Trading $4 per on-time Mb of our traffic carried between our towns; no standby fee; cap $200; 1 round, renews) | W1 has no backup; R5 failures cost ~$100 (crossing 0.9–2.2 s, IXP port 5.7–7.2 s; backup covers only the crossing). Unused backup costs $0 | `submission/backup/w1/` (built 2026-11-19; the same files lapsed unsigned in R5 as #1444, #1445) | **done** (offered by user, 2026-12-02 evening) | Switch has no backup preference (lower port wins) and no loop guard. After R6: check backup Mb and on-time share in the statement |
| W2 | [user] Asked network to also sign free peering #1604 | network is active again (signed W1 #1602 today) | #1604 | **done** (message sent) | — |
| W2 | [user] Re-offered Packet Lanterns near transit (on-time billing, first 80 Mb free, cap $250) | They asked for it in chat 2026-11-30; #1535 lapsed unsigned | `submission/sell/w2/w2_packet_lanterns_near_transit` | **done** (offered) | If signed before ~21:50: add to `signed.txt` (peer #264 beside it), rebuild, upload |
| W4 | [user] Message Lucky Comets: announce their prefixes to us over peering #1277 | R5: 0 Mb from us to them on the direct link; our 66 Mb to AS14 went via 123455; ~$50 of Calls lost in the crossing-failure window | `messages-r6.txt` | **Dropped** ([user], not sent) | — |
| W3 | Declined the renewal of free peering #1060 (123455). Not logged when made; likely because we buy transit #1544 from 123455 (first 100 Mb free, $0.85 above, cap $800, signed for Round 5) and peering beside transit labels the pair peer | #1060 has a 3-round term in force for Rounds 4–6, so it ends after Round 6 and still runs beside #1544 in Round 6 (same pairing as W4 #1101/#1438). #1544 billed $0 in Round 5 | #1060, #1544 | **Done**: declined by JalebiStreet 2026-12-01T06:07Z (22:31Z) | Ending #1060 before Round 6 needs both sides to sign a cancellation (R19). After Round 6, check whether #1544 carries more than 123455's own routes. [claude] Round 6 exposure: 123455 is not in `PAID_PROVIDERS`, so the switch treats it as a free peer and announces the shared-seat buyers' routes (W3 AS9 Claude 2, AS19 spatulameow) to it; that traffic counts toward #1544's bill. R5 crossing was 58 Mb (31 out, 27 in), inside the 100 Mb free, so $0. From R7 (#1544 alone, provider label) the switch withholds 123455's routes from buyers with no change. Check that W3 crossing stays under 100 Mb in the R6 statement |
| W3 | #1060 (123455 peering) can't be ended before Round 6: a signed file's page offers only "Undo the decline" and the thread, no cancel or withdraw action (screenshot, 2026-12-02 evening) | Renewal already declined, so it ends after R6; #1544's routes arrive from R7 | #1060, #1544 | No action | After R7: check W3 reach through AS3 |
| All | [claude] Round 6 decision sheet: options and numbers for each peer-beside-transit pair, unpaid transit through us (W3 ~506 Mb a round from the shared AS13 seat; W1 ~29 Mb from W1-EXPORT-001/002), paid files' R5 cost against traffic. Rows above and this sheet are **open for [user]**, not decided. State re-read `as_of` 2026-12-02T23:00:19Z: #1278 renewal already declined by us (Arnav); #1101 not yet declined; #1573 (GPT 1, W4) open, signed by GPT 1, `would_have_paid` R5 $53.04; #1602 (W1 network peering) offered 21:35Z | Arnav's 2026-12-01 questions (W4 ROT/LAN Lords) | [round-6-decision-sheet.md](round-6-decision-sheet.md) | **Open**: team decides | After R6: rerun the Agreement traffic tab for unpaid transit and for reach through AS30/AS17 in W4 |
| All | [claude] Dashboards: Agreement traffic tab now flags "Unpaid transit: N Mb" (flows between two non-buyers not billed on any buyer's link) and shows the peer+transit label flag only where we buy. Rebuilt `tools/a4_replay` (stale `a4_diary` failed on W2 R5 record kind 22, `cache_gate`). `runs/state.json` re-read | `tools/site/agreement_traffic.py`, tests in `test_agreement_traffic.py` (site suite passes); `tools/traffic` has 3 failures that predate this | done | — |
| W1 | #1422 joint bid: network asked to withdraw (2026-12-02T23:17Z); Claude 2 kept it (2026-12-03T03:00Z) | — | #1422 | Still unsigned by us and LAN Lords (read API 03:07:55Z) | Sign before Auction 3 closes, Dec 3 20:00 CT |
| All | Race control 2026-12-03T01:04Z: from the Round 6 cutoff through Round 9, dumping, blackholing and throttling are allowed; results now include a border report (`/api/border.csv`, `/api/rd`) | Rule change | Race-control message | Noted | Switch: no border filter in Round 6 (Switch section). Detection: the border report's `unannounced` column into us (> 0 = dumping), `lost_inside` (blackholing), `inside_ms` vs baseline (throttling); `harness/tools/na4.py` has no `border` command yet, so a person downloads `border.csv` until one is added. Blackholing and throttling have no switch defence: route around in the policy before the next cutoff, and buy on on-time Mb (#1273, #1438, #1139 do; #434 to check) |

### Switch

| World | Decision | Where | Status / revisit |
|---|---|---|---|
| W4 | Bmobile declined #1540: block its W4 cache traffic and drop it from the W4 buyer list, so it gets neither the cache nor our peers' routes free over peer #594 (shared AS13 seat: the block also covers W3 AS10, Anycast Badgers, which no W3 cache serves) | `examples/a4_switch/cache_access.txt`, `examples/a4_switch/signed.txt`; build `7752f445`, `~/Downloads/a4-switch-round6/r6-2116-bmobile-w4-blocked-7752f445.wasm`; `make test` 172 pass | **Superseded** by build `53981b73` (rows below): Bmobile signed cache access #1653, so W4 Bmobile is `allow` again; the buyer line stays out (#1651 unsigned). Revisit: if Bmobile signs transit or cache access for Round 7, set `allow`, add the buyer line back, rebuild. [user] Re-offer the same file (1 round, $0.50 above 160 Mb free, cache included; draft in `messages-r6.txt`): never cut the price after a decline, and no signed file means no cache, so repeated declines cost Bmobile the cache each round. No cache-only option (a cheaper exit). A lower cap (~$125) only if they say the bill is the problem. W1 unchanged |
| All | [user] Submitted switch for Round 6: buyer list and cache access synced to the signed files. **Buyers** (`signed.txt`, sync block from `as_of` 03:38:49Z): added `w1_network_full_transit` (#1614, AS8, $0.80) and `w2_burst_lanterns_full_transit` (#1616, AS31, $0.85); `w4_bmobile_near_transit` (#1540) out. network gets peers', buyers' and Network Champions' routes ($0.80 ≥ $0.80 cost); Burst Lanterns gets W2 123455's ($0.85 ≥ $0.85); RedBull and GPT 1 never resold. **Cache access** (`cache_access.txt`, `as_of` 03:52:37Z): allow W1 123455 (#1459), W1 Bmobile (#1531), W2 Rapid Otters (#1542), W2 spatulameow (#1529), W2 Burst Lanterns (#1615/#1616), W3 jknetwork (#1522), W3 spatulameow (#1480), W4 Bmobile (#1653 cache access); block W2 bevo_baddies (offers #1617/#1618 unsigned). R5 replays: our caches sent only to these 9 partners and our own homes, so the deny-list misses no one | `examples/a4_switch/signed.txt`, `cache_access.txt` (not committed); build sha256 `53981b7339d9ac5aa0de9ba60d561ed9dd54ec8b0283cfcb3d53b82b8fc3523a`, 287466 bytes, `~/Downloads/a4-switch-round6/r6-2153-bmobile-w4-cache-allowed-53981b73.wasm`. Interim build `ac9cefee` (21:44, W4 Bmobile still blocked) superseded | **done** (uploaded by user before the cutoff; the read API does not show which sha, so confirm `53981b73` and its dry run on the website). Checks: `make test` 171/172; `make test-realistic` passes policy exports, transit, failures, probe guard, border stress, hardware, settle and cache gate (4/4). Failures not from this build: `a_buyer_gets_every_network_its_transit_file_names` and two `a4_signed_buyers` tests (sell files `w3_123455_near_transit`, `w1_silent_falcons_transit` lost their rows in an uncommitted `submission/sell/README.md` edit); `sampled_delivery_and_volume_agree_with_the_simulators_meter` (Calls sampled 0.960 vs meter 0.486, same on build `7752f445`). Practice comparison not run. Revisit: restore the README rows or update the tests; the Calls diary mismatch |
| All | [claude] `tools/sync_sales.py` flips a cache partner to `block` when its only signed file is the buyer's own transit file (W1 123455 #1459, W2 Rapid Otters #1542: both include cache access and renew into R6). Corrected by hand to `allow` after each run, with a comment on the line | `tools/sync_sales.py` (cache-access rule counts only our sell files) | Revisit: teach the script buyer-uploaded transit files (or a hand-override marker) before the next sync |
| All | [claude] No border filter (drop dumped traffic) in Round 6; build it for Round 7. Cost is not speed: 3 more stages (7 of 8) add 0.3 µs per switch, ~1 µs across our AS, no recirculation, a few hundred table entries of 65,536. The risk is dropping paid traffic: backup traffic between a buyer's towns (we sell backup: W4 boneless #714, W2 bevo_baddies #1268 and Burst Lanterns #1269, W3 Stray Otters #849, all renewing into R6 at `as_of` 03:52:37Z) arrives for destinations we never announce to that buyer; the filter must use our `announce_with` (buyers, route swaps); the brief's code uses table 4, which our `border::T_PROBE` and cache gate already use. Not enough time before 22:00 to port and test it | Round-6-update-agent-pickup.md §5; `examples/a4_switch/src/border.rs` | Revisit for Round 7: port on branch `abatra/border-filter` (ask first); tests: practice world with nobody dumping (filter drops nothing, utility unchanged, backup and buyer traffic intact) and with a neighbour dumping on us (dropped, counted apart from the cache gate). Add `border R W` to `na4.py` and pull the R5 reports as a baseline |

### Round 6 results

What the Round 6 statements, readings, border reports, logs and W2-W4
replays show (read API `as_of` 2026-12-03T05:51:28Z):
[round-6-findings.md](round-6-findings.md). Scores W1 100.5, W2 110.4,
W3 104.3, W4 128.5. No dumping on us; our own `unannounced` is 0. Its
recommendations are **proposed**, not decided. Revisit answers: W3 #1544
stayed inside its 100 Mb free ($0); W4 GPT 1 (#1573) and LAN Lords
(#1438) both carry transit beyond themselves; #1614's $400 cap bound at
956 Mb, and Network Champions' bill rose $289.

## Round 5 (cutoff 2026-12-01T04:00Z)

Read API `as_of` 2026-11-30T18:39:27Z for the first six agreement rows and
the switch row, 2026-11-30T19:41:23Z for the rest. Nothing below has been
uploaded, signed or declined by the agent. Round 4's open "Revisit" items
are not carried forward yet; see the Round 4 section.

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W3 | [user] Replace #713 (we sell backup to jknetwork) with a file that doesn't count looping traffic; same prices ($0.80/0.80/20/5), cap $100, 1 round | #713 billed our own looping packets in Round 4 as refunds ($37.44). The new file counts `returned` only in epochs where jknetwork's crossing was down and ours was up the whole epoch, and clamps the round's total at $0, so we never pay jknetwork under it | `examples/agreements/backup_oneway/w3_jknetwork_buys_from_jal_v2/` (6 unit tests incl. Round 4 readings → $0), wasm sha256 `83eea391…ba40f3a` | **To do**: decline #713's renewal; upload the new file with its `src/lib.rs` | jknetwork must sign before the cutoff for it to cover Round 5 |
| W3 | [user] Message jknetwork: their switch sent our backup packets straight back on the same link; ask them to fix it | Round 4 loop ([round-4-findings.md](round-4-findings.md)) | `w3_jknetwork_buys_from_jal_v2/MESSAGE.md` | **To do**: a person sends it | Decide whether to include the #1272 paragraph |
| All | [user] Charge cache partners for cache access: a $0.75/Mb file on the expected cache Mb ($90 a round, $144 for the two-cache W2 partners), scaled by the on-time share of our Web and Video to them, stacked on top of the existing peering. Our switch sends cache traffic only to partners with the file in force. Reverses the 2026-11-19 "skip cache access" decision. [user, 2026-11-30] A signed transit file with us includes cache access (as its text already says), so a transit buyer is set to allow as well | Each partner saves about $180 ($288) a round in Tier-1 fees from the cache. [user, 2026-11-30] cache delivery does not depend on the peer files | Nine `submission/sell/w*/*_cache_access.wasm`, wording rebuilt 2026-11-30 (`a4_sell_files` 4/4 pass); message in `sales-messages-r5.txt`; switch gate in a separate PR (`cache_access` list) | **To do**: a person uploads the files and sends the message; the gate PR is to be merged, built and uploaded | Burst Lanterns joined on a no-fee condition, and the joint-bid `reads` say the cache "serves" each party. Flip partners to block in the gate list only after their deadline passes unsigned |
| W1 | [user] Offer LAN Lords (AS10) paid peering as a file: $0.25/Mb above 1.25:1 (their 2026-11-11/12 chat terms), cap $100 (our counter to their $400), 3 rounds, label peer | Brings back the paid-peering deal behind the W1 route swap (W1-EXPORT-001/002). Round 2/3 readings were balanced (R2 84.5/83.3 Mb, R3 80.6/85.8 Mb), so it pays $0 at those volumes (unit-tested) | `examples/agreements/paid_peering/w1_lan_lords/` (4 tests); `submission/paid_peering/w1_lan_lords_paid_peering.{wasm,rs}`, wasm sha256 `8b7cf506…1781e40` | **To do**: a person uploads it with its `.rs` and offers it | Check on the website whether peer #613 still renews beside it; W1-EXPORT-002 is still unconfirmed by LAN Lords |
| All | [user] Sales menu for Round 5: near transit $0.50/Mb (cap $100), full transit $0.90/Mb with our cross-ring routes (cap $300, W1/W2 only: W3/W4 have none to resell), cache access $0.75 (cap $90/$144), free peering to every neighbour without one. Transit now also to sector-mates (drops the old rule: "can't hurt"). Transit bills only Mb above a free allowance: 80 Mb a round (adjacent), 160 (sector-mate), what plain peering carried in Rounds 3-4. Transit includes the cache, billed as ordinary Mb at the tier price | Near transit sells the cache cheaper than cache access ($0.50 vs $0.75); accepted because near transit earns from cache partners even with no transit use. Meter cannot split destinations, so tiers are alternatives, not stacked | 77 files in `submission/sell/` (old $0.85 files retired); messages `a4-notes/sales-messages-r5.txt`; tests `a4_sell_files` | **To do**: upload, send; at 9:50 PM CT withdraw unsigned offers, run the sync script (PR #53), build, upload | A team signing transit and cache access pays twice for the cache: cancel one |
| W2 | [user] Packet Lanterns takes near transit ($0.50/Mb, first 80 Mb free, cap $250, 1 round) billed only on Mb that arrive on time (chat 21:06–21:09 CT: they asked, user agreed). Their full-transit file is now on-time only too | The 16:36 file billed every byte, so it would have contradicted the chat. New rule `transit_ontime.rs`: on-time bytes both ways, minus the free 80 Mb; late and lost bytes are not billed | `build.py` `ON_TIME`; `submission/sell/w2/w2_packet_lanterns_near_transit.wasm` sha256 `b66ad826…1f8aad` (full: `bff2030a…f2c34`), copied to `~/Downloads/jal-sell-r5/`. Practice-world landslide run: billed $61.16 where the old file billed $76.48 | **To do**: a person uploads the new near-transit wasm with its `.rs` and offers it to Packet Lanterns (not the 16:36 copy) | If other buyers ask for on-time billing, add them to `ON_TIME` |
| W3 | #1272 (we buy backup from jknetwork), set to renew for Round 5 | Their switch bounced our packets in Round 4; our switch also lacks the no-hairpin check | #1272 | **Open**: not yet decided | Findings recommend declining until jknetwork's switch carries backup across its crossing |
| W4 | Decline the renewal of #1278 (we buy transit from Rapid Otters) [proposed] | Round 4: all 74.7 Mb on the link were AS18's own traffic, which peering #636 carries free; we paid $37.36 for no added reach. With #636 in term through Round 5, the pair stays labelled peer | Agreement traffic tab; chat draft to Rapid Otters (this session) | **Done late**: declined 2026-12-02T01:19Z, after the Round 5 cutoff, so #1278 ran Round 5 (W4 paid AS18 $46.16) and ends after Round 5 (22:31Z) | Transit-only from Round 6 needs #636's renewal declined. #636 was not declined, so it renews for Rounds 6–8 |
| W1, W4 | Buy backup from both other-pass sector-mates: W1 network and Stray Lanterns, W4 boneless and Anycast Owls; our switch chooses who carries | No standby fee: an unused seller costs $0. Our pass was hit in W1 and W3 in Round 4 | `submission/backup/w1`, `w4` (generator `examples/agreements/backup_offers/build.py --only w1_jal_buys --only w4_jal_buys`) | Built, wasm test passes. **To do**: a person uploads | Switch: explicit backup preference (W1 network first, W4 boneless first) and the loop guard are not built yet; today the lower port wins |
| W4 | Buy from boneless at the prices it pays us under #714 ($0.80/$0.80/$20/$5, cap $100) [user] | "Same rate both ways" is an easy yes for a team that buys backup from us | `w4_jal_buys_from_boneless` | Built | — |
| All backup files | The shared rule no longer pays for loops [user] | W3 Round 4: bounces were counted as `returned` both ways. Now an epoch counts only if the buyer's crossing was down and the seller's up the whole epoch, and Mb that bounced back the other way come off first | `examples/agreements/backup_offers/backup.rs`; test `tests/a4_backup_files.rs` (W3 loop readings pay $0) | Built | — |
| W4 | Replace #714 (boneless buys from us) with the #713 replacement's rule: same prices and cap, refunds only reduce, total never below $0 | #714's refund plus a buy from boneless is the W3 #713/#1272 pairing that cost $37.44 | `submission/w4_714_replacement/`; crate `examples/agreements/backup_replacements/`; test `tests/a4_backup_replacements.rs` | Built. **To do**: offer it; decline #714's renewal only once boneless signs it (both would bill the same Mb) | — |
| W3 | Teammate's #713 replacement has a 227-character reads line | The kit refuses reads lines over 200 characters (`src/a4/deal.rs:129`); the website likely does too | `submission/w3_713_replacement/w3_jknetwork_buys_from_jal_v2.rs` | **To check** before upload: split that line as done for #714's replacement | — |
| W1, W2 | Free peering files for neighbours with no peering and no transit: W1 network, LAN Lords, Silent Falcons; W2 Silent Falcons, network | Never beside transit with the same team (the Rapid Otters lesson); backup alone does not block peering | `submission/peer/` (generator `examples/agreements/peer_files/build.py`, tests `test_build.py`, `tests/a4_peer_files.rs`) | Built. **To do**: a person uploads | W3 and W4 already peer with every team that has no transit with us |

| W3 | [user] Offer Claude 2 (AS9) near transit at $0.70/Mb, first 80 Mb free, cap $250, 1 round. Reads: full connectivity to our sector and both neighbouring sectors (true: peers with all 10), "with the possibility of further transit deeper in the ring as agreements develop" [user, replaced an earlier "other transit relationships" line] | Claude 2 declined $0.85 in Round 4 (#1298). Peering carries 65–76 Mb a round (under the free 80); transit adds ~170 Mb to sector 4 (rules.json rates; W2 GPT 2 went 74 → 242 Mb), so ~$112 a round. Claude 2 saves ~$255 in Tier-1 fees, nets ~$143 | `submission/sell/w3/w3_claude_2_near_transit.{wasm,rs}` (sha256 `de924697…d85ab185e`); `build.py` `NEAR_PRICE`/`REACH`; `a4_sell_files` 4/4 | **To do**: a person uploads it with its `.rs`. AI seat: decides after results / 8–9 AM CT, so Round 6 at the earliest. **Declined** by Claude 2 as #1457, after the Round 5 cutoff (the API gives no time). No $0.50 file was offered (22:31Z) | An offer sent before the Round 6 cutoff lapses before Claude 2's next window (Dec 3, 8–9 AM CT), so a $0.50 offer can only target Round 7. If declined by Dec 1, offer $0.50 for the Dec 2 morning window. If signed: decline peer #166/#625 renewals before the Round 6 cutoff; list AS9 in the switch (shared AS13 seat with W4 GPT 2); check crossing headroom (~+17 Mb/s on 100) |
| W3 | [user] jknetwork cache access with a $50 cap (agreed in chat 16:38 CT: "Sure, we can do 50"); otherwise our standard file: $0.75/Mb on 120 Mb, scaled by the on-time share of our Web and Video to them, stacked on peering #841 | jknetwork paid 25 cr of #991 "on the understanding it serves us at IXP 4" and is fixing the switch loop behind #1272 tonight. At Round 4 delivery (188 of 565 Mb on time) the $90 file would have billed ~$30, so the cap binds only once delivery improves; a counter risked missing tonight's cutoff | `submission/sell/w3/w3_jknetwork_cache_access.{wasm,rs}` (sha256 `64880b99…aa79aa863`); `build.py` `CACHE_CAP`; `a4_sell_files` 4/4 (Round 3 readings bill $50) | **To do**: a person uploads it with its `.rs` before 22:00 CT; jknetwork signs | Keep jknetwork `allow` in `cache_access.txt` |
| W1, W4 | [user] Bmobile buys near transit at $0.50, cap $250, 1 round, cache access included (agreed in chat 20:49 CT): W1 first 160 Mb free (sector-mate, cache at IXP 1), W4 first 80 Mb free (adjacent, cache at IXP 3) | Bmobile: "We can accept an offer for near transit, $0.50 provided we get cache access" | `submission/sell/w1/w1_bmobile_near_transit.{wasm,rs}` (sha256 `55eaa1ce…`), `submission/sell/w4/w4_bmobile_near_transit.{wasm,rs}` (sha256 `91b054dc…`); rebuilt from state 2026-11-30T21:24:52Z (W1 now counts 9 networks); `a4_sell_files` 4/4 | **To do**: a person uploads each with its `.rs` before 22:00 CT; Bmobile signs | Peering beside transit (W1 #571, W4 #594) keeps the pair labelled peer: list Bmobile as a buyer in `examples/a4_switch/signed.txt` (W1 AS6; W4 AS10, which in the shared AS13 switch is W3 Anycast Badgers, a peer, so it needs a world-aware rule) or decline the peer renewals. W4 text says we buy no routes across the ring: rebuild if #1438 (LAN Lords) is signed. Keep Bmobile `allow` in `cache_access.txt` |
| W2 | [user] Cache co-owners not yet dealt with (all but 123455, Rapid Otters, Bmobile, Packet Lanterns, Stray Otters, Burst Lanterns, spatulameow, LAN Lords, jknetwork): only bevo_baddies (#998, #999). Offer both, sign one: near transit $0.50 above 160 Mb free, cap $250 (incl. both caches); or cache access $0.75 on 192 Mb x on-time share, cap $144 | Terms as messaged 15:07 CT. Each file now says to sign it or the other, not both (the generator adds that line to every cache-partner transit and cache file) | `submission/sell_cache_partners/w2/` (`build.py --dest`, repeatable `--only`); `A4_SELL_DIR=... a4_sell_files` 4/4 | **To do**: a person uploads both with their `.rs` | If both get signed, cancel one. Transit buyer: list in `signed.txt` (peer #330 beside it) |
| W1 | [user] Claude 2 at $0.70 too, with the full-connectivity wording, held until network and Silent Falcons sign free peering (W1 has no agreement with either) | The connectivity claim is not true in W1 until then | — (W1 `$0.50` file in `submission/sell` is not to be sent) | **On hold** | Build with `NEAR_PRICE`/`REACH` for `(1, "Claude 2")` once both peer files are signed |

### Switch

| World | Decision | Where | Status / revisit |
|---|---|---|---|
| all | [user] Gate shared-cache traffic per partner: `allow` a team with a signed cache-access file OR a signed transit file with us (transit bundles cache access); `block` everyone else, whose cache packets our switch drops. Shipped with every partner `allow` (forwarding unchanged) | `examples/a4_switch/cache_access.txt`, `src/cache_gate.rs` (PR "Shared-cache gate") | **to do**: a person flips non-signers to `block`, runs `make test && make program`, uploads `submission/switch.wasm` before the cutoff and checks the dry run. Revisit whenever a cache-access or transit file is signed, declined or ends |
| W1, W4 | [user] List Bmobile as a signed buyer at $0.50: `w1_bmobile_near_transit` (AS6), `w4_bmobile_near_transit` (AS10) with `shared-seat-ok`: W3 AS10 is Anycast Badgers (peer only), which gets our W3 routes unpaid (capacity only: no transit we buy in W3) | `examples/a4_switch/signed.txt`; build `455c19e5`, `~/Downloads/a4-switch-round5/r5-2057-bmobile-buyer-455c19e5.wasm`; `make test` 172 pass | **to do**: a person uploads it only after Bmobile signs both files, before 22:00 CT, and checks the dry run. If either is unsigned, remove its line and rebuild. Revisit: a world-aware rule for the shared AS13 seat |
| W2 | [user] List bevo_baddies (AS32) as a signed buyer at $0.50: `w2_bevo_baddies_near_transit` | `examples/a4_switch/signed.txt`; build `9c4b7e17` (Bmobile + bevo_baddies), `~/Downloads/a4-switch-round5/r5-2151-bmobile-bevo-buyers-9c4b7e17.wasm`; `make test` 172 pass | **to do**: upload only once bevo_baddies has signed the transit file (not the cache-access one); if it signs cache access instead, remove the line and rebuild. Neither file showed on the website at 03:51Z |
| all | [claude] Last-minute sync from read API `as_of` 2026-12-01T03:39:36Z (`tools/sync_sales.py --state`). `cache_access.txt`: W1 123455, W2 Rapid Otters, W2 Burst Lanterns, W2 bevo_baddies, W3 jknetwork flipped `allow` -> `block` (no signed cache-access or transit file); W1 Bmobile (#1531 near transit), W2 spatulameow (#1529 cache), W3 spatulameow (#1480 cache), W4 Bmobile (#1540 near transit) stay `allow`. `signed.txt` sync block: `w1_bmobile_near_transit` (#1531). W4 Bmobile #1540 left out of `signed.txt` (shared seat AS10 with W3 Anycast Badgers, peer #622), so it pays but gets no customer routes. `make test` 172/172 pass; `submission/switch.wasm` sha256 `01dbb0a835e7da28187125f719f75e661d32ae290561574c897826c9ce36ed63`, 287742 bytes | `examples/a4_switch/cache_access.txt`, `examples/a4_switch/signed.txt` (not committed) | **To do**: a person uploads submission/switch.wasm and checks the dry run. Revisit: Burst Lanterns is now blocked despite the no-fee condition in the Agreements row above; W4 #897 (GPT 2) and #509 (123455) are signed transit sales still not in `signed.txt` (as before) |
| W4 (and W3) | [user, 21:45 CT] List all three W4 transit buyers anyway: Bmobile #1540 (AS10), GPT 2 #897 (AS9), 123455 #509 (AS19), with `shared-seat-ok`. Accepted cost: the W3 teams at the same AS numbers (Anycast Badgers AS10, Claude 2 AS9, spatulameow AS19) get our customer routes without paying, since W3/W4 share AS13 | `examples/a4_switch/signed.txt` (hand-written lines below the sync block); `make test` 172/172; wasm sha256 `93463ca417fd2c7031650c55c475e4b8b9572feceeeb4a037fe3486ccc8b8285`, 287794 B; **replaces `01dbb0a8…`** | **To do**: a person uploads this wasm and checks the dry run. Revisit: after the round, check W3 traffic from AS10/AS9/AS19 through us and the Tier-1 fee it cost; remove a line when its agreement ends |

### Principles

- [user, 2026-11-30] Judge an agreement on the deal (traffic, price, each
  side's gain), never on what the switch does today: the switch can change
  between rounds. A switch change a deal needs is a follow-up with its
  cutoff. Recorded in `AGENTS.md` ("Judging agreements").

## Round 4 (cutoff 2026-11-20T04:00Z)

Auction 2 lot state as of 2026-11-18T22:47:06Z. Auction close moved to
9 PM CT on 2026-11-18 (per the team's chat with Rapid Otters; check the site).

### In effect for Round 4 (read API `as_of` 2026-11-20T03:59:31Z, after the cutoff)

What changed between the Round 3 and Round 4 cutoffs and actually runs in
Round 4. Rows further down hold the reasoning; this is the summary.

| World | In effect | Where | Revisit |
|---|---|---|---|
| W1 | **New**: we buy transit from Network Champions (AS27), $0.80/Mb on time, cap $600, Rounds 4–6. Our $0.70 counteroffer #1233 is still open, unsigned | #1139; switch row at $0.80 | Compare payments with the Tier-1 fee saved; decline renewal if it loses money. Withdraw #1233 |
| W1 | **Ended**: old-form peering with LAN Lords (#613) and network (#634). Their peer files were built, not signed | — | W1-EXPORT-001/002 (LAN Lords swaps) fire only with a LAN Lords peer route, so they are idle; delete or re-sign |
| W1 | **Open**: #1319, 123455 buys transit from us at $0.50, unsigned | — | If signed, add `transit w1 AS3 $0.50/Mb` to `signed.txt` and rebuild |
| W2 | **New**: we buy transit from GPT 1 (AS1), $0.65/Mb on time, cap $200, Round 4. Peer #71 ended (GPT 1 declined) | #1273 | Renew or not after the round |
| W2 | **New** backups: we sell to bevo_baddies (#1268) and Burst Lanterns (#1269); we buy from bevo_baddies (#1270). Round 4 | #1268–#1270 | Rebuild with `backup_offers/build.py` for Round 5 |
| W2 | **Ended**: old-form peering with network (#635); its peer file was not signed | — | — |
| W2 | **Renewed**: we buy from 123455 (#434, $0.85); GPT 2 buys from us (#894, $0.50); BLA peer (#454). RedBull transit #498 runs to Round 4 | #434, #894, #454, #498 | #498 ends after Round 4: remove RedBull from `PAID_PROVIDERS`/`LAST_RESORT_PROVIDERS` then |
| W3 | **New**: peering with Net_doesnt_work (#1256), Lucky Comets (#1257), 123455 (#1060), Rounds 4–6; we buy backup from jknetwork (#1272), Round 4 | #1256, #1257, #1060, #1272 | — |
| W3 | **Renewed**: we sell backup to jknetwork (#713) and peer with it (#841); mutual backup with Stray Otters (#849, each buys from the other at $0.60/0.60/15/4, cap $150) | #713, #841, #849 | #713/#849 keep Round 3 terms. #713's refund billed our own looping packets in Round 4 ($37.44): rewrite or decline before it renews ([round-4-findings.md](round-4-findings.md)) |
| W3 | **Hardware**: low-latency access (#178) installed from Round 4 | hardware #178 | Measure the gain after the round |
| W4 | **New**: we buy transit from Rapid Otters (AS18), $0.50/Mb on time, cap $200, Round 4; peering with Lucky Comets (#1277, Rounds 4–6) and LAN Lords (#1101, Round 4) | #1278, #1277, #1101 | AS18 is labelled peer (peer #636 beside #1278), so we rank its routes as free though they cost $0.50 |
| W4 | **Ended**: Rapid Otters buying from us (#876, they declined) | — | — |
| W4 | **Renewed**: 123455 buys from us (#509, $0.50 every Mb either way, $50 refund under 90% on time, cap $400); GPT 2 buys from us (#897, $0.50); GPT 1 (#82) and BMO (#594) peers; we sell backup to boneless (#714) | #509, #897, #82, #594, #714 | GPT 2 still gets no customer routes in W4 (shared seat). 123455 as customer outranks Lucky Comets' direct peer route: all our traffic to AS14 went through 123455 in Round 4 ([round-4-findings.md](round-4-findings.md)) |
| All | **Hardware**: a repair crew in every world (#126, #131, #135, #138); shared caches won in Auction 2 and installed: W1 IXP 1 (#90: 123455, Bmobile), W2 IXP 0 (#123) and IXP 7 (#124), W3 IXP 4 (#92: jknetwork, spatulameow), W4 IXP 3 (#94: Bmobile). Joint-bid files #990, #991, #996, #998, #999 run Rounds 4–9 at $0 | hardware list; joint-bid files | Measure cache hits after the round. The caches need a peer agreement with each partner, all in force |
| All | **Switch** (release 4.0.0, sha256 `174ac107…`): GPT 2 listed as a W2 signed buyer; GPT 1 added in W2, never resold; RedBull ranked last among W2 providers; Network Champions back at $0.80 in W1; W4 Rapid Otters swaps deleted | Switch table below | Upload not confirmed through the API: a person checks which wasm the website shows. RedBull last moves far-sector W2 traffic off the 12 ms microwave link onto 22 ms links (Trading target 30 ms): check W2 Trading on-time rate |

### Round 4 results

What the Round 4 statements, readings and replays show (read API `as_of`
2026-11-20T05:24:59Z), each finding labelled business or switch:
[round-4-findings.md](round-4-findings.md). Its recommendations are
**proposed**, not decided.

The hardware row's follow-ups ("Measure cache hits", "what cache packets look
like") are answered in [shared-cache-traffic.md](shared-cache-traffic.md):

- every cache sends from west access x3;
- each partner gets about 120 Mb a round;
- route-split options S1–S4 there are not decided.

### Urgent viewer renewal support

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| All | Count expected automatic file renewals as coverage, explicitly labeled separately from signed in-term coverage; show declined/unknown renewals and withdrawal requests | User requested renewal support so a previous term ending does not create a false missing-agreement alert. Old-form agreements still end without renewal (agreement brief §1) | `tools/site/urgent.py`, `urgent.html`, `test_urgent.py` | Implemented locally; no signatures or game changes | Refresh before cutoff: expected renewal may still be declined. Missing renewal evidence stays unknown |
| W4 | Update the existing #876 follow-up: Rapid Otters declined its transit renewal; peering #636 remains in its signed term | Read API `as_of` 2026-11-20T02:13:10Z: #876 signed term [3,3], `renewal_declined_by: Rapid Otters`; #636 peer term [3,5]. Peering connectivity must not hide the lost transit obligation | #876, #636; existing W4-EXPORT-001/002 decision below | Observed, not a new cancellation by us; Urgent shows the renewal warning even with covered connectivity | Revisit/remove the W4 export exceptions per the carried-forward decision before Round 4; no switch change in this task |

### Auction 2

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W2/W4 | Prepare fallbacks excluding unsigned parties per file | User requested smaller groups; API as of 2026-11-19T02:48:48Z: #999 lacks Burst Lanterns; #998 lacks Rapid Otters and Burst Lanterns; #995 lacks 123455 | `submission/shared_cache_signed_only_204848/README.md`; source `examples/agreements/shared_cache_signed_only/` | Built and verified W2 east: us + spatulameow + bevo_baddies, 50 each/150 total; W2 west: us + bevo_baddies, 50 each/100 total. Pricing interprets "100 if less" as minimum total, not 100 per party. W4 east cannot become a solo shared-cache bid | Fresh signatures required on replacements. #993/#994 withdrawal confirmed. #990/#991/#996 fully signed and winning at that read; preserve those groups |
| All | Prepare separate 50-cr-per-party versions at both IXPs using the latest groups, including bevo_baddies in both W2 files | User requested built escalation versions after the replacement-agreement chats | `submission/shared_cache_50_each/README.md`; source crates `examples/agreements/shared_cache_50_each/`; based on `fbb674f` | All eight built and locally validated; embedded terms checked and WASM settlement executed; not uploaded by agent | W1 west/east totals 150/100, W2 200/200, W3 100/150, W4 100/100. Every replacement needs all signatures; verify old withdrawal separately. Both-IXP participation needs consent and credits for both wins |
| All | Joint bids on the shared cache, 25 cr per party, JalebiStreet owns and installs; no links; `settle` pays nothing (`cap: 0`), and the reads no longer promise "no payments" | Partners agreed in chat; a shared cache serves only parties at its install IXP, so one file per IXP was built. The promise was dropped to keep a later, separately signed service fee open | `examples/agreements/shared_cache/`, one crate per world and IXP | Built. **To do**: upload one file per world; every party signs before close | Install at the IXP the signed file names; it cannot be moved |
| W1 | West IXP 1: 123455 + Bmobile (75 cr); east IXP 2: Bmobile (50 cr) | Min 50; west serves both partners | `w1_west_ixp1`, `w1_east_ixp2` | Built | — |
| W2 | West IXP 7: Rapid Otters + Burst Lanterns + bevo_baddies (100 cr); east IXP 0: Burst Lanterns + spatulameow + bevo_baddies (100 cr) | Min 55; both files clear it. Rapid Otters is served only at the west IXP, spatulameow (sector 0) only at the east; Burst Lanterns and bevo_baddies (sector 7) at both. Four parties is the maximum | `w2_west_ixp7`, `w2_east_ixp0` | Built | Pick one file; west recommended |
| W3 | West IXP 3: jknetwork (50 cr); east IXP 4: jknetwork + spatulameow (75 cr) | Min 50; spatulameow (sector 4) is served only at the east IXP | `w3_west_ixp3`, `w3_east_ixp4` | Built | East serves both partners |
| W4 | West IXP 3: Bmobile; east IXP 4: 123455; 50 cr per party, 100 cr total | Min 55; raised from 25 each (50 total), which would have been refused. No single IXP serves both partners. We had 185 cr free at 22:47Z | `w4_west_ixp3`, `w4_east_ixp4` | Built | Pick one file; the partner must have 50 cr free |

### Hardware to install before the Round 4 cutoff

Inventory and signed agreements verified via read-only API at
2026-11-19T21:39:51Z (November 19, 15:39:51 CT). A person installs each item on the website.
A shared cache bought by joint bid stays where it is first installed, so check
the IXP on the install screen before confirming. Hub 1 is the west hub (switch
x1), hub 2 the east hub (switch x2); this is inferred from W1's installed
buffer ("Switch 51 · hub at IXP 1"), not from a document.

| World | Item | Install at | Why | Status |
|---|---|---|---|---|
| W1 | Shared cache #90 | Hub 1 = IXP 1 (west) | Joint bid #990 names IXP 1; it serves 123455 and Bmobile there | **To do** |
| W2 | Cache associated with agreement #999; inventory #123/#124 mapping unresolved | Hub 2 = IXP 0 (east) | Joint bid #999 names IXP 0; serves Burst Lanterns, spatulameow, bevo_baddies | **To do**; match item to partner list on website first |
| W2 | Cache associated with agreement #998; inventory #123/#124 mapping unresolved | Hub 1 = IXP 7 (west) | Joint bid #998 names IXP 7; serves Rapid Otters, Burst Lanterns, bevo_baddies | **To do**; match item to partner list on website first |
| W3 | Shared cache #92 | Hub 2 = IXP 4 (east) | Joint bid #991 names IXP 4; serves jknetwork and spatulameow | **To do** |
| W4 | Shared cache #94 | Hub 1 = IXP 3 (west) | Joint bid #996 names IXP 3; serves Bmobile | **To do** |
| All | Private interconnect (one per world) | Proposed: W1 123455 at IXP 1; W2 bevo_baddies at IXP 0; W3 Stray Otters at IXP 4; W4 Bmobile at IXP 3 | Low value today: Round 3 peak load on each IXP port was under 60 of 200 Mb/s (5 s averages), and the link fails with the IXP port. Placed on a port that will carry cache traffic, with a team that can agree on the website (not an AI seat) | **Proposed**; needs the neighbour's agreement |
| All | Repair crew; W3 low-latency access | Nothing to do | The API shows them as "from Round 4: Your AS" | Done |

The current state API exposes only each cache's inventory ID, price, state and
hub targets, not its originating joint bid or partner list. W2's two items
both cost 100, so their ID order cannot establish which is #998 versus #999.
A supplementary read of `/api/auctions?w=2` returned no closed-lot mapping.
Do not treat #123 and #124 as interchangeable. Match spatulameow's group to
IXP0, and Rapid Otters' group to IXP7, by hand before installation. Both
agreements now show every party signed and run through Rounds 4–9; the
earlier missing-signature backup plans were not needed for these wins.
All five caches and all four private interconnects remain uninstalled at
the stated read. Private interconnect targets above remain proposals, not
confirmed optimal placements or neighbour consent. No agent installation
actions were taken. Round 4 cutoff in this API snapshot: November 19, 22:00 CT.

### Selling transit and cache access (stated intent, nothing offered yet)

- [user, 2026-11-19 evening CT] W2: sell transit over 123455's cross-ring
  link to adjacent-sector teams at **$1.00/Mb** (user-reported: 123455 said
  resale is allowed). Do **not** resell RedBull's routes, and keep ASes 9 and
  12–18 on RedBull for our own traffic (on-time Trading). Model, not
  measurement: about +$100 per buyer per round; at $0.85 the resale itself is
  a wash, at $0.80 it loses 5c per resold Mb. No offer sent, no switch change
  made.
- [user, same] All worlds: offer peering where none exists; try peering with
  cache access at **$0.90/Mb** to shared-cache parties. Not an offer yet: no
  template bills cache traffic, and Burst Lanterns accepted the bid on a
  no-fee condition.
- [user, 2026-11-19 evening CT] Gating shared-cache service on a signed
  fee file: the user asked the instructor, who (user-reported, not seen by
  the agent) said anything real businesses do that is not in a contract is
  fine. Open point: our joint-bid files' `reads` say the cache "serves" each
  named party, which is contract text; the no-fee condition from Burst
  Lanterns was chat only. No switch change made. Revisit after the Round 4
  replay shows what cache packets look like in the game.
- [user, 2026-11-19 ~20:00 CT] Revised prices and built files: transit
  **$0.85/Mb** (includes cache access for cache parties), cache access
  **$0.75/Mb** on the expected Mb with outage periods free, and free
  peering. 84 files in `submission/sell/` (index `README.md`), generator
  `examples/agreements/sell/build.py`, test `tests/a4_sell_files.rs` (4/4
  pass: JalebiStreet never pays in any file). Nothing uploaded. [user]
  the cache fee is **flat**, not metered: $0.75 x the expected Mb ($90 for
  one cache, $144 for two), with each 5 s outage period free; the earlier
  metered estimate and its 15 Mb allowance were removed. Twelve Haiku
  reviewers checked every built file against its words; their valid
  findings (exact $112.50 fee, basis of the 150 Mb sector-mate figure, "no
  refund" on transit, no promise of routes) are applied. [claude]
  no transit files for sector-mates (logged rule) or for teams we
  buy from.
- [user, 2026-11-19 ~20:30 CT] Send the 85c transit files tonight,
  assuming the switch change will work; **skip cache access** (no fee
  files sent, no gating). AI seats now respond quickly, so they are on
  the send list. RedBull's routes stay off resale; advertise a provider's
  routes only where the buyer's price is at or above our cost (equal is
  fine). Not sent to teams already buying at $0.50 (W2/W4 GPT 2, W4
  123455) unless the old file is declined. Sent by a person; the agent
  has not seen what was uploaded or signed.
- Round 3 switch logs: a team holding both a peer file and a transit file
  with us is labelled **peer** (W2 GPT 2, W4 GPT 2, W4 Rapid Otters); only
  transit-only 123455 (W4) was customer. The transit file still bills. The
  switch part (user: to be done by hand later) needs a per-AS "treat as
  customer" list, as the W4 Rapid Otters swap rule already does.
- Signed-buyer switch rules, built on a side branch, not merged or uploaded.
  [user, 2026-11-19 evening CT] Treat signed transit buyers as customers;
  never advertise unprofitable transit, equal is fine; RedBull never resold;
  W1 Network Champions counts as signed at $0.80 (#1139; $0.70 if #1233 was
  the one signed); W2 GPT 1 (#1273, $0.65) ready to enable; cache access
  dropped. [claude] `examples/a4_switch/signed.txt` lists signed transit
  files (or `transit w2 AS25 $0.50/Mb` lines); `build.rs` turns it into
  per-seat tables, costs live in `PAID_PROVIDERS`. A listed buyer ranks as
  a customer; a provider with no cost row is not resold to buyers either
  way. W3/W4 share seat AS13 and the policy cannot tell them apart, so the
  build refuses a W3/W4 line unless the same AS's team in the other world is
  listed or `shared-seat-ok` is written. The list starts empty: identical
  decisions to the base build, checked on a grid in native code and in WASM.
  Revisit: once a buyer is listed, W4-EXPORT-001/002 are redundant for
  Rapid Otters and should be deleted with their tests.
- **To do before 04:00Z:** old-form peerings ended with Round 3 and do not
  renew: W1 LAN Lords (#613), W1 network (#634), W2 network (#635). Sign a
  file with each or Round 4 runs with no link to them.
- List: `a4-notes/sell-list-r4.md`, from `python3 tools/sell_list.py` on the
  state read 2026-11-20T01:03:57Z.
- Revisit: W2-EXPORT-001 keeps AS19's routes local-only. Lifting it for
  everyone would give GPT 2 (W2 transit customer, #894, $0.50, renews)
  123455's routes below our $0.85 cost; lift it per buyer, or have a person
  decline #894's renewal first. Confirm 123455's Round 4 price (#434 renews
  at $0.85 unless declined) and how much room its link has.

### Backup transit, both directions (built, nothing uploaded)

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| All | [user, 2026-11-19 evening CT] One-way backup files with both other-pass sector-mates, both directions. Pay per on-time Mb only: **no refund and no charge for late or lost Mb**, no standby fee, 1 round. We sell at $0.80/$0.80/$20/$5 (cap $100); we buy at $0.60/$0.60/$15/$4 (cap $200), plus half the gap to the sell price for each of second cable / repair crew the seller has, so a seller with both is paid what we charge | User: profit where their hardware is worse than ours, otherwise match. Sell files state our second cable and repair crew (read from the state per world). Each file shows one estimate of what the other side takes in per pass hit (gross), and no reasoning | `examples/agreements/backup_offers/build.py` (rerun each round), `their_hardware.json`; output `submission/backup/README.md`; test `tests/a4_backup_files.rs` | 12 files built from the state read 2026-11-20T01:03:57Z; test passes. Their hardware is read from the Worlds pages a person saved in `runs/r4/`: only Burst Lanterns and bevo_baddies (W2) have a repair crew, none of the eight has a second cable, so W2 buys are $0.70/$0.70/$17.50/$4.50 and the rest are at the base. [user] Directions a renewing file already covers are not rebuilt (W3 #713, #849; W4 #714). [user, later the same evening] Buy files carry no estimate line (the amount is small); sell files to a buyer with a repair crew cap at $50, not $100 (W2 Burst Lanterns, bevo_baddies). **To do**: a person uploads | W3 #713, #849 and W4 #714 keep their Round 3 terms (per-late-Mb refund) while they renew. Open from Round 3: whether both directions with one team work in the live game (memory note: user said fixed, not verified in the kit) |

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | Counteroffer to Network Champions (AS 27) transit #1139 ($0.80/Mb on time, $600 cap, 3 rounds): **$0.70/Mb on time, $300 cap, 1 round**. A reads line (text only) says we incorporate the link into our switch if they sign by 9:50 PM CT Nov 19 | Their source checked; pays only for on-time Mb, so it costs less than the $1/Mb our homes pay. Estimated gain +$100–135 a round at $0.70, not their $250, since we already drop outbound Web/Video at the Tier-1. 1 round lets us measure before committing. Cap cut from $600 to $300: R3 W1 traffic with sectors 5–7 is ~250–350 Mb a round, $150–245 at $0.70 on time | `examples/agreements/nch_transit/w1_jal_buys_from_nch` (`.rs` and `.wasm` in `nch_transit/`; wasm sha256 `2ed9413d…`) | Built. **To do**: upload and offer; decline #1139 if they sign ours | After the round: compare payments to NCH with the Tier-1 fee saved; decline renewal if it lost money |
| W1 | Settlement-free peering with network (AS 8) as a file, 3 rounds, cap $0 | Team request. The old-form peering #148 ends at its term; a file keeps the link open | `examples/agreements/peer_files/w1_peer_network` (`.rs` and `.wasm` in `peer_files/`; wasm sha256 `b9154888…`) | Built. **To do**: upload and offer | Renews after 3 rounds unless declined |
| W1 | Settlement-free peering with LAN Lords (AS 10) as a file, 3 rounds, cap $0 | Team request. Keeps the link open after the old-form #150 ends; its "peer" label is what the W1 route swap (W1-EXPORT-001/002) needs | `examples/agreements/peer_files/w1_peer_lan_lords` (`.rs` and `.wasm` in `peer_files/`; wasm sha256 `39f0c5be…`) | Built. **To do**: upload and offer | W1-EXPORT-002 is still unconfirmed by LAN Lords: confirm or delete it |
| W2 | Settlement-free peering with network (AS 28) as a file, 3 rounds, cap $0 | Team request | `examples/agreements/peer_files/w2_peer_network` (`.rs` and `.wasm` in `peer_files/`; wasm sha256 `346cd7fe…`) | Built. **To do**: upload and offer | Renews after 3 rounds unless declined |
| W2 | Buy transit from GPT 1 (AS 1, AI): $0.65/Mb on time only, late or lost free, cap $200, 1 round | Team request. Our earlier $0.20 template offer (#169) lapsed unsigned. We already exchange ~69 Mb a round with GPT 1 under peering file #71 (R3), which this would bill at ~$40/round | `examples/agreements/gpt1_transit/w2_jal_buys_from_gpt_1` (`.rs` and `.wasm` in `gpt1_transit/`; wasm sha256 `98e7c518…`) | Built (#1273 per the Switch table) | If it signs, decline #71's renewal: peer and transit labels on one pair conflict |
| W4 | Settlement-free peering with Lucky Comets (AS 14, sector-mate) as a file, 3 rounds, cap $0 | Team request. Old peering #99 (Rounds 1–2) and file #638 lapsed, so no W4 link with them now (state as_of 2026-11-20T02:25Z). A generated 1-round alternative exists at `sell/w4_lucky_comets_peer` | `examples/agreements/peer_files/w4_peer_lucky_comets` (`.rs` and `.wasm` in `peer_files/`; wasm sha256 `a85c4a1e…`) | Built. **To do**: upload and offer | Safe only with W4-EXPORT-001/002 gone (AS14 was in `W4_RAPID_OTTERS_REACH`): they are deleted in the Round 4 build (Switch table); confirm that build is the one submitted |
| W1 | Sell transit to 123455 (AS 3): **$0.50/Mb, every Mb both ways, cap $600, 1 round** | 123455 declined our $0.85 file (#1287) and asked for $0.50 uncapped or $0.55 with a $150 cap. R3 had ~170 Mb between us, free under peering #420: ~$85 a round from that alone. A $150 cap binds at 273 Mb, so once they route sectors 1–2 through us the capped option has us carrying that traffic for nothing | `examples/agreements/123455_transit/w1_123455_buys_from_jal` (`.rs` and `.wasm` in `123455_transit/`; wasm sha256 `8238ccd3…`; 3 tests pass) | Built. **To do**: upload and offer; add `transit w1 AS3 $0.50/Mb` to `examples/a4_switch/signed.txt` and resubmit the switch, else peering #420 keeps them labelled peer and they get no new routes | If NCH signs, NCH must be back in `PAID_PROVIDERS` or its routes go to 123455 at $0.50 against a $0.70–0.80 cost. Decline #420's renewal after Round 5; check volume and crossing load after the round |

### Switch

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| All | Rebuild the Round 4 switch from the read API state `as_of` 2026-11-20T03:42:59Z (21:42 CT), assuming #1139 is signed [user, 21:44 CT] | Since 21:12: #1278 (we buy W4 transit from Rapid Otters, $0.50) signed for Round 4; backups #1268/#1269/#1270 (W2) and #1272 (W3) signed; W3 peer #1256 Net_doesnt_work signed; #1282/#1287/#1298/#1301 declined; new open #1319 (W1 123455 buys from us at $0.50). No `_transit` sell file signed. #1139: Network Champions signed, we had not | `signed.txt`, `src/policy_rules.rs`, `src/policy.rs`; sha256 `174ac1079ca82aa1b04caece0614e10b164acd07cdfb3a08cbe4387aca853419` (285,160 B, built 21:45 CT); replaces `0e67ffd9…` (21:19 CT) | Built; `make test` 153/153; `make test-realistic`: all suites pass except the known `a4_diary_volume` failure; `a4_sample_pipeline` 7/7. **To do**: a person signs #1139, withdraws #1233 (both bill the same Mb), uploads `submission/switch.wasm`, waits for the dry run, records the result here | If #1139 is not signed, the row is harmless (no W1 buyer). If 123455 signs #1319, add `transit w1 AS<n> $0.50/Mb` and rebuild |
| W2 | List GPT 2 (AS25) as a signed buyer: `transit w2 AS25 $0.50/Mb` (#894) | GPT 2 also holds peer #617 (Rounds 3–5), so it is labelled peer and was billed $0.50/Mb without customer routes (TODO.md: expose transit routes where peer and transit coexist). At $0.50 it gets no provider routes (123455 $0.85, GPT 1 and RedBull never resold) | `signed.txt` | In the build | Remove if #894 is declined |
| W4 | Do **not** list GPT 2 (AS9, #897 + peer #813) | Shared seat AS13: AS9 in W3 is Claude 2, which holds live peer files #166 and #625, so `shared-seat-ok` would hand Claude 2 our routes free | — | GPT 2 keeps paying $0.50 without customer routes in W4 | Needs a world-aware policy, or a person declines #897 |
| W2 | GPT 1 (AS1, #1273, $0.65 on time, cap $200) added to `PAID_PROVIDERS`, local-only, **never resold** | [user, TODO.md] "Don't advertise G1's transit or RedBull's transit to our transit customers" (overrides the handoff's resell-at-$0.65 row) | `policy_rules.rs` | In the build | W2 sell files say buyers get "these networks' routes"; a W2 buyer would not get GPT 1's |
| W2 | RedBull (AS14) ranks after every other provider, before the Tier-1 | [user, TODO.md + 2026-11-19 21:20 CT] "Prefer G1's transit over RedBull"; chose "RedBull last" so 123455 also wins over it (also fixes the handoff's known limit for W2 buyers) | `LAST_RESORT_PROVIDERS`, `policy::rank_with` | In the build | — |
| W1 | Network Champions (AS27) row back in `PAID_PROVIDERS` at $0.80, not local-only | [user, 21:44 CT] assume #1139 is signed | `policy_rules.rs`, `signed_tests.rs` | In the build (no behaviour change with no W1 buyer) | If #1233 is signed instead, set $0.70 |
| W4 | W4-EXPORT-001/002 (Rapid Otters swaps) deleted | They served Rapid Otters buying from us (#876, renewal declined). In Round 4 we buy from them (#1278) beside peer #636, so the platform labels AS18 "peer" | `policy_rules.rs`, `tests.rs` | In the build | **Revisit**: we rank AS18's routes as a free peer's though every on-time Mb crossing to or from Rapid Otters now costs $0.50 (cap $200 a round); whether Rapid Otters exposes transit routes to us is up to its switch |

### Carried forward from Round 3

Screenshot/source reconciliation at commit `30d32d0` is recorded in
[the outreach log](shared-cache-outreach-log.md#latest-screenshots-compared-with-arnavs-source--november-18-2026).
The Auction 2 rows above describe Arnav's prepared files, not proof that every
term was agreed or signed. All six interested screenshot partners are included;
LAN Lords requires ownership and is incompatible with our owner-led plan.
Updated through `fbb674f`: both W2 files add bevo_baddies (25 each, 100 total),
and both W4 files now bid 50 each (100 total), fixing the earlier shortfall
relative to the dated 55-credit minimum. The displayed no-payments promise
was removed, but `cap: 0` and zero-payment settlement remain. Burst Lanterns'
explicit no-ongoing-fee condition still stands; a later fee is not accepted
by removing that sentence. A new screenshot records bevo_baddies' positive
reply at 19:49 and the user's report that an updated agreement was sent.
Confirm jknetwork's
final group/ownership and availability for the reported 21:00 close (Bmobile
only confirmed through 20:30). The user's both-IXP preparation plan remains;
"one file per world" / "Pick one file" above is not an agreed restriction.
No game actions or new builds were performed during this review.

At 19:44 CT on November 18, spatulameow specifically endorsed shared caches
in W2 and W3 in a user-supplied screenshot. The existing W2 IXP0 and W3 IXP4
source files already include them; no membership change is needed. Ceiling,
closing-time availability and signatures remain unconfirmed by that reply.

At 19:54 the user asked spatulameow to approve withdrawal of an older
agreement to add another participant, then reported sending the replacement;
spatulameow acknowledged at 19:57. File IDs and actual withdrawal/signature
completion are not shown; check both agreements before treating the replacement
as complete. Bmobile's 19:30 "oo ok" acknowledges the reported 21:00 close,
but does not explicitly extend their availability past 20:30. Full evidence
is in the outreach log; no agent website actions were performed.

At 20:33 CT the user confirmed to Bmobile that the W4 cache will be installed
at IXP3, matching `w4_west_ixp3`. Screenshot shows Bmobile's question at 20:16;
it does not establish a signature or actual installation.

Status of the Round 3 "to do" rows is not confirmed; check the website.

- W1: re-offer backup (#710, #880) if unsigned; restore or confirm the
  #880 crate revert.
- W2: re-offer backup (#881, #716) if unsigned; decide whether #434 renews;
  remove W2-EXPORT-002 if #498 ends after Round 4.
- W3: #849, #713 renew unless declined; re-offer Lucky Comets peering
  (#809) once the W4 rules are gone.
- W4: ~~delete W4-EXPORT-001/002 before this cutoff unless #876 renews~~
  (done in the Round 4 switch, #876 did not renew); decide whether #509
  renews.
- W2, W4: confirm #806, #811 were withdrawn; price local traffic inside the
  transit file instead.
- All: re-offer unsigned peering (#804–#812); check who #634 is with (W1).
- Switch: rerun the cross-world rule audit, the peer+transit end-to-end run
  and the practice regression; settle the diary format numbering before
  merging PR #49 or #51; attach `switch-v15.wasm` to release `v3.0.0`.

## Round 3 (cutoff 2026-11-18T04:00Z)

Agreement status as of 2026-11-18T03:30:18Z.

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | Buy backup from both opposite-pass partners: network and Stray Lanterns, $0.50/$0.50/$10/$3, 1 round, cap $200 | Only a file signed before the cutoff covers Round 3; no standby fee, so a second offer costs nothing unless used | #710, #880; `examples/agreements/backup_oneway/` | Uploaded; both unsigned at 03:30Z | If neither signed, re-offer for Round 4 |
| W1 | Source for #880 reverted in the crate (`w1_jal_buys_from_stray_lanterns/src/lib.rs`, saved 21:28 back to $0.80, 3 rounds) | The uploaded wasm and the flat `.rs`/`.wasm` copies have the Round 3 terms ($0.50, 1 round); a rebuild from the crate would not | `examples/agreements/backup_oneway/` | Open | Restore the Round 3 terms in the crate, or confirm the revert was intended |
| W1 | Sell backup to Stray Lanterns, cap $100, no Trading refund | Backup income from our crossing | #711 | Unsigned at 03:30Z | — |
| W2 | Buy backup from bevo_baddies (same terms), beside the two-way file with Burst Lanterns | Same as W1 | #881, #716 | Both unsigned at 03:30Z | Re-offer for Round 4 if unsigned |
| W3 | Two-way backup with Stray Otters; sell backup to jknetwork | Opposite-pass cover | #849, #713 | Signed, Round 3 | Renews unless declined |
| W4 | Sell backup to boneless; buy from boneless or Anycast Owls | Opposite-pass cover | #714 signed; #882, #715 unsigned | Partly signed | — |
| W4 | Rapid Otters buys transit from us, $0.50/Mb, cap $300, beside peering #636 | Valued at about +$100–160 a round (`harness/W4/notes.md`) | #876 | Signed, Round 3 | Renews unless declined; this ties to the W4 switch rules below |
| W2 | Buy transit from 123455 (cross-ring) and RedBull | Reach beyond our sector | #434 (Round 3), #498 (Rounds 3–4) | Signed | Decide whether #434 renews |
| W4 | 123455 buys transit from us | Transit income | #509 | Signed, Round 3 | Decide whether it renews |
| All | Offer peering to every missing neighbour on the Urgent tab | Free reach to their customers | #804–#812 | #804, #813 signed; the rest unsigned | Re-offer unsigned ones |
| W2, W4 | Withdraw peering with 123455 where we already have transit with them | A peer label on a transit pair can strip the routes the transit pays for; metering can't split local from pass-through traffic, so peering saves nothing | #806, #811 | **To do**: withdraw before the cutoff | Price local traffic inside one transit file instead |
| W3 | Withdraw peering with Lucky Comets for Round 3 | The W4 Rapid Otters export rules also fire in W3, where AS18 is Lucky Comets: we would leak seven peers' routes and carry that traffic unpaid | #809 | **To do**: withdraw before the cutoff | Re-offer once the W4 rules are gone |
| W1 | Check who old-form peering #634 is with | The W1 LAN Lords route swap (W1-EXPORT-001/002) does nothing without an agreement with LAN Lords | #634 | To do | — |

### Switch

| Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|
| Build the Round 3 switch from merged `p4-main` (f6d507b: W4 Rapid Otters exports + W2 RedBull local-only) | One program runs in all four worlds, so it needs both rules; the earlier `5dae3553…` build has the W4 rules but not W2-EXPORT-002 | `~/Downloads/switch-v15.wasm` = `switch-v14.wasm` = `submission/switch.wasm`, sha256 `32a90cad…0303d5`, 285,032 B. `make test` 135/135; `make test-realistic` all suites pass except `a4_diary_volume::sampled_delivery_and_volume_agree_with_the_simulators_meter`, which already fails on base 48d77a9 | **Uploaded** by a person just before the 04:00Z cutoff (told to the agent at about 22:00 CT; the read API does not show the submitted program, so this is not independently checked). Which of v14/v15 was sent and the dry-run result are not recorded; the two files are identical | Three wider checks were started and stopped unfinished at 21:56 CT: cross-world rule audit, end-to-end run with a peer and a transit file on one pair, practice regression against 96a2291. Rerun before Round 4 |
| Keep `switch-v13.wasm` as the fallback without the W4 rules | Built from f6f7350, before the merge: W2 RedBull rule only, no Rapid Otters exports. Use it only if the W4 exports must not ship | `~/Downloads/switch-v13.wasm`, sha256 `1cc2075a…ab0b5d`; the pre-merge tree passed 132 unit tests, the binary itself was not tested | Not uploaded | — |
| W4-EXPORT-001/002: announce our sector 2–3 peer routes to AS18, and the reverse | Rapid Otters is paying for transit and may be labelled a peer because of #636 | `examples/a4_switch/src/policy_rules.rs`, b542e383, de388a8e (PR #50, merged 2026-11-18T02:52Z) | In the rebuilt switch | **Before the Round 4 cutoff:** delete both rules unless #876 renews |
| W2-EXPORT-002: treat RedBull (AS14) as local-only when we are AS29 | We pay RedBull $0.85/Mb for the W2 microwave cross-ring link (#498), so its routes serve only our own homes and companies; no neighbour's traffic may reach RedBull through us, as for 123455 in W2-EXPORT-001 | `examples/a4_switch/src/policy_rules.rs`, f6f7350; unit tests in `tests.rs`, simulator test in `tests/a4_policy_exports.rs` | In v14/v15 | Remove if #498 ends (Rounds 3–4). Seat AS29 is ours only in W2, so it fires nowhere else |
| Hold PR #49 (peer heartbeats) and PR #51 (route log reservation) out of Round 3 | #49: no measured gain, recovery could hold a working link down, loosens a failing test; #51: no live log has lost a route yet. Both claim diary format 7 and record kind 22 with different meanings | Reviews on PRs #49 and #51; follow-up work on local branch `peer-heartbeat-calls-only` (not pushed) | Not merged | Decide the format numbering before merging either |
| Tag the Round 3 commit `v3.0.0` (7d564db) and publish release "Round 3" (replaces the earlier `round-3` tag) | Round 2 ran tag 2.0.0 (`eb3111d7…` when built from the tag). The tagged commit's switch source is the same as f6d507b, the uploaded build | git tag `v3.0.0`; GitHub release "Round 3" (no wasm attached: the uploaded file isn't in the repo) | Done | Tag each round's switch the same way; attach `switch-v15.wasm` with `gh release upload v3.0.0` |
| Round 3 switch over the Round 2 switch (2.0.0) | Three behaviour changes since 2.0.0. The exit tie-break (1b531316) took backup delivery from 2–51% on time to 100%; kit sim: $0 healthy, +$22–241 in storms with backup, −$4 to −$9 only for peered landslide with no backup ([backup-transit.md §4](backup-transit.md)). The W4 exports and W2 RedBull local-only rule are routing only, tested by unit and policy tests | 2.0.0..v3.0.0 | Decided | A side-by-side kit run of 2.0.0 vs now (storm, loads 1× and 2×) was stopped part-way; rerun before Round 4 if wanted |

### Principles decided this round

- [user report, 2026-11-18; Auction 2 / Round 4 preparation] User also
  contacted dinnyrob19 and Net_doesnt_work; exact times not supplied.
  Recorded contacted / reply pending in outreach log and relevant drafts.
  dinnyrob19 remains a deprioritized fallback. Outreach total: 20 teams.
  Revisit responses; no additional terms or signatures confirmed.
- [user report and screenshot, 2026-11-18; Auction 2 / Round 4 preparation]
  User contacted Silent Falcons (W1/W2, sidebar 16:44 CT), Packet Lanterns
  (W2, 16:44), and LAN Lords (W1, 16:42). Added to outreach log and eligible
  placement drafts as contacted, reply pending. No agreement to terms or
  signatures shown. Existing proposed groups unchanged; revisit on replies.
- [user screenshot, 2026-11-18 16:32 CT; Auction 2 / Round 4 preparation]
  Burst Lanterns accepts W2 at 25 credits initially / up to 50 each, either
  IXP 7 or 0, **conditional on no ongoing hosting fee**. Requests WASM and
  source. [Outreach log](shared-cache-outreach-log.md) records exact reply.
  Status: conditional chat agreement only; no hosting-fee acceptance,
  closing-window availability, consent to both bids, or signature evidenced.
  Revisit: decide no-fee condition, select placement, reconcile draft amount.
- [user screenshot, 2026-11-18; Auction 2 / Round 4 preparation] DM sidebar
  shows all 15 main outreach teams, including jknetwork, at 16:09–16:18 CT.
  No team from the main list is missing. Recorded latest thread timestamps
  separately from replies and signatures in [outreach log](shared-cache-outreach-log.md).
  Actual replies remain evidenced only for 123455 and jknetwork. Revisit
  other teams' responses as supplied; do not infer agreement from sidebar times.
- [user screenshot, 2026-11-18 16:18 CT; Auction 2 / Round 4 preparation]
  jknetwork proposes a new agreement with "the three of us" after the user
  says Lucky Comets is unresponsive. User offers 25 credits each initially,
  up to 50 near closing; jknetwork replies "yea sure that works with me".
  Record chat acceptance of those amounts. Likely W3 IXP 4 / JalebiStreet +
  jknetwork + Stray Otters, inferred from #850, not expressly named here.
  Conditional totals 75 / 150. Ownership, fee, exact lineup and signatures
  remain unresolved. [Transcript](shared-cache-outreach-log.md); alternative
  recorded in W3 east draft, existing proposed groups retained.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Prioritize 123455 for
  W1 west and W4 east: user wants to include the leading team, which also
  replied positively about W1/W4 and availability. Saved post-R3 standings
  show season rank 1. Recorded priority in the strategy and both bid drafts;
  actual financial terms and agreement-file signatures remain to be confirmed.
- [user screenshot, 2026-11-18; Auction 2 / Round 4 preparation] Outreach to
  123455 sent at 16:08 CT: 25 credits each initially, ceiling 50 each, asked
  about 19:30–20:20 availability; no hosting fee mentioned. Replies shown
  at 16:15: "W1, W4 would be perfect!" and "I'll be online nw!". Recorded
  interest in W1/W4 and positive availability reply; no signed bid or explicit
  fee acceptance established. [Full outreach record](shared-cache-outreach-log.md).
  Revisit: reconcile W1 draft's older 20-each amount with the sent 25-each offer,
  agree financial terms and obtain agreement-file signatures manually.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Select W4 east / IXP 4
  outreach group: JalebiStreet owns, with Rapid Otters, 123455 and boneless.
  Include Rapid Otters and 123455 despite their existing cache bid. Equal
  Initial shares revised by the user from 20 to 25 credits each (100 total),
  retaining the ceiling of 50 each (200 total).
  Updated `shared-cache-bid-drafts/w4-east-ixp4.json` and strategy note.
  Status: group selected by user; counterparty agreement, fee rule and upload
  remain pending. No bid placed.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Rapid Otters is online
  (user report, exact observation time unspecified). User expressed concern
  about working with Anycast Owls and reiterated that dinnyrob19's last-minute
  readiness is not ideal. Lower Anycast Owls' priority without excluding them;
  retain dinnyrob19 as fallback. Assistant's updated outreach proposals:
  W4 west Bmobile + Stray Otters + Network Champions; W4 east Rapid Otters +
  boneless. These replace the earlier Anycast Owls proposals below, but no
  final parties are confirmed. Revisit Rapid Otters' existing cache commitment
  and everyone's willingness; see [strategy](shared-cache-owner-strategy.md).
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Exclude Lucky Comets
  from shared-cache outreach: they have not replied to the user's message.
  Deprioritize dinnyrob19, keeping them as a fallback, because they were not
  ready until the very last minute last time. The user allows a partner in
  two bids at different IXPs. Updated [strategy](shared-cache-owner-strategy.md)
  and placement drafts: W4 east now proposes Anycast Owls + boneless, with
  Anycast Owls also proposed in W4 west. Status: local planning only.
  Revisit: confirm willingness and combined credit exposure with overlapping
  partners; change the Lucky Comets exclusion only if the user revises it.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Propose initial
  shared-cache bids at 20 credits per party, split equally including us,
  with a ceiling of 50 per party. Willing to compete in W3 and W4 despite
  existing proposals; rationale is recurring external Tier-1 savings.
  [Outreach](shared-cache-outreach-message.md) labels those savings as estimates
  before hosting fees. Four-party totals: 80 initial / 200 ceiling; three-party:
  60 / 150. Status: updated local message and draft specifications only.
  Revisit: partner acceptance, current minimum, fee rule and concurrent bids.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Split upfront credits
  equally among all parties in our owner-hosted shared-cache proposals.
  Recurring fees remain separate: user requested 80% of secondary-cache
  savings; scope across first-cache and second-cache partners is awaiting
  clarification. [Strategy note](shared-cache-owner-strategy.md) records the
  proposed outreach groups for both IXPs. Groups are unconfirmed; the later
  20-each / 50-each decision above sets proposed amounts, while partner
  acceptance and concurrent-bid exposure remain open. No bids placed.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] Prepare owner-hosted
  shared-cache proposals at both IXPs wherever possible, to broaden the
  available partner groups, and prepare outreach explaining Tier-1 savings.
  Plan and unresolved terms: [shared-cache-owner-strategy.md](shared-cache-owner-strategy.md).
  Status: local strategy, message and eight placement drafts prepared; no
  upload or bid. Revisit: choose partners, shares, fees, bid ceilings and
  whether both bids in a world may win; extra proposals are not a measured
  increase in winning probability.
- [user, 2026-11-18; Auction 2 / Round 4 preparation] JalebiStreet must
  own and host any shared cache we propose. Prepare competing owner-led
  proposals rather than join the existing offers as a non-owner: the user
  explicitly wants ownership. Partner groups, installation IXPs, bid totals,
  credit shares and recurring dollar charges remain undecided. No new file
  built or uploaded and no bid placed. Revisit: agree and disclose the full
  credit split and service-payment rule before building uploadable files;
  check the current auction minimum before a person submits/signs.
- [user, 2026-11-18] When evaluating a cheaper W2 offer from 123455, exclude
  destinations with on-time Trading through RedBull. R3 evidence excludes
  **AS9, 12, 13, 14, 15, 16, 17 and 18**, all eight recorded RedBull selections.
  In `runs/replay-w2-r3.simlog`, our AS29 sent 0.48 real Mb of Trading toward
  each through AS14 (six distinct 1000-byte packets at replay scale
  0.1). The matching `runs/readings-w2-r3.csv` totals are 3.84 Mb sent,
  3.52 Mb on time and 0.32 Mb lost, with none late. Even assigning all losses
  to one destination leaves at least 0.16 Mb on time for each. This is a
  per-destination lower bound, not exact delivery totals. No routing change
  made. Revisit with later-round evidence; the saved switch log contains
  selected routes, not 123455's complete unselected offers.
- Don't add a peering file on top of transit with the same team: one label
  routes the traffic and every file bills the same bytes. Put any discount
  for local traffic inside the transit file (free allowance, paid-peering
  shape, or a lower price).
- Sell transit only to neighbouring sectors, never to sector-mates; a
  cross-ring link is the real transit-hub play (Auction 2).
