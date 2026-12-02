# Money audit after Round 5

This note lists the money we still leave on the table, ranked by dollars per
unit of effort, and the quickest way to collect it. It was written 2026-12-01
from the Round 5 results. Every dollar figure is an estimate from one round.
Check the website before clicking; decisions go in
[round-decisions.md](round-decisions.md).

## Sources

- Round 5 data in `runs/`:
  - `statement-wN-r5.json`
  - `readings-wN-r5.csv`
  - `log-wN-r5.log`
  - `replay-wN-r5.simlog`
- Agreements, credits and Auction 3 lots: read API `as_of`
  2026-12-02T01:28:34Z (`runs/state.json`).
- Our AS: W1 5, W2 29, W3 13, W4 13.

## Where we stand

| World | R5 score | Utility | Par | Floor | $ per point |
|---|---|---|---|---|---|
| W1 | 94.4 | 2297 | 2433 | 2 | 24.3 |
| W2 | 107.9 | 2854 | 2642 | −59 | 27.0 |
| W3 | 101.9 | 3158 | 3102 | 172 | 29.3 |
| W4 | 115.7 | 3089 | 2669 | −7 | 26.8 |

- Round 1 was declared practice, so the season counts Rounds 2–9.
- Four rounds are left: Round 6 (cutoff Wed Dec 2, 22:00 CT) through Round 9.
- The score clamp is −100 to 200, so no world is near the cap.
- Idle credits: W1 234, W2 245, W3 262, W4 254. They are worth nothing
  after the season.
- Auction 3 closes Thu Dec 3 at 20:00 CT. Hardware from it counts in
  Rounds 7–9.

### Round 5 by line

| World | Homes | Companies | Paid to us | We paid | Tier-1 fee |
|---|---|---|---|---|---|
| W1 | 2149.9 | 724.8 | 147.9 | 234.0 | 491.8 |
| W2 | 2464.5 | 778.8 | 256.3 | 386.3 | 259.4 |
| W3 | 2435.4 | 867.5 | 231.0 | 0.0 | 376.3 |
| W4 | 2331.7 | 785.8 | 542.7 | 113.7 | 457.3 |

Missed home money: offered Mb minus on-time Mb, times the price.

| World | Web | Video | Calls |
|---|---|---|---|
| W1 | $107.5 | $261.2 | $318.5 |
| W2 | $112.7 | $265.0 | $9.8 |
| W3 | $118.4 | $346.4 | $0 |
| W4 | $147.9 | $352.5 | $59.5 |

