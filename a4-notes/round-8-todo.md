# Round 8 todo (cutoff tonight, Mon Dec 7, 22:00 CT)

Written 2026-12-07 15:30 CT from [round-7-findings.md](round-7-findings.md) (the R7
CFA), the R7 readings and border reports, and one read-API pull `as_of`
**2026-12-07T21:00:17Z** (`runs/state-2026-12-07T2100Z.json`). [user] decides
every row; a person checks each number on the website before clicking.
Target: final switch build by **20:30 CT** to leave room for upload and dry run.

## Tonight's checklist (Karmanyaah, kept by Claude, Mon Dec 7)

- [x] **Uploaded `submission/switch.wasm` `df641b92…` (A–E, built 21:38)** (~21:46 CT; **dry run passed**)
- [x] **21:50 rebuild check (API `as_of` 03:48:25Z): nothing changed, no new upload.** #1616 not declined; #2054, #2067, #2068, #2069, #2070 unsigned; 123455 still declined. Was: rebuild and upload one more switch. Claude reads the API once and applies only what changed:
  - Burst Lanterns declined #1616: remove `w2_burst_lanterns_full_transit`, set `w2 Burst Lanterns block`;
  - network signed W2 #2054: `git apply tools/cfsim/variants/w2r8-net28-gets-gpt1.patch` (#2014 is in force);
  - 123455 undid the #1459 decline: restore `transit w1 AS3 $0.50/Mb` and `w1 123455 allow`.
  - bevo_baddies (W2) or jknetwork (W3) signed a cache-access file before 22:00: set them to `allow` in `cache_access.txt` (signed after 22:00: R9 build);
  - Nothing changed: no new upload needed.
- [x] **#2045 (dinnyrob19) and #2046 (Jumbo Comets) left open** ([user], 21:56): if signed after 22:00 they start R9; switch lines (change E) already cover them
- [x] **~21:52: W4 #1573 decline undone; our #2067 withdrawn** (user). #1573 runs R8 as before. **R9: re-offer the $0.50 / cap $150 file and decline #1573 again, with time for GPT 1 to answer.** Was: 21:55: W4 #1573 (#2067 still unsigned at 21:48; leave it open: if signed after 22:00 it starts R9, then decline #1573 before the R9 cutoff). If GPT 1 hasn't signed our $0.50 / cap $150 file (or sent a counter we sign), **undo the #1573 decline.** #1573 then runs R8 as before; try again for R9
- [ ] **R9 (before Wed Dec 9, 22:00): offer W1 123455 transit.** They dropped #420 and #1459 on purpose so as to buy transit alone in R9 (their chat, 15:06–15:12; messages-r8.txt). #1459 paid its $100 cap on $313 uncapped: raise the cap. When signed: restore `transit w1 AS3 $<price>/Mb` and `w1 123455 allow`. Note they also signed W1 #1991 with GPT 2 (R8–10)
- [ ] 22:00: cutoff
- [x] W2: #2014 signed, #1273 declined, #2020 withdrawn
- [x] W3: #2021 signed, #1544 declined
- [x] W2: #2017 declined; split discount offered to Burst Lanterns
- [x] W1, W2: Silent Falcons peering offered

## Status and handoff (updated Mon Dec 7, 15:20 CT)

Read this section first. Nothing below was clicked by an agent.

