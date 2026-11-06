# Unwon eggs: candidates ranked by confidence (Nov 6, 2026)

After claim 16 we have won 11 eggs (108 points) and used 16 of 30 claims.
Nine eggs are left: 1 easy, 5 medium and 3 hard
([EGGS_LEFT.md](../EGGS_LEFT.md)). This file ranks every lead in truth
runs 1 and 2. Each percentage is our estimate that the lead is a hidden
egg we have not yet won. The estimate is not the chance a claim on it
would win.

Evidence links go to two printouts:

- [evidence/run1.print.txt](evidence/run1.print.txt) decodes
  [`submissions/run1/team.log`](../run1/team.log).
- [evidence/run2.print.txt](evidence/run2.print.txt) decodes
  [`runs/submit/run2/team.log`](../../runs/submit/run2/team.log).

[regen.sh](regen.sh) rebuilds every file in [evidence/](evidence/) and
checks it byte for byte.

## Ranking

| # | Lead | Confidence | Likely egg | Status |
|---|---|---|---|---|
| 1 | [Home users UDP flood, 15–29 s](#1-home-users-udp-flood-1529-s-85) | **85%** | Traffic 8, 9 or 11, medium | Packaged in [`claim-ddos`](../../runs/submit/claim-ddos/README.md), not sent. C7 lost with a broader rule |
| 2 | [Vault sends every data packet twice (echo)](#2-vault-sends-every-data-packet-twice-70) | **70%** | Customer 2–6, medium or hard | **New.** Never claimed, no detector yet |
| 3 | [Fortnite player lag switch](#3-fortnite-player-lag-switch-60) | **60%** | Customer or Traffic, medium or hard | [`claim-udp-catchup`](../../runs/submit/claim-udp-catchup/README.md) lost (probably C15) |
| 4 | [Shallow queue on S6→S7, one camera starved](#4-shallow-queue-on-s6s7-45) | **45%** | Link 13 or Traffic | C11 (link reading) and C12 (fairness reading) lost; C11 probably failed its own drop floor. Local egg 33 (customer reading) not sent |
| 5 | [Netflix live, 2 s on / 2 s off to 12 viewers](#5-netflix-live-2-s-on--2-s-off-15) | 15% | Customer | Never claimed |
| 6 | [Steam at line rate, 12–15 s and 28–31 s](#6-steam-at-line-rate-for-4-s-twice-12) | 12% | Customer or Traffic | Never claimed |
| 7 | [Invisible kit features (`ttl_start` above 64, `proto`)](#7-what-runs-1-and-2-cannot-show-25-in-total) | 25% in total | Customer | Can't be seen in runs 1–2 |
| 8 | [Sync, two customers on a 4 s beat from 19.9 s](#8-weak-leads-5-each) | 5% | — | Never claimed |
| 9 | [Ledger sends seq 0 three times](#8-weak-leads-5-each) | 5% | — | Never claimed |

The top four sum to about 2.6 eggs and everything listed to about 3.2,
so **we expect about 6 of the 9 remaining eggs to leave no visible trace
in runs 1 and 2**. Truth run 3 is our only chance to see them; see
[what run 3 should log](#what-truth-run-3-should-log).

## What is likely left

**The organisers seem to number eggs by category, then by level.** The
won eggs are 1 Customer, 7/10/12 Traffic, 14–16 Link and 17–20 Failure,
and every category's levels rise with the number:
[sorted_by_chance.py](scripts/sorted_by_chance.py) gives about 1 in 216
for that happening by chance
([output](evidence/sorted_by_chance.txt)). Fourteen layouts fit the won
eggs and the 4/9/7 level totals; see
[enumerate_layouts.py](scripts/enumerate_layouts.py) and its
[output](evidence/layouts.txt).

| Egg | Category | Level |
|---|---|---|
| 2 | Customer | medium 71%, easy 29% |
| 3 | Customer | medium 93% |
| 4 | Customer | medium 57%, hard 43% |
| 5 | Customer | hard 86% |
| 6 | Customer 71%, Traffic 29% | hard 71%, easy 29% |
| 8 | Traffic | medium 71%, easy 29% |
| 9 | Traffic | medium |
| 11 | Traffic | medium 50%, hard 50% |
| 13 | Link 57%, Traffic 43% | medium 43%, hard 43%, easy 14% |

- **Customer has 4–5 eggs left and is the largest gap.** Only one
  Customer lead (Vault) has evidence of its own.
- **Traffic has 3–4 left.** The flood is the clear one.
- **Link may have one left (egg 13).** S6→S7 would fit.
- **Failure is complete (17–20).**

### Every mechanism the kit models has a won egg except four

The kit, imported unchanged at 2c82670, models each fault the harness can
plant. The practice eggs use only `fail`, `pause` and `scan`
([worlds/practice](../../worlds/practice/)). Every won egg maps to a kit
mechanism, so the unused ones point at unwon eggs.

| Kit mechanism | Source | Won egg | Unwon lead |
|---|---|---|---|
| `side_flow` | [plant.rs:9-15](../../src/sim/plant.rs#L9-L15) | 1 Netflix side channel | — |
| `link_delay` | [plant.rs:16-18](../../src/sim/plant.rs#L16-L18) | 14 one-way slow link, 10 the shuffle | — |
| `wire_loss` | [plant.rs:19-23](../../src/sim/plant.rs#L19-L23) | 16 leaky link | — |
| `link_capacity` | [plant.rs:24-27](../../src/sim/plant.rs#L24-L27) | 15 breathing link | — |
| `fail` | [plant.rs:28-31](../../src/sim/plant.rs#L28-L31) | 18, 19, 20 | — |
| `pause` | [plant.rs:32-33](../../src/sim/plant.rs#L32-L33) | 17 hung server | (#3 is a pause with catch-up, which the kit can't make) |
| `ttl_ladder` | [world.rs:482-484](../../src/world.rs#L482-L484) | 7 traceroute | — |
| `echo` | [world.rs:471-473](../../src/world.rs#L471-L473) | — | **#2 Vault** |
| `[[harness.queue]]` | [world.rs:134-140](../../src/world.rs#L134-L140), [sim.rs:1431](../../src/sim.rs#L1431) | — | **#4 S6→S7** |
| `ttl_start` | [world.rs:485-487](../../src/world.rs#L485-L487) | — | #7, not visible |
| `[[harness.keepalive_gap]]` | [world.rs:142-148](../../src/world.rs#L142-L148), [harness.rs:13-15](../../src/harness.rs#L13-L15) | — | None seen. Probably a near-miss tool for the failure eggs |

## 1. Home users UDP flood, 15–29 s (85%)

**What happens:** Home users (S2) send 64 B UDP at a flat rate for
exactly 15 s, with no ACKs or replies.

**Evidence**

- Run 2: 2,500 pkt/s from 15 to 29 s. That is 37,504 packets in all,
  4 of them at 14 s:
  - [run2:359](evidence/run2.print.txt#L359)
  - [run2:1384-1402](evidence/run2.print.txt#L1384-L1402)
- They land at S7 on an address the logger didn't keep ("unknown", udp
  out): [run2:415-434](evidence/run2.print.txt#L415-L434).
- Run 1 shows the same window at 2,000 pkt/s
  ([run1 FINDINGS #8](../run1/FINDINGS.md#L38)). 2,500/2,000 = 1.25, the
  load step between the runs, so the flood is scaled by load like a
  plant.
- About 160 sources:
  - All 162 Home users hosts talk to Fastly
    ([matrix_run2.txt](evidence/matrix_run2.txt)).
  - Both apps and plants rotate the source host on each packet
    ([plant.rs:445](../../src/sim/plant.rs#L445),
    [app.rs:476](../../src/app.rs#L476)).
  - Runs 1–2 cannot prove the per-source split.
- **The target is not Fastly's logged server.** c44 = 10.50.151.8 gets
  TCP only ([run2:5220](evidence/run2.print.txt#L5220)). The Traffic
  agent's "into 10.50.151.8" is wrong; the target is some other S7
  address.
- **The hidden harness numbers these packets.** There is one seq-0
  packet at 14 s, not 2,500/s as an unnumbered kit `side_flow` would
  show. Never key a detector on "seq 0 means planted".

**Against:** C7 ("all UDP into S2") lost. Its rule had no source-count,
dominance or reply test, so a single-host flood or a flash crowd near
miss would also say yes. That is a better explanation than "background".

**Risks in the packaged `claim-ddos`**
([REQUIREMENTS](../../runs/submit/claim-ddos/REQUIREMENTS.md)), highest
first:

1. **It needs at least 5 packets/s from each of at least 8 sources.** The
   flood scales with load. At load 1.0 the 2,000/s spread over about 160
   hosts is about 12/s per host. At load 0.5 it would be about 6/s, just
   over the floor, and a /23 or larger would halve that. C11 probably
   lost to a floor like this (see [#4](#4-shallow-queue-on-s6s7-45)).
2. **It has no reply test.** Its README admits a UDP flash crowd also
   triggers it. Adding "nothing flows back to the sources" would reject
   a flash crowd.
3. **It counts UDP only.**
4. **It watches S2 ingress only.** This is probably fine: switch placement
   looks fixed across claim runs. Two claims hardcoded their switches and
   won:
   - egg 15's detector reads S12–S13
     ([lib.rs:47-48](../../examples/our_detectors/egg28_cap_12_13/src/lib.rs#L47-L48));
   - egg 12's logger runs only on S7
     ([switch.rs:4](../../examples/amazon_bot/src/switch.rs#L4)).

## 2. Vault sends every data packet twice (70%)

**What happens:** Vault (S3 → c33 at S7, constant 132 pkt/s of 500 B
TCP) appears to send every data packet twice, with the same `seq` and a
new id. The kit has exactly that switch: `echo`
([world.rs:471-473](../../src/world.rs#L471-L473),
[app.rs:424](../../src/app.rs#L424)). No other customer shows it.

**Evidence** ([seq0_cells.txt](evidence/seq0_cells.txt)): the
"packets with no sequence number" table counts each flow's seq-0
packets. A normal TCP customer shows an announce (0 B) plus one data
packet. Vault shows two data packets in both runs:

| Where | Vault, second 0 | Reading | Control |
|---|---|---|---|
| Run 2 (Vault's switch) | `3 (333)` [run2:248](evidence/run2.print.txt#L248) | 0 + 500 + 500 B | Cam-B, Steam, Netflix live `2 (500)` = 0 + 1000 |
| Run 2, receiver c33 | `3 (26)` [run2:248](evidence/run2.print.txt#L248) | 0 + 40 + 40 B: **both copies acked** | — |
| Run 1 (S7 logs all) | `5 (216)` [run1:106](evidence/run1.print.txt#L106) | 0 + 2×500 + 2×40 B | Cam-B, Netflix live `3 (346)` = 0 + 1000 + 40 |
| Simulation, plain | `2 (250)` | 0 + 500 B | — |
| Simulation, `echo = true` on Vault | `3 (333)` | matches run 2 exactly | — |

The simulation uses the same world (`worlds/login/run02.toml`) at load
1.25, through run 2's `switch.wasm`, with only `echo` toggled. It is
built by [make_vault_worlds.py](scripts/customer/make_vault_worlds.py)
and run by [regen.sh](regen.sh).

**Why a retransmit doesn't explain it:**

- The first RTO is 100 ms ([flow.rs:264](../../src/flow.rs#L264)), but
  S3→S2→S7 is about 1 ms each way
  ([run2:2768-2785](evidence/run2.print.txt#L2768-L2785)).
- Both copies were delivered and acked, so nothing was lost.
- A multi-host app shares one sequence counter, so it can't repeat seq 0
  either, and the matrix shows Vault has one host.

**Why everyone missed it:** rates and ACK ratios look normal (5,128 data
packets vs 5,099 ACKs; 4,096/4,096 in run 1,
[run1:203](evidence/run1.print.txt#L203)). The run-2 FINDINGS listed
`echo` as "not visible".

**Against:** the only direct evidence is the one seq-0 cell per run.
Run 3 should confirm it with a per-flow repeated-seq counter.

**Detector idea:** for one TCP source, the fraction of data packets
whose seq repeats the previous packet's seq.

- Fire when that fraction is at least 0.4, over at least 200 packets,
  in each of at least 3 windows.
- It must not fire on sparse retransmits. Cam-A loses 69% and resends
  out of order; Ledger and Dropbox resend on slow links.
- Key on behaviour, not on Vault's address or switch.

## 3. Fortnite player lag switch (60%)

**What happens:** the Fortnite player (10.42.152.200/32 at S2, carved out
of Fortnite's /24) sends 200 B UDP to the Fortnite server at S4. It
follows a 5 s cycle, every cycle for the whole run:

1. Silent for 1 s.
2. One second at double rate.
3. Three seconds at the normal rate.

It gets nothing back. In run 2 that is 94, 47, 47, 47, then silent
([run2:1292-1324](evidence/run2.print.txt#L1292-L1324)).

**For it being an egg:**

- **No kit traffic pattern can make the catch-up.** The `fortnite`
  preset is constant
  ([world.rs:547-548](../../src/world.rs#L547-L548)), and a `pause`
  sets the rate to 0 with no backlog
  ([flow.rs:482-486](../../src/flow.rs#L482-L486)). The hidden harness
  has code for it.
- **A /32 carved out of a parent /24 is how egg 12 was hidden.** The
  Prime member was the bot.

**Against:**

- `claim-udp-catchup` lost
  ([README](../../runs/submit/claim-udp-catchup/README.md)). It needed
  N ≥ 10, five consecutive ordered cycles and a five-way hash map. Any
  of these would make it fail:
  - claim runs vary the period, the length of the silence, or the size
    of the catch-up;
  - fewer cycles fit in the run;
  - a hash collision.
- We never saw that claim's reply, so it may also have failed for
  another reason.

**Next:**

- Log the player at 100 ms in run 3; it is goal 2 of the
  [run-3 design](https://github.com/ABatraCS/Networks-P1/blob/4008c0c/docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md).
- Then claim on "a silent gap followed by a catch-up of the same size",
  at any period and on any switch.

## 4. Shallow queue on S6→S7 (45%)

**What happens:** Cam-A and Cam-B (S6 → peers at S7) share S6's port 2.
That port drops thousands of packets while the link is never more than
21% busy, and one camera starves:

| | Run 1 | Run 2 |
|---|---|---|
| S6 p2→S7 drops | 3,467, worst 145 at 20 s ([run1:1914](evidence/run1.print.txt#L1914)) | 4,699, worst 176 at 20 s ([run2:4958](evidence/run2.print.txt#L4958)) |
| Peak utilisation | 21% ([run1:1889](evidence/run1.print.txt#L1889)) | 21% ([run2:4933](evidence/run2.print.txt#L4933)) |
| Worst keepalive p99, S6→S7 | 8.65 ms ([run1:797](evidence/run1.print.txt#L797)) | 15.05 ms ([run2:2778](evidence/run2.print.txt#L2778)) |
| Starved camera | Cam-B, 5,105 sent / 1,670 acked ([run1:198](evidence/run1.print.txt#L198)) | Cam-A, 6,786 / 2,120 ([run2:5169-5170](evidence/run2.print.txt#L5169-L5170)) |
| Other camera | — | Cam-B, 6,335 / 6,303 ([run2:5139-5140](evidence/run2.print.txt#L5139-L5140)) |

**For a planted queue** (about 90%; the 45% is for an unwon egg):

- **The rest of the network's queues hold about 40 KB.** S12→S13 tops
  out at 80.57 ms × 4 Mbit/s, about 40,000 B
  ([run2:2784](evidence/run2.print.txt#L2784)).
- **S6→S7 tops out at about 18 KB:** 15.05 ms × 10 Mbit/s, about 18
  packets of 1000 B.
- **Only the harness shapes queues.** It does so "for an incident"
  ([sim.rs:1431](../../src/sim.rs#L1431),
  [harness.rs:3-6](../../src/harness.rs#L3-L6)).
- **No won egg is on S6–S7**, and `[[harness.queue]]` is the one kit
  mechanism besides `echo` with no won egg.
- **One unchanged queue explains both runs.** Run 1's lower p99 doesn't
  mean a shallower queue. We ran our lossy world
  ([run16](../../worlds/lossy/run16.toml)) through run 2's logger at
  three queue depths and both runs' loads. Drops rise with load in the
  same ratio as the truth runs
  ([s6s7_drops.txt](evidence/s6s7_drops.txt)):

  | S6→S7 drops | Load 1.0 | Load 1.25 | Ratio |
  |---|---|---|---|
  | Truth runs 1 and 2 | 3,467 | 4,699 | 0.74 |
  | Simulated, 18 packets | 4,266 | 5,796 | 0.74 |
  | Simulated, 14 packets | 4,737 | 6,268 | 0.76 |
  | Simulated, 10 packets | 5,210 | 6,794 | 0.77 |

  The ratio barely depends on depth, so it doesn't pin the depth down.
  The simulation's absolute drops depend on our guessed camera bursts.

**Against it being an unwon egg:**

- Two readings lost. C11 claimed drops at low load behind a shallow
  queue; C12 claimed unequal delivery per source.
- **Our worlds reproduce the drops only with both cameras bursting in
  step.** Out of step behind the same queue, they lose nothing
  ([worlds/lossy README:80-89](../../worlds/lossy/README.md#L80-L89)).
  Runs 1–2 can't show bursts at 1 s resolution.

**C11 probably lost on its own floor, not on the reading.** This makes
its loss weaker evidence against the egg.

- **C11's thresholds**
  ([lib.rs:52-76](../../examples/our_detectors/egg29_lossy_6_7/src/lib.rs#L52-L76),
  unchanged since C11's b5da286):
  - at least 60 drops in a second, in at least 75% of seconds;
  - load under 70%;
  - no window p99 of 25 ms or more.
- **The same 18-packet queue at lower load**
  ([s6s7_drops.txt:4-5](evidence/s6s7_drops.txt#L4-L5)):
  - load 0.75: median 30 drops/s, and no second reaches 60;
  - load 0.5: no drops at all.
- **Effect:** if a claim run's yes case ran at load 0.75 or lower, C11
  said no. We don't know the claim-run loads.

**Untried readings:**

1. **Link, looser:** at least 5 drops/s while the link is under 50%
   busy, with every window p99 under 25 ms. No drop rule can see the
   queue at load 0.5.
2. **Customer:** one camera at most 50% acked while the other is at least
   90%.
   - Run 2: Cam-A is 31% acked and Cam-B 99.5%.
   - Run 1: Cam-B is 33% acked.
   - Local egg 33 (packaged, not sent) uses "under 2/3". This reading
     stays the same if claim runs move the queue.
3. **Traffic (incast):** a camera's 100 ms peak is at least 3× its mean.
   This needs 100 ms data, which is goal 5 of the run-3 design.

## 5. Netflix live, 2 s on / 2 s off (15%)

- **Pattern:** Netflix live (10.17.72.200/32 at S3, carved out of
  Netflix) sends 292 pkt/s for 2 s, then nothing for 2 s, the whole run
  ([run2:679-719](evidence/run2.print.txt#L679-L719)).
- **Destinations:** it sends to 12 viewers
  ([matrix_run2.txt](evidence/matrix_run2.txt)).
- **Delivery:** fully acked ([run1:4579](evidence/run1.print.txt#L4579)).
- **For it being an egg:** it is a /32 carve-out, like the Prime member.
- **Against:** the kit's `amazon` on/off preset makes exactly this shape
  ([world.rs:541-542](../../src/world.rs#L541-L542)), so it is likely
  world config.

## 6. Steam at line rate for 4 s, twice (12%)

- **Pattern:** Steam (S7 → S12) sends 78 pkt/s, except 1,243–1,250 pkt/s
  (10 Mbit/s) at 12–15 s and 28–31 s
  ([run2:979-1018](evidence/run2.print.txt#L979-L1018)). It fills S7→S12
  to 100% ([run2:4948](evidence/run2.print.txt#L4948),
  [run1:1904](evidence/run1.print.txt#L1904)).
- **The rate and schedule don't scale with load.** The same windows
  appear in both runs.
- **Against:**
  - The Customer agent found the bursts match the times both Amazon
    shopper groups are silent on the same link.
  - The kit's `steam` preset ("as fast as the law allows",
    [world.rs:543-544](../../src/world.rs#L543-L544)) is consistent with
    that.
  - The agent couldn't reproduce the 78/s floor with any law (aimd,
    rate_match, none), so this stays open.

## 7. What runs 1 and 2 cannot show (25% in total)

- **`ttl_start` above 64**
  ([world.rs:485-487](../../src/world.rs#L485-L487)). The logger keeps
  only the lowest TTL per port. A low `ttl_start` would have shown up as
  low TTL, and only Mapper did.
- **A `proto` override**
  ([world.rs:479-481](../../src/world.rs#L479-L481)): a preset run over
  the other protocol. Small constant TCP (Home users and Prime member at
  200 B) may already be `fortnite`/`janestreet` with `proto = "tcp"`, so
  this is weak.
- **Customer behaviour after 39 s, or exact ACK accounting:** neither is
  logged.

## 8. Weak leads (5% each)

- **Sync.** Two Sync customers at S1 send to S6. Both start at 19.9 s
  and send 1 s bursts every 4 s
  ([run2:884-895](evidence/run2.print.txt#L884-L895),
  [run2:1366-1383](evidence/run2.print.txt#L1366-L1383)). The beat and
  phase continue the 1–6 flaps (5.9, 9.9, 13.9, 17.9 s), and 1–6 is on
  Sync's path. That points to support traffic for egg 18 (won), not an
  egg of its own.
- **Ledger** (S9 → S13) shows seq 0 three times: `4 (750)` = announce +
  3×1000 B ([run2:248](evidence/run2.print.txt#L248)), and its receiver
  c54 acks 3. Three is odd, so it is not `echo`. It is most likely
  startup RTOs on the slow 13–14 and 12–13 links (eggs 10 and 15).

## Ruled out

| Looked at | Why it isn't an unwon egg |
|---|---|
| Scans | None. Fastly's fan-out at 0–3 s is replies to Home users; Akamai churns among its servers |
| Spoofing, unassigned or non-peer destinations | None in [matrix_run1](evidence/matrix_run1.txt) or [matrix_run2](evidence/matrix_run2.txt) |
| Low TTL | Mapper only (egg 7). TTL 59–60 are detours around failures |
| Packet sizes | The flood is the only change in size over time |
| Other link delay, capacity or wire loss | Only the won ones: 1–2 (14), 13–14 (10), 12–13 (15), 11–12 (16) |
| One-sided keepalive silences | After 6 s, every silence is a won egg: 1–6 flaps, the SRLG at 21.9 s, S5 at 30.9 s. Before 6 s, S2 and S7 go silent toward several neighbours at once. Our truth-like world with every keepalive gap removed does the same: S2 goes silent toward S1 and S7 at 802 and 900 ms, as in run 2 ([early_silences.txt:75-76](evidence/early_silences.txt#L75-L76) vs [:103-104](evidence/early_silences.txt#L103-L104)) |
| Backup / Dropbox-2 swings, Dropbox about 90% acked | Eggs 15 and 16 |
| Netflix's unacked packets; c58 stopping | Eggs 1 and 17 |
| Unknown 169/s of ~976 B seq-0 TCP | Server replies, which carry no seq |
| Small count mismatches (Ping 937 vs 954 etc.) | Logger estimates are exact only to within 10% |
| Akamai users' requests | Rotation among Akamai servers, all answered |

## What truth run 3 should log

The [run-3 logging design](https://github.com/ABatraCS/Networks-P1/blob/4008c0c/docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md)
(branch `abatra/run3-egg-logging`, 4008c0c) already covers four of these:

- One-way UDP senders: their destination and source count (#1).
- 100 ms rates for pausing senders (#3).
- Repeated sequence numbers, counting echo copies and retransmits
  separately (#2).
- Loss per camera and 100 ms camera rates (#4).

Add or keep, in this order:

1. **Repeated-seq counter per source.** Count adjacent repeats, kept
   apart from RTO resends. It confirms or kills #2 in one run.
2. **Highest TTL per port**, next to the lowest. It is the only way to
   see `ttl_start` above 64 (#7).
3. **The flood's destination and simultaneous source count**, plus
   whether anything flows back. Use this to settle #1's REQUIREMENTS
   before sending `claim-ddos`.
4. **S6→S7 queue depth per 100 ms and drops per camera.** Without it,
   #4 can't be told apart as incast or starvation.
5. **The per-customer ACK and data balance for every logged range.** A
   Customer egg we can't see yet (4–5 are unaccounted for) most likely
   shows here.

## Reproduce

From the repository root, after `cargo build --release` at the root and
in `examples/our_logger`:

```sh
bash submissions/egg-hunt-nov6/regen.sh
```

It reruns:

- the printer on both truth logs;
- the layout and chance scripts;
- the source→destination matrix
  ([scripts/traffic/matrix.py](scripts/traffic/matrix.py));
- the two Vault simulations;
- the S6→S7 sweep: run16 at three queue depths and up to four loads
  ([make_queue_worlds.py](scripts/physical/make_queue_worlds.py),
  [s6s7_drops.py](scripts/physical/s6s7_drops.py));
- the truth-like world without keepalive gaps, at each run's load
  ([make_nogap_world.py](scripts/physical/make_nogap_world.py),
  [early_silences.py](scripts/physical/early_silences.py)).

It then compares each output with [evidence/](evidence/) and exits
non-zero on any difference. It takes about 3 minutes.