Company q (on-time share of each company's traffic through us):

| World | Amazon | Netflix | Zoom | Jane Street |
|---|---|---|---|---|
| W1 | 0.70 | 0.70 | 0.71 | 0.23 |
| W2 | 0.97 | 0.97 | 0.99 | 0.46 |
| W3 | 0.99 | 0.99 | 1.00 | 0.40 |
| W4 | 0.94 | 0.94 | 0.97 | 0.31 |

### Where the Tier-1 fee comes from

Inbound Mb on our Tier-1 links, by source:

| World | External content | Other teams reaching us over the Tier-1 | Outbound |
|---|---|---|---|
| W1 | 179 | network (AS8) 75, Silent Falcons (AS11) 33, AS20 16, rest 14 | 8 (Calls to AS8) |
| W2 | 106 | Silent Falcons (AS27) 33, Net_doesnt_work (AS10) 15, rest 18 | 0 |
| W3 | 179 | far ASes 1, 4, 27 and 28: 59; rest 13 | 0 |
| W4 | 179 | 8 far ASes: 120; rest 3 | 1 |

- External content is about 300 Mb a round.
- One cache cuts it to about 180 Mb; W2's two caches cut it to about 106 Mb.

### Where our traffic is dropped

These destinations are dropped by our switch because the only route to them is
the Tier-1 (Policy drops, outside failure windows):

| World | Dropped traffic |
|---|---|
| W1 | network (AS8): 67 Mb of company Web/Video; Silent Falcons (AS11) 37 Mb; AS19 and AS20 15 Mb each |
| W2 | Silent Falcons (AS27) 37 Mb; Net_doesnt_work (AS10) 16 Mb |
| W3 | 11 far ASes × 15.4 Mb = 168 Mb |
| W4 | 19 far ASes × 15.4 Mb = 293 Mb |

## Money not yet earned

Effort levels:

- **1**: only our click.
- **2**: our click plus one message, or a joint-bid file we build.
- **3**: a partner must sign something new.
- **4**: a partner who has never answered, or a group bid against others.

| # | Item | $ a round | Rounds | Total | Effort | What we've tried before |
|---|---|---|---|---|---|---|
| 1 | **W1: no agreement with sector-mate network (AS8).** Company traffic to their homes is dropped; Calls go over the Tier-1 and are always late | ~$600 | 4 | ~$2,400 | 3 | 5 peering files lapsed unsigned. network signed the #1422 cable bid on 2026-12-01 after our message said we'd sign it; we haven't |
| 2 | **W4: transit from LAN Lords (#1438) gets us only LAN Lords' own routes**, because free peering #1101 beside it labels the pair "peer" | $0–150 | 4 | ≤$600 | **1** | Same trap as Rapid Otters in Round 4. Fix: decline #1101. Decided in Round 5, not done |
| 3 | **W3: same trap with 123455.** Transit #1544 (their microwave to sectors 7, 0 and 1) sits beside peering #1060. We declined #1060, so routes arrive from Round 7 if #1544 keeps renewing | $50–150 | 3 | ≤$450 | **1** | Cost $0 so far (inside the free 100 Mb). Round 6 too only if 123455 co-signs cancelling #1060 (effort 3) |
| 4 | **W4: GPT 1 offers full transit (#1573, $0.50 per on-time Mb, cap $250).** Sign it, then decline peering #82 ourselves | −$53 to +$150 | 4 | ≤$600 | **1** | Same deal as #1363, decided "sign" in Round 5 and left to lapse. Downside: the 106 Mb a round now free under peering would be billed |
| 5 | **W1: sign #1422** (consortium cable, our share 160 of 234 cr). Our own link IXP 2 → IXP 6, so free peering there can replace part of the Network Champions bill ($234 a round, 83–87% on time) | $100–150 | 3 | $300–450 | 2 | Decided in Round 5, not done. Needs LAN Lords' signature too. It is also our lever for item 1 |
| 6 | **A second shared cache for our own homes.** It serves 40% of the external content still on the Tier-1: 0.4 × 179 Mb × $1.50. W3 has 2 units with no bids; W1 and W4 have 1 unit left at the 120 cr reserve | $107 per world (W2 $64) | 3 | ~$320 per world | 2 | All 5 Auction 2 cache bids were signed and won. In W1 the credits clash with #1422 (74 cr left), so a partner would have to cover the rest |
| 7 | W4 consortium cable at IXP 3: reach to sectors 6 and 7, plus 4 Trading destinations at about 29 ms | $250–400 | 3 | ~$1,000 | 4 | Needs 2–3 partners and must beat GPT 1 (minimum bid 336 cr) |
| 8 | W1: the $100 cap on 123455's #1459 binds; uncapped it would bill $223 | $123 | 4 | $492 | 3 | Most of those Mb are our traffic, which 123455 carries and pays us for. Pushing may make them notice; leave it |
| 9 | Silent Falcons, W1 and W2: no agreement, so our traffic is dropped and theirs comes over the Tier-1 | $87 per world | 4 | $696 | 4 | 8 files lapsed; they have never signed anything. Low odds |
| 10 | Switch: stop sending Calls over the Tier-1 in W1 (always late) | $11 | 4 | $44 | 2 | Moot if item 1 lands |

Rough expected total for items 1–7, allowing for partners who refuse: about
$3,000–3,500, or roughly 130 points.

### How the larger items were estimated

**Item 1: network peering in W1.** The total is the sum of three parts.

- Companies, +$210:
  - Amazon, Netflix and Zoom q move from 0.70 to about 0.97.
  - The other three ASes' q² sums are held fixed, except that network's Zoom
    q also rises.
- Home Calls, +$290: about 8.3 Mb a round of our homes' Calls with Zoom's site
  through AS8, at $35/Mb.
- Tier-1 fee saved, $124: 82 Mb at $1.50/Mb.

Round 3, when we peered with network, against Round 5: companies were $220
higher and home Calls $235 higher.

**Items 2 and 4: far reach in W4.** For each far AS we reach, we earn
15.4 Mb out at $1/Mb. Its inbound traffic either stops paying the $1.50 Tier-1
fee or starts earning $1/Mb. Against that, the transit price applies to every
on-time Mb both ways.

**Item 6: the second cache.** Each cache serves 40% of what is left, so the
second unit saves 0.4 × 179 Mb × $1.50/Mb.

## Looked like leaks, but keep them

- **RedBull, W2 (#498, $81 a round).**
  - It carries none of our outbound traffic.
  - Its inbound includes 4.1 Mb of on-time Trading, about 15% of our W2
    Jane Street q, worth about $85 of company share.
- **GPT 1, W2 (#1273).** It loses 41% of what we send. We pay only for on-time
  Mb, so it still earns more per Mb sent than 123455 ($0.21 against $0.09).
- **Network Champions, W3 (peering #629).** It delivers only 46% of 179 Mb.
  The peering is free, so this still beats dropping the traffic.
- **Jane Street in W1.** The #1422 path is about 39 ms, over the 30 ms
  Trading target, so it adds nothing there.

## Risk to protect

In W2, the cache gate drops 248 Mb of cache traffic to Burst Lanterns and
bevo_baddies.

- Both are sector-mates.
- Their peerings (#454, #330) carry about 390 Mb on time and support our W2
  company q of 0.97.
- Our joint-bid text says the cache "serves" them.
- Burst Lanterns joined the bid on a no-fee condition.

If either drops peering, W2 gets W1's network gap, about $300–600 a round.

## Quickest path: what a person clicks

Before the Round 6 cutoff (Wed Dec 2, 22:00 CT):

1. W1: sign #1422.
2. W1: upload `submission/peer/w1/w1_peer_network.wasm` (source in
   `examples/agreements/peer_files/`). Then message network: we've signed
   #1422, please sign the peering.
3. W4: decline the renewal of #1101. Keep #1438.
4. W4: sign #1573, then decline the renewal of #82.
5. W3: leave #1544 renewing. Optionally ask 123455 to co-sign cancelling
   #1060.
6. Send the LAN Lords message in [messages-r6.txt](messages-r6.txt) after
   steps 1 and 3.

Before Auction 3 closes (Thu Dec 3, 20:00 CT):

7. Joint bids for a second shared cache:
   - W3 with jknetwork or spatulameow;
   - W4 with Bmobile;
   - W1 only if a partner covers at least 46 cr.

After the Round 6 results:

8. Check whether steps 3 and 4 brought routes to far sectors in W4. Decline
   #1573 if they didn't.

## Lessons from the levers we've pulled

- **Free peering files.** AI seats and most human teams sign within a round.
  network and Silent Falcons have never signed a file (9 lapsed in W1 and W2).
- **Buying transit next to peering with the same team gets no routes.** This
  happened three times:
  - W4 Rapid Otters, Round 4;
  - W4 LAN Lords, Round 5;
  - W3 123455, Round 5.

  Keep one agreement per pair. A free allowance in the transit file stands in
  for the old peering volume (Round 6 proposal in
  [round-decisions.md](round-decisions.md)).
- **Selling transit at $0.50 with a free allowance works.** Bmobile, 123455,
  Rapid Otters and GPT 2 signed. Round 5 income was $1,178 across the four
  worlds, counting cache access and backup.
- **Joint-bid caches work.** All 5 were signed and won. They cut external
  Tier-1 Mb by 40% per cache.
- **Decided but never clicked in Round 5:** #1422, the GPT 1 transit (#1363,
  now #1573), and declining #1101.

## Reproduce

```sh
cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_traffic --bin a4_diary
tools/a4_replay/target/release/a4_traffic --replay runs/replay-w1-r5.simlog --out /tmp/w1.jsonl
python3 -I tools/replay_analysis/fate.py /tmp/w1.jsonl 5 > /tmp/fate-w1.txt
python3 -I tools/replay_analysis/reach_gaps.py /tmp/fate-w1.txt runs/state.json 1
python3 -I tools/replay_analysis/tier1_sources.py /tmp/w1.jsonl 5
tools/a4_replay/target/release/a4_diary --log runs/log-w1-r5.log --out /tmp/diary-w1   # routes_offered.csv
```

`runs/state.json` is gitignored and overwritten by each `make site` read, so
the 2026-12-02T01:28:34Z copy used here is not kept. A later read gives
current agreements and credits; `reach_gaps.py` uses it only for team names
and the neighbour list.

Statement lines come straight from `runs/statement-wN-r5.json`, and
per-partner flows from `runs/readings-wN-r5.csv`. To convert readings to Mb,
take `bytes` × 8 / 1e6.
