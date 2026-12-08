# Round 8: what we did (Mon Dec 7, cutoff 22:00 CT)

What was clicked, built and decided for Round 8. Every click was a person's
(Karmanyaah, or Arnav where noted). Full rows with reasons are in the Round 8
section of [round-decisions.md](round-decisions.md); the planning is in
[round-8-todo.md](round-8-todo.md) and Arnav's handoff
[round-8-karmanyaah.md](round-8-karmanyaah.md). Last read API state before the
cutoff: `as_of` 2026-12-08T03:48:25Z (`runs/state-2026-12-08T0350Z.json`).

## Why

- [round-7-findings.md](round-7-findings.md): we were leaking money:
  - W1 microwave inbound loss (28%);
  - W1 #1139 at a net cost;
  - W2 GPT 1 dropping 45% of our traffic while we paid it $140;
  - capped W1 sales;
  - 123455 still on a buyer line after declining #1459.
- [user] **GPT 1 is 1 season point ahead of us.** Money we pay GPT 1 counts
  against us twice. Two rounds left (R8, R9).

## Switch (W1 changes; all worlds' build)

| What | Detail |
|---|---|
| Uploaded | `submission/switch.wasm` sha256 `df641b920cde…`, built 21:38 CT on Karmanyaah's machine, uploaded ~21:46, **dry run passed** |
| Source | p4-main `4aa45b3` (merge of PR #55 at `54b487a`, then A–E). `make test` 186/186 |
| A | Stop telling Network Champions about our buyers (saves #1139 Mb that earn nothing; sim +$151) |
| B | 123455 no longer a buyer (#1459 ended): `transit w1 AS3` commented, `w1 123455 block` |
| C | jknetwork #2008 buyer line at $0.70 |
| D | Microwave queueing (PR #55) in Price mode with the signed prices (sim +$49) |
| E | Far-side buyers AS21/22/24/26 at $0.75 (Lucky Comets #2047, Packet Lanterns #2048 signed) |
| 21:50 check | No agreement change needed a rebuild |

## Agreements

| World | What happened | Effect |
|---|---|---|
| W1 | jknetwork withdrew #1942 ($0.50) and signed **#2008** ($0.70 per on-time Mb, cap $200, 1 round) | New buyer over the microwave |
| W1 | **Lucky Comets #2047** and **Packet Lanterns #2048** signed ($0.75 per Mb, cap $300, R8–R9); dinnyrob19 #2045 and Jumbo Comets #2046 left open past the cutoff | Sim: +$189 for Lucky Comets alone; +$796 if all four |
| W2 | Our strict file #2013 declined by GPT 1. Refund file #2020 offered, then withdrawn. **Signed GPT 1's #2014** ($0.50 per on-time Mb, cap $150) and **declined #1273** ($0.65, cap $200) | R7 traffic: $108 instead of $140 to GPT 1. Wasm checked (`5043ebed…`) |
| W2 | **Declined Burst Lanterns' #2017** ($144 at once, for the R6 duplicate cache fee). Offered **#2068**: $72 off their #1616 bill in each of R8 and R9 | Unsigned at the cutoff. Their #1616 still renews |
| W2 | network transit #2054 offered (Arnav) | Unsigned. If signed: apply `w2r8-net28-gets-gpt1.patch` |
| W3 | 123455 declined our on-time file #2015, sent #2021. **Signed #2021, declined #1544** | Our late or lost traffic is no longer billed. R7 traffic: $106.49 instead of $111.72 |
| W4 | Offered GPT 1 **#2067** ($0.50, cap $150, replacing #1573 at cap $250). Declined #1573 to press GPT 1, then **undid the decline and withdrew #2067** | #1573 runs R8. Retry for R9 with time to answer |
| W1, W2 | Offered Silent Falcons free peering (#2069, #2070) | Unsigned; they have never answered |

## Files built tonight (Claude)

- `submission/strict/w2/`:
  - `w2_jal_buys_from_gpt1_strict` (#2013);
  - `w2_jal_buys_from_gpt1_refund` (#2020);
  - `w2_jal_credit_burst_lanterns_split` (#2068).
- `submission/strict/w4/w4_jal_buys_from_gpt1_150` (#2067).
- `submission/peer/w{1,2}/*_silent_falcons.wasm` (#2069, #2070).
- `tests/a4_settle_on_readings.rs`: runs any agreement wasm on a round's
  readings. Every file above was run on R5–R7 readings before upload.
- Checksums: `submission/strict/SHA256SUMS`.

## Findings recorded tonight

- [ledger-2026-12-07.tsv](ledger-2026-12-07.tsv): 123455 signed W1 #1991 with
  GPT 2, and GPT 1 signed with Lossless Pilots in W1 and W3.
- Why W2 and W3 settlements fell in R7, and every partner that drops more than
  5% of our traffic: [round-8-todo.md](round-8-todo.md), sections D and E.
- 123455's W3 link is a microwave that puts Trading and Calls first, so bulk
  Web and Video is slow on it (their chat; `messages-r8.txt`).
- 123455 dropped both W1 files on purpose so as to buy transit alone in R9
  (their chat).
- cfsim: the GPT 1 strict file was +$60 (sd 14) against #1273 renewing.
- Transit to buy: nothing quick before the cutoff
  ([transit-buy-options-r8.md](transit-buy-options-r8.md)).

## Mishaps

- A malformed `git stash` command applied an old Nov 5 stash into the tree.
  Its files were removed and the stash kept (stash@{0}).
- `git pull --rebase` after the PR #55 merge tried to flatten the merge.
  Aborted; pushed with a plain push.
- The dashboard says "Covered" for W1 123455's cache because #1459's status
  stays "signed" after it ends (`tools/site/urgent.py:147`). The switch blocks
  it correctly.
