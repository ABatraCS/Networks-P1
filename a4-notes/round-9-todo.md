# Round 9 todo (last round; cutoff Wed Dec 9, 22:00 CT)

Built from [round-8-log.md](round-8-log.md) and
[round-8-todo.md](round-8-todo.md). [user] decides every row. A person makes
every click and checks every number on the website first. R9 is the last
round: nothing after it counts, so anything that only pays later is worth $0.

**Standing goal:** finish ahead of GPT 1 (1 point ahead before R8). Score each
choice as our gain minus GPT 1's gain.

## 1. As soon as the R8 results are out

| # | Check | Where |
|---|---|---|
| 1.1 | Pull the R8 statements, readings, border reports, logs and replays (`make site` fetches the read-API ones; a person downloads logs and replays) | `runs/` |
| 1.2 | W1: #1614 still pays $400; the #1139 bill is below R7's $430 (change A); #2047 and #2048 bill $0.75 per Mb | statement W1 R8 |
| 1.3 | W1 border: is inbound loss over the microwave below R7's 28%? (changes A and D) What do Lucky Comets, Packet Lanterns, jknetwork, GPT 1 and bevo_baddies lose inside us? | border W1 R8 |
| 1.4 | W2: #2014 is the only GPT 1 bill; how much of ours did GPT 1 lose this time? | statement and border W2 R8 |
| 1.5 | W3: #2021 is the only 123455 bill | statement W3 R8 |
| 1.6 | Leaderboard: the gap to GPT 1, per world | website (person) |
| 1.7 | New declines on files that would renew into R9 (many 3-round peers end after R8 and renew unless declined) | read API |
| 1.8 | Did Burst Lanterns (#2068), Silent Falcons (#2069, #2070), dinnyrob19 (#2045), Jumbo Comets (#2046) or network (#2054) sign after the cutoff? Each one signed starts in R9 and may need a switch change (section 3) | read API |

## 2. Agreements

| # | World | What | Notes |
|---|---|---|---|
| 2.1 | W4 | **GPT 1: re-offer $0.50 per on-time Mb, cap $150** (`submission/strict/w4/w4_jal_buys_from_gpt1_150.wasm`) **early, then decline #1573** ($0.50, cap $250) | R7 traffic: $150 instead of $191.52 to GPT 1. Without any W4 GPT 1 file: us −$368, GPT 1 −$192 (sim). Undo the decline before the cutoff if nothing is signed |
| 2.2 | W1 | **123455: offer transit.** They dropped #420 and #1459 on purpose to buy transit alone in R9 (chat) | #1459 paid its $100 cap on $313 uncapped: raise the cap. They also signed #1991 with GPT 2 |
| 2.3 | All | **Delivery-penalty ladder** for partners losing >10% of our traffic: A, they pay $1/Mb of ours late or lost; B, $0.50/Mb; C, two-way, netted | Partners and numbers: [round-8-todo.md](round-8-todo.md) step 3b. Build and run each on readings before upload. Peer files ending after R8 can also be declined (decide each with a sim) |
| 2.4 | W1 | #1139 (Network Champions, locked through R9) | Ask for a cancellation plus a cheaper file, or rank them last (C6). Last round, so their renewal doesn't matter |
| 2.5 | W2 | bevo_baddies cache access (`submission/sell/w2/w2_bevo_baddies_cache_access.wasm`, sim +$136) | Blocked until signed |
| 2.6 | W3 | jknetwork cache access (`submission/sell/w3/w3_jknetwork_cache_access.wasm`) | Blocked since they declined #1522 |
| 2.7 | W1 | Capped sales: network #1614 ($400 of $603), GPT 1 #1848 ($100 of $113), bevo_baddies #1815 ($0.20) | Re-offer higher caps or prices. Every dollar more from GPT 1 moves the gap twice |
| 2.8 | All | Last-round routing for customers whose files have no on-time clause | [tips.md](tips.md) |

## 3. Switch (one build, uploaded with a passing dry run before 22:00)

| # | What | Notes |
|---|---|---|
| 3.1 | Buyer lines and cache gate for whatever signed after the R8 cutoff (1.8, 2.x) | network #2054 → `w2r8-net28-gets-gpt1.patch` (needs #2014 in force); 123455 transit → restore `transit w1 AS3 $<price>/Mb` and `w1 123455 allow`; cache files → `allow` |
| 3.2 | W3 123455: send only Trading and Calls over their microwave (C5′) | Their chat says it's built for those classes. Outbound exit is per packet, so it can split by class; inbound is per destination. Sim first |
| 3.3 | W3: route Video around Network Champions (C4) | 35% of ours lost inside them, two rounds running |
| 3.4 | W2: rank GPT 1 lower (C3) | No gain in the sim with #2014; recheck with R8's border report |
| 3.5 | "Own traffic first" on the busiest non-microwave ports | Today only the microwave does this. Bound every wait (A3's rate-match trap) |
| 3.6 | W1 LAN Lords route swap (`PEER_SWAP_EXPORTS`): delete or keep | Two tests fail because of it |

## 4. Analysis to run

- Full transit-buy analysis per world, with cfsim
  ([transit-buy-options-r8.md](transit-buy-options-r8.md) has only the quick pass).
- Re-infer `tools/cfsim/assumptions/w*-r9.json` from the R8 state, and validate
  them against R8.
- Fix `tools/site/urgent.py:147`: it counts an ended file as "Covered".

## 5. Housekeeping

- Add a Round 9 section to [round-decisions.md](round-decisions.md) and carry forward every open Revisit item.
- After the last results: notes for the final report (25% of the grade).