### Done
- **cfsim, GPT 1 strict file (W2 R8, 6 seeds, paired against #1273 renewing):** +$60 (sd 14), all seeds +$50 to +$85; GPT 1 receives $140 instead of $199. Dropping #1273 with no replacement: −$267 (68), a ceiling because the sim's GPT 1 loses only ~13% (real: 52%). Details in counterfactual-sim.md.
- **Both GPT 1 files (A strict, B refund) built and checked** on R6/R7 readings; plan in step 1.
- Ledger saved: [ledger-2026-12-07.tsv](ledger-2026-12-07.tsv) (page as of 15:10 CT).
  - Explains A2: **123455 signed W1 #1991 with GPT 2** (R8–10) at 12:01 today.
  - GPT 1 also signed with Lossless Pilots in W1 (#1922) and W3 (#1923).
- **Switch baseline (C0):** HEAD has the same switch inputs as the submitted R7
  build (7240e92).
  - The hash differs from `ca6342b0` only because the wasm embeds the build
    machine's paths.
  - `make test`: 172/172.
  - `make test-site`: 3 failures in tools/traffic. One is the known W1 LAN
    Lords `PEER_SWAP_EXPORTS` test; two are new, `test_diary_scale_*` W3 R4
    Web, which check saved data files, not the switch.
- **GPT 1 harsher file built** ([user] decision: offer harsher terms; if GPT 1
  won't sign, decline #1273's renewal).
  - Source: `submission/strict/w2/w2_jal_buys_from_gpt1_strict.rs`.
  - Wasm on Karmanyaah's machine: `submission/strict/w2/w2_jal_buys_from_gpt1_strict.wasm`,
    sha256 `43fba0b0…` (`submission/strict/SHA256SUMS`).
  - Terms: we pay $0.50 per on-time Mb, either way; GPT 1 pays $1.00 per Mb of
    ours it delivers late or loses. Netted, cap $150, 1 round.
  - Checked on the real readings (`tests/a4_settle_on_readings.rs`):
    - R6: we would have paid $25.24 (we paid $163 under #1273);
    - R7: **GPT 1 would have paid us $19.12** (we paid $140).
  - The penalty can exceed the bill. Refunds are allowed (R17); the penalty is
    tied to our $1/Mb home price, but R33 reviews payments far from traffic
    value.

### To do now, in order
1. **[person] GPT 1 W2 game plan: two files, one open at a time** ([user], 15:35 CT).
   Never leave both open, or GPT 1 could sign both and both would bill.

   | When (CT) | Step |
   |---|---|
   | Now | **Offer file A (strict).** Upload `submission/strict/w2/w2_jal_buys_from_gpt1_strict.wasm` (sha256 `43fba0b0…`) and attach its `.rs` |
   | ~18:30, or as soon as GPT 1 declines A | **A not signed: withdraw A, then offer file B (refund).** Upload `submission/strict/w2/w2_jal_buys_from_gpt1_refund.wasm` (sha256 `3bbaa4ac…`) and attach its `.rs` |
   | ~21:15 | **A or B signed: decline #1273's renewal**, so the old file doesn't also bill. **Neither signed: decline #1273's renewal anyway** ([user] decision) |
   | 22:00 | Cutoff |

   | File | Terms | Paid on R6 readings | Paid on R7 readings |
   |---|---|---|---|
   | #1273 today | we pay $0.65 per on-time Mb, cap $200 | we paid $163 | we paid $140 |
   | A strict | we pay $0.50 per on-time Mb; GPT 1 pays $1.00 per Mb of ours late or lost; netted, cap $150 | we pay $25 | **GPT 1 pays us $19** |
   | B refund | we pay $0.50 per on-time Mb; $30 off in a round when under 70% of ours arrives on time (never below $0); cap $150 | we pay $95 | we pay $78 |
   | None (decline) | — | $0 | $0 |

   AI seats act on their own schedule, not only after results or 8–9 AM, so
   check the Agreements page at each step. Log every step in round-decisions.
3. **#1942 (jknetwork, W1): checked, ready to sign ([user] decides).**
   - Wasm `submission/incoming/2bb3ceb324c7.wasm`: its sha256 `2bb3ceb3…` matches the website.
   - Its embedded deal matches the pasted source: jknetwork pays us $0.50 per on-time Mb, either way, cap $200, 1 round.
   - We have no traffic with jknetwork yet, so it was run on GPT 1's real W1 R7
     microwave traffic renumbered to AS23: **jknetwork pays $113.16, we pay $0**.
   - If signed:
     - uncomment `transit w1 AS23` in `signed.txt` **at $0.50/Mb** (the line
       says $0.70; at $0.50 it gets no Network Champions routes), then rebuild;
     - expect more load on the already-saturated microwave (C2): NCH, GPT 1
       and bevo_baddies traffic in already loses 28%.
3b. **Partners losing >10% of our traffic: one-way delivery-penalty file** ([user], 15:55 and 16:05 CT).
   Files **not built yet**: whoever picks this up builds them, runs each on the
   R7 readings (`tests/a4_settle_on_readings.rs`), and only then uploads.
   - **Ladder, one file open per partner at a time** ([user], 16:05–16:15 CT).
     Every file has the peering label, no fee, cap $100, 1 round. Move down a
     step only if the partner objects or declines:

     | Plan | Who pays | Rate |
     |---|---|---|
     | **A** (offer now) | partner → us only | $1.00 per Mb of ours handed to it that arrives late or is lost |
     | **B** | partner → us only | $0.50 per Mb of ours late or lost |
     | **C** | both ways, netted | $0.50 per Mb of the other's traffic each delivers late or loses |

   - **Plan C can bill us** wherever we lose their traffic. Run it on the R7
     readings before offering it.
     - W3 Claude 2: we lose 10.7% of theirs, they lose 16% of ours, so about
       even.
     - W1 NCH: our microwave drops 28% of theirs. No plan C for NCH unless C2
       is fixed.
   - **Declining:**
     - The peer files below run through R8 whatever happens (`in_force`
       [3, 8]), so declining their renewal only removes R9.
     - Decide per partner by **R9 cutoff**, with a sim of "no agreement": the
       R8 table in round-7-findings shows dropping a partner can cost $200+
       (W1 Claude 1 −$248).
     - A signed file runs alongside the old peer file. No double bill, since
       peering pays $0.

   | World | Partner (AS) | Files now | Ours lost inside them | Theirs lost inside us |
   |---|---|---|---|---|
   | W3 | Network Champions (11) | peer #629 | 34.7% (56 Mb) | 4.9% |
   | W3 | Claude 2 (9, AI) | peers #166, #625 | 16.0% | **10.7%** |
   | W3 | Anycast Badgers (10) | peer #622 | 15.3% | 5.6% |
   | W1 | Anycast Badgers (2) | peer #804 | 14.0% (26 Mb) | 2.8% |
   | W1 | Claude 1 (1, AI) | peer #99; they buy #1826 ($65 to us) | 13.9% | 2.6% |
   | W4 | dinnyrob19 (20) | peer #812 | 13.8% | 0% |
   | W1 | Network Champions (27) | we buy #1139, locked to R9 | 11.5% (39 Mb) | **28% (our microwave)** |
   | W3 | Claude 1 (17, AI) | peers #127, #624 | 10.4% | 2.3% |

   - **W1 NCH (#1139):** a penalty needs a new file *plus* a cancellation of
     #1139 that both teams sign. NCH has little reason to sign, since #1139 is
     locked.
   - **Shared AS13 seat (W3/W4):** these files are agreements, not switch lines,
     so the seat sharing does not matter here.

4. **C1, switch:** remove `transit w1 AS3 $0.50/Mb` (123455, #1459 ends after R7)
   and set W1 123455 to `block` in `cache_access.txt`; rebuild; `make test`.
5. Sims for C3 (W2 GPT 1 demotion, if #1273 continues) and C5 (W3: stop
   announcing to 123455), then [user] decides.
6. Final build by **20:30 CT**; person uploads `submission/switch.wasm` and checks the dry run.

## The race with GPT 1

[user, 2026-12-07] GPT 1 is 1 season point ahead of us; it must not stay
there. Two rounds are left (R8 tonight, R9 Dec 9; `scoring.rounds_counted` 9).
GPT 1 is never in our sector, so the only levers are our own utility and the
money that moves between us. Our points are $30.0 (W1), $28.3 (W2),
$26.7 (W3), $28.1 (W4) each ((par − floor)/100, R7 statements); GPT 1's are
assumed about the same [inf].

R7 money with GPT 1, per round:

| World | File | Direction | R7 | Their points [inf] | Value to us (sim, R8) |
|---|---|---|---|---|---|
| W1 | #1848 | GPT 1 pays us ($0.50 on-time, cap $100, cap binds) | +$100 to us | −3.5 | $152 |
| W2 | #1273 | we pay GPT 1 ($0.65 on-time, cap $200) | −$140 | +5 | $267, **overstated**: the sim's GPT 1 loses nothing, the real one dropped 110 Mb (45%) of ours at 67 ms vs 37 ms elsewhere (R6: 40%) |
| W4 | #1573 | we pay GPT 1 ($0.50 on-time, cap $250) | −$192 | +7 | $368 (GPT 1 loses 0%, 17 ms vs 8) |

Net, we hand GPT 1 about **$232 a round ≈ 8 of its points** [inf].
The question for each file is (our gain − GPT 1's gain), not our gain alone.

## A. Needs another team's signature: send first

| # | What | Numbers | Status |
|---|---|---|---|
| A1 | **jknetwork #1942** (W1, incoming): it buys from us at $0.50 per on-time Mb, cap $200, 1 round; it rides the microwave | Lapses at the cutoff. Person: download its wasm and source into `submission/incoming/` so the agent can check payments (as for #1848) and sim it | open |
| A2 | **123455 declined W1 #1459** (07:31Z today): no transit from R8 | It paid $100 (cap) on $313 uncapped. Peering #420 still runs R8. Re-offer, or let it go? | decide |
| A3 | Cap/price re-offers: network #1614 ($400 of $603), bevo_baddies #1815 ($0.20 paid $38; $0.70 hits a $120 cap), GPT 1 #1848 ($100 of $113) | Never decline the old file until the new one shows signed by both; then decline the old one's renewal so nobody is billed twice. A dollar more from GPT 1 moves the gap by two | decide |
| A4 | Refund clauses (section D) | Replacement files only; a provider must sign | decide |

## B. Our own clicks before 22:00 (no one else signs)

| # | What | Numbers |
|---|---|---|
| B1 | W2 **decline #1273** (GPT 1) renewal? | GPT 1 −$140 (≈ −5 pts). Us: sim −$267, real cost lower by the value GPT 1 already drops (~110 Mb of Web/Video at $1/Mb, plus company q). Alternative B1′: keep the file, demote GPT 1 in the switch (C3) |
| B2 | W2 decline #434 (123455)? | +$33 (sd 13) in the least accurate world; Burst Lanterns would pay $163 less |

## C. Switch build (agent builds, person uploads)

| # | What | Why |
|---|---|---|
| C0 | Rebuild HEAD and check it matches the R7 build `ca6342b0`; run `make test`, record known failures | baseline |
| C1 | **Remove `transit w1 AS3 $0.50/Mb`; block W1 123455 in `cache_access.txt`** | `signed.txt` rule: remove when the file ends. Without this 123455 gets our routes and cache free over #420 in R8. Re-read the API before the final build in case they undo the decline |
| C2 | W1 microwave inbound loss: find where the 28% drop happens in `replay-w1-r7.simlog` before choosing a fix (PR #55 shares the link between buyers; may not touch inbound) | NCH 373 Mb, GPT 1 122 Mb, bevo 74 Mb in, 28% lost inside us. Fixing it also helps GPT 1's traffic |
| C3 | W2: demote GPT 1 (below 123455 / RedBull) | 45% loss, 67 ms. Sim prices the detour only |
| C4 | W3: route Video around Network Champions peer #629 | 35% of ours lost inside them (R6: 43%) |
| C5 | W3: stop announcing our routes to 123455 (#1544, every Mb at $0.85 both ways) | Inbound via 123455 jumped 31 → 174 Mb, 29% of it late; that is what pushed #1544 over its 100 Mb free and cost $112. Sim first (AS3 is not a W4 neighbour, so safe in both worlds) |
| C5′ (R9) | W3 123455: their link is a microwave "primarily for Jane Street or call packets"; they prioritise Trading and Calls over other traffic (their chat, Dec 7 16:56–17:06 CT) | Explains R7: 29% of the Web/Video they hand us late, 56 ms inside them, yet #2021 still bills that direction per Mb crossed. Likely part of W3 Jane Street q 0.45 → 0.57. For R9: send only Trading/Calls via 123455 (exit is per packet, so outbound can split by class); inbound is per destination, so check what announcing less costs in Trading/Calls before cutting it. Sim first |
| C6 | W1 #1139 (NCH, locked to R9): rank NCH last / announce less | Sim gave −$221, +$114, +$162 on three bases: uncertain sign |

## D. Refund clauses: which files (from the R7 border reports)

Refunds exist only in transit and backup (R17), so only files where **we buy**.
Peers that drop our traffic (W3 NCH 35%, W1 Anycast Badgers / Claude 1 14%,
W3 Claude 2 / Anycast Badgers 15%, W4 dinnyrob19 14%) are fixed by routing,
not refunds.

| File | Provider | R7 delivery of ours (border) | Billing now | Refund? |
|---|---|---|---|---|
| W2 #1273 | GPT 1 | **45% lost inside, 67 ms vs 37** | on-time only | **Yes, first.** On-time billing already skips lost Mb; a refund (e.g. min on-time 85%, refund ≥ the round's bill) also covers our lost value. GPT 1 (AI) may not sign |
| W1 #1139 | Network Champions | 11.5% lost, 29 ms vs 14 | on-time only | **Yes**, but it is locked to R9: needs both to sign a cancellation plus a new file |
| W3 #1544 | 123455 | 0% lost, but 56 ms; 29% of what comes in from them late | **every Mb**, no refund | **Yes: ask for on-time billing**, or a min-on-time refund like W2 #434's |
| W4 #1438 | LAN Lords | 7.9% lost, 26 ms vs 15 | on-time only | Optional, low value |
| W2 #434 | 123455 | 0% lost, 6% late or lost | every Mb, $10 refund below 70% | Already has one ($10 is token) |
| W2 #498 | RedBull | 47 Mb only | every Mb | No (locked through R8, small) |
| W3 #1805 | Rapid Otters | 0% lost, 22 ms (microwave), 97% on time | on-time only | No |
| W4 #1573 | GPT 1 | 0% lost, 17 ms vs 8 | on-time only | No |

### Every partner losing more than 5% of what we hand it (R7 border reports)

| World | Partner | Agreement | Lost inside them | Their ms (others') | ≈ Mb lost |
|---|---|---|---|---|---|
| W2 | GPT 1 | we buy #1273 | 44.9% | 68.6 (37.8) | 110 |
| W3 | Network Champions | peer #629 | 34.7% | 32.2 (26.2) | 56 |
| W1 | Network Champions | we buy #1139 | 11.5% | 29.1 (14.3) | 39 |
| W1 | Anycast Badgers | peer #804 | 14.0% | 10.7 (7.8) | 26 |
| W1 | Claude 1 (AI) | peer #99; buys #1826 | 13.9% | 7.0 (4.0) | 15 |
| W2 | Rapid Otters | buys #1542; peer #618 | 7.2% | 7.3 (5.3) | 11 |
| W4 | LAN Lords | we buy #1438 | 7.9% | 26.4 (14.9) | 11 |
| W3 | Claude 2 (AI) | peers #166, #625 | 16.0% | 10.6 (8.2) | 10 |
| W4 | dinnyrob19 | peer #812 | 13.8% | 6.4 (4.0) | 7 |
| W3 | Anycast Badgers | peer #622 | 15.3% | 6.7 (4.7) | 7 |
| W2 | Anycast Badgers | peer #616 | 6.2% | 6.2 (7.9) | 7 |
| W3 | Lucky Comets | peer #1257 | 8.3% | 17.7 (10.7) | 6 |
| W3 | Claude 1 (AI) | peers #127, #624 | 10.4% | 10.9 (8.7) | 5 |

Only the three "we buy" rows can carry a refund; the rest need routing
changes. Late, not lost: W3 123455 (#1544) holds ours 56 ms and bills every
Mb; W4 GPT 1 holds ours 16.8 ms (7.6 elsewhere), loses none. Our own drop:
the W1 microwave inbound, 28% (C2).

## E. Why W2 and W3 agreement money fell in R7

**W3: net settlements +$234 (R6) → −$96 (R7), −$330.** Utility −$214; score
still rose 104.3 → 117.2 (that round's floor and par fell).

- **Income −$144**: Stray Otters' backup use of us (R6 $94) did not recur
  (failure-driven); jknetwork paid $50 for cache in R6, then declined #1522
  (cache now blocked).
- **Costs +$186**:
  - 123455 #1544 $112 (R6 $0). Inbound from 123455 rose from 31 to 174 Mb,
    while Stray Otters inbound fell from 174 to 76 Mb and NCH from 105 to
    65 Mb: senders now reach us through 123455. 29% of it arrived late. That
    pushed the pair over the 100 free Mb (see C5).
  - jknetwork backup #1272 $46: it carried 76 on-time Mb during a failure.
  - Rapid Otters #1805 $28: new; the sim values it at $212.
- **Offsets**: Tier-1 fee −$64, value +$53 (Jane Street q 0.45 → 0.57).

**W2: net settlements +$226 → +$66, −$160.**

- Burst Lanterns $400 → $237. R6 billed cache-access #1615 as well as
  #1616; they declined #1615 after R6. Their volume barely moved (461 → 439 Mb).
- GPT 2 $144 → $127 (their Mb to us fell from 132 to 94).
- Paid: 123455 $258 → $210, GPT 1 $163 → $140 (GPT 1's on-time share of ours
  fell from 58% to 48%, so it bills less but drops more). New: bevo_baddies
  backup #1270 $45 (used in a failure).
- Value −$87 (Video homes −$67).

## F. Housekeeping

- Person: save the Ledger page into the repo (other teams' deals since R7; the sim can't see them).
- Log each decision in the Round 8 section of `round-decisions.md`; carry the R7 Revisit items forward.
