# Truth run 3: egg candidates

Read from [`team.log`](team.log) (47,295 B, decoded in full) and
[`customers.txt`](customers.txt) here. Load is 1.5×; build e648c775
without routes ([BUILD.md](BUILD.md)). The printer output is
[`print.txt`](print.txt); the scripts are in [`analysis/`](analysis/).
See [Reproduce](#reproduce).

Earlier notes:
- Run 2: [run2/FINDINGS.md](../run2/FINDINGS.md).
- Leads going into this run:
  [CANDIDATES.md](../../../submissions/egg-hunt-nov6/CANDIDATES.md).

**Where we stand:**
- **Won:** 14 of 20 eggs, 140 of 200 points.
- **Claims used:** 22 of 30.
- **Left:** 1 easy, 3 medium and 2 hard
  ([EGGS_LEFT.md](../../../submissions/EGGS_LEFT.md)).
- **By category:** Customer has 4–5 left and Failure is complete.

**Confidence:**
- **High:** seen directly, in records that agree.
- **Medium:** seen directly, but the cause is inferred.
- **Low:** a pattern that could be an artifact or normal behaviour.

**Timing:** the basic counters end at 36 s and the repeat counters at
39 s. Ratios below use 36 s for both.

## Candidates, best first

| # | Candidate | Run 3 in one line | Confidence | Category | Next step |
|---|---|---|---|---|---|
| 1 | **Vault sends every data packet twice** (lead #2). **Won: egg 8, The echo** (claim 18) | 2,835 of 2,836 data packets repeat the highest seq | High | Traffic (`echo`); first guessed Customer | **Egg 8 · Traffic · The echo** (claim 18, #33) |
| 2 | **Fortnite player holds its packets, then releases them** (lead #3). **Won: egg 13, Fortnite cheater** (claim 22) | Silent for 1.1 s every 5 s, then the held ~66 packets arrive within 100 ms | High | Traffic; first guessed Customer | **Egg 13 · Traffic · Fortnite cheater** (claim 22, #37) |
| 3 | **Shallow queue on S6→S7** (lead #4) | 15.05 ms worst delay again, 5,150 drops; this time both cameras lose equally | High that it happens; Medium on the cause | Link (`[[harness.queue]]`) | Drop the "one camera starved" reading. C11's rule needs rework |
| 4 | Sync, Steam, Netflix live, Jane Street | Same as run 2, or not visible | Low | — | None |

## 1. Vault sends every data packet twice

**Evidence (High):**
- **Every packet repeats.** By 36 s, Vault (S3 p102) has sent:
  - 1 announce plus 5,672 data packets of 500 B, i.e. 2,836 × 2;
  - 2,835 packets equal to the highest seq so far, and none below it
    ([print.txt:3244](print.txt#L3244)).
  - Seq 0 is not counted, so 2,835 is every data packet except the
    first.
- **Steady all run:** 78–79 equal-seq packets per second from 1 s to
  39 s, 3,071 in all ([print.txt:4092](print.txt#L4092)).
- **No other port is close.** Share of data packets equal to the highest
  seq:

  | Port | Share |
  |---|---|
  | Vault | **0.50** |
  | Dropbox-2 | 0.08 |
  | Ledger | 0.05 |
  | Every other port | 0.00 |

  ([print.txt:4088](print.txt#L4088),
  [print.txt:4098](print.txt#L4098))
- **Nothing is lost.**
  - The 100 ms histories match at both ends: 16–17 packets every
    100 ms leave S3 and arrive at S7
    ([print.txt:1004](print.txt#L1004),
    [print.txt:641](print.txt#L641)).
  - S7 offers Vault's peer 5,671 packets, and the peer acks every copy
    ([print.txt:3224](print.txt#L3224)).

**Mechanism:** the kit's `echo`, the one mechanism with no won egg
([CANDIDATES.md](../../../submissions/egg-hunt-nov6/CANDIDATES.md#every-mechanism-the-kit-models-has-a-won-egg-except-four)).

**Detector:**
- Flag a single-sender host port whose share of data packets equal to
  the highest seq is at least 0.25 for at least 10 s.
- Vault is at 0.50; the next highest is 0.08.

## 2. Fortnite player holds its packets, then releases them

The player is 10.42.152.200/32 at S2 p103; the history covers 0–20 s
([print.txt:82-532](print.txt#L82-L532)).

**Evidence (High that it happens):**
- **Every 5 s it goes silent for 1.1 s.** The silences start at 0.0,
  5.0, 10.0 and 15.0 s ([print.txt:82](print.txt#L82),
  [print.txt:88](print.txt#L88), [print.txt:187](print.txt#L187),
  [print.txt:337](print.txt#L337)).
- **Then the backlog arrives at once:**
  - 9 packets in the next 100 ms;
  - 64–69 packets in the 100 ms after that: the held backlog;
  - then 5–6 packets per 100 ms (~56/s) until the next silence.
  - Run 2's 1 s bins (0, 94, 47, 47, 47) are this burst averaged over
    a second.
- **Nothing is lost.**
  - The player sends 1,969 data packets of 200 B, and the rest of
    Fortnite sends 11,813.
  - The Fortnite server at S4 receives 13,782 data packets
    (2,756,400 B), i.e. both together exactly
    ([print.txt:3235-3248](print.txt#L3235-L3248)).
- **Nobody answers the player:** 1 packet is offered back to it, against
  12,489 to the rest of Fortnite.
- **Timing:** the normal rate is 1.2× run 2's 47/s, so it scales with
  load. The silences start on whole seconds in this run.

**Why it is likely an egg:**
- The kit cannot hold packets and release them later
  ([CANDIDATES.md §3](../../../submissions/egg-hunt-nov6/CANDIDATES.md#3-fortnite-player-lag-switch-70)).
- The player is a /32 carved out of Fortnite's /24, the way the Amazon
  bot (egg 12) was hidden.

**Detector:** don't rely on 1 s bins lining up with the silences. Look
for all of these:
- silence for at least 0.8 s from a UDP source that sends at least
  20/s;
- then, within 300 ms, a burst in at most 200 ms of at least
  0.7 × (silence × normal rate);
- repeating every 5 s ± 0.5 s.

## 3. Shallow queue on S6→S7

**Evidence (High that it happens; Medium on the cause):**
- **Drops:**
  - S6 p2→S7 refuses 5,150 customer packets over the run, the most
    (187) at 20 s ([print.txt:6350-6352](print.txt#L6350-L6352)).
  - Capacity is a flat 10 Mbit/s.
- **The queue never builds:**
  - The worst p99 delay from S6 to S7 is 15.05 ms, the same as run 2
    ([print.txt:4559-4575](print.txt#L4559-L4575)).
  - At 10 Mbit/s that is about 18 packets of 1000 B queued.
- **Both cameras send the same bursts:**
  - Cam-A and Cam-B burst in the same 100 ms bins, about 160 packets
    in 200–300 ms, once a second
    ([print.txt:1104](print.txt#L1104),
    [print.txt:1129](print.txt#L1129)).
  - S7's delivery peaks at line rate (about 125 per 100 ms) and ends
    within one 100 ms bin of each burst's end
    ([print.txt:636](print.txt#L636), [print.txt:696](print.txt#L696)).
- **Both cameras lose equally:** each sends 6,232 data packets and gets
  3,876 through, 62% ([print.txt:3253-3255](print.txt#L3253-L3255)).

**What changes:**
- The camera that loses most is different in each run:

  | Run | Starved camera |
  |---|---|
  | 1 | Cam-B |
  | 2 | Cam-A, about 1/3 through ([run2/FINDINGS.md](../run2/FINDINGS.md)) |
  | 3 | Neither |

  So "one camera starved" (local egg 33) depends on how the bursts
  happen to line up. It is not the egg.
- What repeats in every run:
  - drops on a link whose queue tops out near 15 ms;
  - in-phase camera bursts.

  That points to `[[harness.queue]]` on S6→S7.
- **Earlier claims:** C11 claimed a shallow queue, C12 claimed unfair
  delivery and C21 claimed the cameras' in-step bursts. All three lost
  ([SUBMITTED.md](../../../submissions/SUBMITTED.md)).
- **Reading:** the thing to fix is the rule, not the evidence.

## 4. Weak leads (Low)

- **Sync:** both Sync customers (S1 p101 and p102) move in lockstep.
  - Each sends 1 packet at 19.9 s, then 63–69 packets in [20.0, 21.0) s.
  - That repeats every 4 s, and the ACKs come straight back
    ([print.txt:436-610](print.txt#L436-L610),
    [print.txt:914](print.txt#L914),
    [print.txt:1207](print.txt#L1207)).
  - It starts 0.3 s after the last 1–6 flap ends (19.6 s) and keeps
    the flaps' 4 s spacing. Most likely support traffic for egg 18.
- **Steam:**
  - About 1,250 pkt/s (line rate) in the 12–16 s and 28–32 s windows,
    the same windows as runs 1–2.
  - The rest of the time it sends 94/s, 1.2× run 2's 78/s; the bursts
    do not scale with load.
- **Netflix live:** the 4 s counters cannot show a 2 s on / 2 s off
  pattern, and it had no 100 ms history. Run 3 does not test it. C19
  and C20 claimed its runs 1-2 bursts (2 s, then any 1-4 s); both lost.
- **Jane Street:**
  - One-way UDP: 3,713 data packets of 200 B to S4 p102
    ([print.txt:3232](print.txt#L3232)).
  - Three of its addresses receive nothing
    ([print.txt:3329-3331](print.txt#L3329-L3331)).
  - Unexplained, but nothing else is odd about it.

## Ruled out or explained in run 3

| Lead | Result |
|---|---|
| `ttl_start` above 64 (lead #7) | **Ruled out.** All 97 TTL rows show 0 arrivals with TTL above 64 or 66 |
| `[[harness.keepalive_gap]]` | **Not seen.** Every silence fits a won Failure egg: 1–6 flaps at 5.9/9.9/13.9/17.9 s (egg 18); 0–1 and 10–11 down 21.9–30.0 s (egg 19); S5 down 30.9–36.0 s (egg 20). No link is silent in one direction only ([print.txt:6427-6460](print.txt#L6427-L6460)) |
| A new slow link | **None.** Same delays as run 2: 1→2 30 ms (egg 14), 13↔14 25 ms (egg 10), 12→13 81 ms (egg 15), 6→7 15 ms (#3) |
| Spoofing or scans | **None.** Every source address and every pair in the inventory belongs to a known customer |
| Home users' 4,021 below-highest seq | **Logging artifact.** The counter is per port, not per source. 4 by 15 s, 1,649 by 16 s when the flood starts, then +103/s to the end ([print.txt:2617](print.txt#L2617), [print.txt:2790](print.txt#L2790), [print.txt:4514](print.txt#L4514)). 103/s is Home users' own TCP rate (3,713 data packets of 200 B). That fits the flood raising the port's highest seq above every later TCP packet. The flood is egg 11, already won |
| Repeats on Netflix and on lossy paths | **Explained.** Netflix's steady 7.5/s below-highest is its side channel on the same port (egg 1). Ledger, Dropbox, Dropbox-2 and Backup retransmit on the shuffled, leaky and breathing links (eggs 10, 16, 15) |

## Caveats

- **The pair inventory is a sample.** It filled at S2, S7 and S12, with
  727, 220 and 11 failed inserts
  ([print.txt:3610](print.txt#L3610),
  [print.txt:4111](print.txt#L4111),
  [print.txt:4437](print.txt#L4437)).
- **Pairs have no volumes.**
- **The 100 ms histories cover only:** Fortnite 0–20 s, Sync 18–28 s
  and the selected sources 15–25 s.
- **Customer is still short.** Vault's echo (egg 8) and the Fortnite
  player (egg 13) both won as Traffic, so 4–5 Customer eggs remain with
  no lead in this log.

## Reproduce

From the repo root:

```sh
examples/our_logger/target/release/print runs/submit/run3/team.log \
  --names runs/submit/run3/customers.txt --detail > runs/submit/run3/print.txt
python3 runs/submit/run3/analysis/run3_load.py rows.jsonl   # decode to rows
python3 runs/submit/run3/analysis/port_table.py rows.jsonl   # final per-port counters
python3 runs/submit/run3/analysis/port_series.py rows.jsonl ingress   # pkt/s per 4 s
python3 runs/submit/run3/analysis/port_series.py rows.jsonl repeats   # seq repeats per second
```

`run3_load.py` decodes with `decode_records` and `normalize_records`
from [scripts/run3-validation.py](../../../scripts/run3-validation.py).


## Claim 18 confirmed: Vault's double send is egg 8 (2026-11-08)

The reply the user pasted on Nov 8 awards **egg 8 · Traffic · The echo**
for the echo claim (`examples/echo`, #33). Total: thirteen eggs,
124/200 points, 18/30 claims used (12 remaining). This resolves
candidate 1. The egg is Traffic, not Customer as first guessed here.

The winning detector counts, per host port, runs of repeated (seq, size)
data packets, split by any ack going back out that port. It asks for one
(switch, port) with at least 40 runs and at most a fifth odd, in 3 of
its 4 s intervals. It does not use the highest-seq share proposed in
section 1. The win doesn't show whether the hidden runs put echo on
anyone but Vault, or whether the ack split was needed.

Exact submitted pair and reply: `runs/submit/claim-echo/`.

## Claim 22 confirmed: the Fortnite player's held packets are egg 13 (2026-11-08)

The reply the user pasted on Nov 8 awards **egg 13 · Traffic · Fortnite
cheater** for the Fortnite claim (`examples/udp_catchup_100ms`, #37).
Total: fourteen eggs, 140/200 points, 22/30 claims used (8 remaining).
This resolves candidate 2. The egg is Traffic, not Customer as first
guessed here.

The winning detector logs each UDP source at S2 in 100 ms bins. It asks
for four one-second windows at most a fifth of the median second, each
followed by one at least 1.5 times it, all at one 100 ms phase. It does
not use the 5 s period or the burst timing proposed in section 2. The
win doesn't show whether the hidden runs moved the silences off whole
seconds.

Exact submitted pair and reply: `runs/submit/claim-fortnite/`.
