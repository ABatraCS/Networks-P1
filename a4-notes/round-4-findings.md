# Round 4 findings

What the Round 4 data shows, world by world. Each finding is labelled by where
it comes from.

## Sources

- Read API snapshot `as_of` 2026-11-20T05:24:59Z, in `api-snapshot/`:
  `statement-wN-r{3,4}.json`, `readings-wN-r{3,4}.csv` and `state.json`.
- Round 4 replays `runs/replay-wN-r4.simlog`, decoded with `a4_traffic`
  (see [Reproduce](#reproduce)).
- Switch logs `log-wN-r4.log`.

Check any number on the website before acting on it.

All amounts are in real Mb:

- Readings: bytes × 8 / 1e6.
- Replays: bytes × 10 × 8 / 1e6 (`mb_scale` 0.1).
- Replay egress matches the readings.

## Labels

| Label | Meaning |
|---|---|
| **[B]** | Business-relationship artifact: which agreements exist, their terms and labels, or what a partner does past our border |
| **[S]** | Switch artifact: what our switch program does (forwarding, drop rules, failover, route ranking) |
| **[B→S]** | A business fact that our switch turns into the outcome. Example: no agreement, so the only route is the Tier-1, so `tier1.rs` drops the traffic |
| *Cause unknown* | The data shows the effect but not its cause. The cause is left blank |

## Scores

| World | Our AS | Score R3 → R4 | Utility R3 → R4 | Tier-1 Mb R3 → R4 | Tier-1 fee R3 → R4 |
|---|---|---|---|---|---|
| W1 | 5 | 87.63 → **81.78** | 2412.9 → 2200.2 | 487.9 → 345.0 | 731.89 → 517.49 |
| W2 | 29 | 81.53 → **94.23** | 2485.8 → 2912.9 | 388.6 → 170.7 | 582.88 → 256.11 |
| W3 | 13 | 76.26 → **105.87** | 2259.4 → 2713.1 | 539.2 → 271.0 | 808.76 → 406.52 |
| W4 | 13 | 95.05 → **106.53** | 3026.5 → 3335.5 | 496.9 → 319.2 | 745.38 → 478.78 |

Company q in Round 4 (Amazon / Netflix / Zoom / Jane Street):

| World | Amazon | Netflix | Zoom | Jane Street |
|---|---|---|---|---|
| W1 | 0.730 | 0.721 | 0.721 | 0.244 |
| W2 | 0.988 | 0.997 | 1.001 | 0.506 |
| W3 | 0.961 | 0.955 | 0.968 | 0.323 |
| W4 | 0.993 | 0.995 | 1.006 | 0.311 |

Tier-1 fees fell in every world. It is the largest single change in utility in
W2, W3 and W4. **[B]**

- In Round 4 almost all of our Tier-1 Mb was inbound: other ASes reaching us
  through the Tier-1.
- So the fall means more ASes now reach us through agreements, ours or theirs.
- In W1 we sent only Calls out (8.16 Mb); in W2–W4 we sent nothing out.

## Main findings, largest first

1. **Reach limits Web/Video, not forwarding. [B→S]**
   - Homes' Web/Video to destinations we can reach only through the Tier-1 is
     dropped by `tier1.rs`. The share of homes' Web/Video dropped:

     | World | Dropped |
     |---|---|
     | W4 | 48% (284.7 Mb) |
     | W3 | 28% |
     | W1 | 14% |
     | W2 | 11% |

   - The drop rule is right on price: a home pays $1/Mb and the Tier-1 fee is
     $1.50/Mb. The gap is the missing agreements.
2. **W3 backup ping-pong. [S] and [B]**
   - Our crossing failed, and the backup we bought from jknetwork (#1272)
     looped on one IXP link.
   - Of 29.84 Mb handed over, 1.84 Mb was delivered.
   - The loop filled the queues at sw131.
   - #713's refund clause then billed us **$37.44** for our own looping
     packets.
3. **W1 lost peering with network (AS8). [B→S]**
   - Calls to and from AS8 went over the Tier-1 and were 0% on time.
   - Company Web/Video to AS8 was dropped, so company q fell to about 0.72.
   - Against Round 3:
     - companies earned $202.46 less (Amazon, Netflix, Zoom);
     - home Calls earned $212.80 less.
4. **W4: our traffic to Lucky Comets goes through 123455. [B→S]**
   - All 73.44 Mb we sent to our pass-mate went through 123455, our transit
     customer (#509). The direct peer link (#1277) carried none of it.
   - 123455 pays us $0.50/Mb on it, about $36.72.
5. **Inbound loss of 6–8% in W1 and W3 was ours. [B→S]**
   - Most neighbours' traffic to us lost 6–8% in W1 and W3, against 0–2% in W2
     and W4.
   - During the crossing failures our own hubs dropped inbound traffic for the
     other town:

     | World | Dropped during the failure | Dropped the rest of the round | Why |
     |---|---|---|---|
     | W1 | 36.0 Mb | 0.3 Mb | No backup |
     | W3 | 29.6 Mb | 0.3 Mb | Looping backup |

6. **Calls over the Tier-1 are always late. [S]**
   - Every Calls epoch on the Tier-1, in and out, R3 and R4, in every world,
     was 0% on time.
   - `tier1.rs` keeps Calls on the Tier-1, so we pay the fee for no value.
7. **GPT 1 (W2) lost 31% of what we sent it.** *Cause unknown*: the loss is
   past our border. **[B]**
   - It still beat RedBull, which lost 56.8% in Round 3.

## W1 (AS5)

### What ran

- We buy transit from Network Champions (#1139, $0.80/Mb on time).
- Peering with network (#634) and LAN Lords (#613) ended after Round 3.
- No backup agreement.

### Findings

- **Network Champions (AS27) settlement checks out. [B]**
  - $359.55 = $0.80 × 449.44 on-time Mb.
  - Out: 228.00 Mb, 92.0% on time, 2.7% late, 5.3% lost.
  - In: 263.60 Mb, 90.9% on time.
- **The network (AS8) gap. [B→S]**
  - Company Web/Video to AS8 was Policy-dropped at sw53:
    - Amazon: 14.96 of 14.96 Mb;
    - Netflix: 52.16 of 52.16 Mb.
  - This is why Amazon/Netflix q is about 0.72.
  - Zoom and home Calls to AS8 went over the Tier-1 (3.60 + 3.92 Mb) and
    were 0% on time.
  - Revenue against Round 3:

    | Item | R3 | R4 | Change |
    |---|---|---|---|
    | Amazon | $47.12 | $30.77 | −$16.36 |
    | Netflix | $140.26 | $90.99 | −$49.27 |
    | Zoom | $511.45 | $374.62 | −$136.83 |
    | Home Calls | $985.60 | $772.80 | −$212.80 |

  - Home Calls: 30.26 Mb offered, 22.08 Mb on time; 8.18 Mb at $35 each missed
    the target.
  - Tier-1 Calls were 0% on time in both directions: 8.16 Mb out, 7.8 Mb in.
  - Exempting company Web/Video from the drop would not pay. The fee on those
    67.12 Mb would be $100.68, against $65.63 of Amazon + Netflix revenue lost
    since Round 3.
- **Crossing failure 3.00–4.35 s (link22), no backup. [B] causes, [S] shows.**
  - Packets we sent during the window to our own other town:
    - Policy-dropped: 10.48 Mb;
    - link-dropped: 2.16 Mb;
    - sent to the Tier-1: 0.40 Mb.
  - Each town also lost its routes through the other hub's IXP (ASes 1–4,
    9–12). Policy drops rose:

    | Switch | Outside the window | During the failure |
    |---|---|---|
    | sw53 | 11.6 Mb/s | 34.1 Mb/s |
    | sw54 | 5.3 Mb/s | 13.6 Mb/s |

  - Inbound traffic for the other town was dropped at our hubs during the
    window:
    - Policy: 30.72 Mb;
    - LinkDrop: 5.28 Mb;
    - for comparison, 0.32 Mb was dropped in the rest of the round.
  - These drops are the 6–8% inbound loss from Claude 1, Claude 2, Anycast
    Badgers, boneless, networkarena and 123455.
- **Loss on other links:** *cause unknown*. **[B]**
  - 123455 (AS3) lost 13.8% of 202.16 Mb we sent.
- **No transit carried.**

## W2 (AS29)

### What ran

- We buy transit from GPT 1 (#1273, $0.65/Mb on time), 123455 (#434, $0.85)
  and RedBull (#498, $0.85; ranked last).
- GPT 2 buys from us (#894, $0.50).
- Backups:
  - we sell to bevo_baddies (#1268) and Burst Lanterns (#1269);
  - we buy from bevo_baddies (#1270).
- No failure on our links.

### Findings

- **The backup sales worked. [B], carried cleanly by [S].**
  - Burst Lanterns' and bevo_baddies' pass failed at about 1.83–3.02 s.
  - We carried 26.56 and 24.64 Mb across our crossing (sw291 ↔ sw292).
  - We earned $35.07 and $33.54.
  - No loop: the readings' `returned` is non-zero only in their direction to us.
- **GPT 1 (AS1, AI seat). [B]**
  - It carried our traffic to 14 destination ASes.
  - 31.0% of the 260.80 Mb we sent was lost and 1.2% was late:

    | Epoch | Web lost | Video lost |
    |---|---|---|
    | 0 | 41% | 45% |
    | 1 | 18% | 19% |

  - *Cause unknown* (past our border).
  - We pay only for on-time Mb: $0.65 × 284.40 = $184.86. The lost Mb still
    earn our homes nothing.
  - Ranking GPT 1 above RedBull was the team's choice. Round 3 supports it:
    RedBull lost 56.8% of 124.32 Mb out.
- **RedBull carried none of our traffic and still cost $63.58. [B→S]**
  - It is last resort, so it got no outbound traffic.
  - #498 bills every Mb either way: $0.85 × 74.80 Mb inbound.
  - #498 ends after Round 4.
- **Other settlements checked. [B]**
  - 123455: $116.96 = 0.85 × 137.60.
  - GPT 2 paid us $121.12 = 0.5 × 242.24.
  - We carried GPT 2's transit to and from AS30, 2, 3 and 4.
- **Reach drops. [B→S]** 11% of homes' Web/Video was Policy-dropped (no
  non-Tier-1 route to AS10, 22, 27).
- **QueueFull at sw291 [S]:** about 8 Mb.
- **Packet Lanterns (AS2) lost 12.4% of 53.44 Mb out.** *Cause unknown*.
- **Source subnets 73–76.** These sent 334.6 Mb to AS26, AS31, AS32 and inside
  our own AS, almost all delivered. *Role unknown*: the address map in the docs
  does not cover these subnets.

## W3 (AS13)

### What ran

- New peers: Net_doesnt_work (#1256), Lucky Comets (#1257), 123455 (#1060).
- Peering with jknetwork (#841) and Network Champions (#629).
- Backups:
  - we buy from jknetwork (#1272, $0.60/0.60/15/4);
  - we sell to jknetwork (#713, $0.80/0.80/20/5, with a refund for late Mb);
  - mutual backup with Stray Otters (#849, $0.60/0.60/15/4, cap $150).

### Findings

- **Crossing failure 1.70–3.05 s (link62). The backup via jknetwork looped.
  [S] on both sides.**
  - Our failover handed own-prefix packets to jknetwork:
    - sw131 → sw151 on link257;
    - sw132 → sw152 on link258.
  - jknetwork's switch sent each packet straight back on the same link instead
    of across its own crossing.
  - Our switch then sent it to jknetwork again.
  - Of 29.84 Mb handed over, every packet came back:

    | Outcome | Mb |
    |---|---|
    | Delivered | 1.84 |
    | QueueFull | 20.56 |
    | TTL expired | 3.92 |
    | No record | 3.52 |

  - Our switch has no check against sending a packet back out the link it
    came in on.
- **Loop side effects. [S]**
  - The bouncing packets inflated the readings:
    - 13→15: 618.56 Mb, 67.5% lost;
    - 15→13: 509.44 Mb, 82.2% lost.
  - They also filled the queues at our hubs during the window:
    - 13.44 Mb of our own apps' traffic was dropped at sw131 as QueueFull;
    - 29.6 Mb of neighbours' traffic to us was dropped (QueueFull 20.96,
      LinkDrop 4.88, TTL 3.76), against 0.32 Mb in the rest of the round.
  - Those inbound drops are the 6–8% inbound loss most neighbours show.
- **#713 billed the loop as a refund. [B]: settlement program design.**
  - We paid jknetwork **$40.752**:
    - #1272: $3.312 for the backup we bought;
    - #713: $37.44, an on-time payment to us of $4.416 minus a refund of
      $41.856.
  - The refund is 0.8 × 7.12 + 0.8 × 17.2 + 20 × 1.12 Mb.
  - #713 computes its refund from the 15→13 readings as `returned −
    returned_on_time`.
  - Those "returned" packets were our own looping packets, not jknetwork
    traffic. The replay shows no jknetwork traffic carried by us.
  - A meter's `returned` counts any packet that comes straight back into the
    AS it left, loops included.
- **Neither #849 (Stray Otters) nor #713 earned anything from real carriage.**
  The replay's only failure was our own crossing. **[B]**
- **Failure-window reach. [B→S]**
  - Each town lost routes through the other hub's IXP neighbours (ASes 9–12,
    17–20).
  - The backup covers only our own prefix, so those packets went to the
    Tier-1 route and were dropped.
  - Policy drops rose:

    | Switch | Outside the window | During the failure |
    |---|---|---|
    | sw133 | 9.8 Mb/s | 26.4 Mb/s |
    | sw134 | 9.9 Mb/s | 20.0 Mb/s |

  - This includes 13.92 Mb of cache traffic to AS19 (spatulameow).
- **Network Champions (AS11, peer #629) lost 55.1% of 120.72 Mb out.**
  *Cause unknown* (past our border). **[B]**
  - About 86 Mb of it was our traffic to far ASes 21, 22, 25, 26, 29 and 32,
    over routes AS11 offered us.
- **Other outbound loss.** *Cause unknown*. Claude 1, Claude 2 and Lucky Comets
  lost 14–17% of what we sent them.
- **Reach drops. [B→S]**
  - 28% of homes' Web/Video was Policy-dropped outside the failure (no
    non-Tier-1 route to AS 1, 2, 4–8, 23, 24, 27, 28, 30, 31).
  - Jane Street: 44% of Trading was Policy-dropped.
- **No transit carried.**

## W4 (AS13)

### What ran

- 123455 buys from us (#509, $0.50/Mb every Mb either way, refund $50 under
  90% on time, cap $400).
- GPT 2 buys from us (#897, $0.50).
- We buy from Rapid Otters (#1278, $0.50/Mb on time; labelled peer because of
  peer #636).
- Peers: Lucky Comets (#1277), LAN Lords (#1101), GPT 1 (#82), BMO (#594).
- Backup: we sell to boneless (#714).
- No failure on our links.

### Findings

- **Settlements checked. [B]**
  - #509: 123455 paid $264.28 = 0.5 × (212.56 + 316.00). About 99% on time,
    so no refund; the cap was not hit.
  - #897: GPT 2 paid $87.56 = 0.5 × (84.24 + 90.88).
  - #1278: we paid Rapid Otters $37.36 = 0.5 × (37.68 + 37.04), 100% on time.
  - Rapid Otters went from paying us $79.88 in Round 3 (#876, which they
    declined) to being paid $37.36.
- **The boneless backup worked. [B], carried cleanly by [S].**
  - Real carriage: in at sw132, out at sw131, 1.11–3.61 s, 50.16 Mb.
  - $83.28 = 0.8 × 12.64 + 0.8 × 34.96 + 20 × 2.16 + 5 × 0.40.
- **Traffic to Lucky Comets (AS14) goes through 123455. [B→S]**
  - All 73.44 Mb we sent to AS14 left through 123455 (AS19).
  - None used the direct peer link: link236 and link237 carried only Lucky
    Comets' 112.40 Mb to us.
  - Cause: 123455 is labelled customer under #509, and the usual rule ranks a
    customer route above a peer route.
  - Under #509, 123455 pays us $0.50/Mb on these Mb: about $36.72 of the
    $264.28.
  - So 123455 pays us for traffic that it carries for us.
- **Reach drops. [B→S]**
  - About 48% of homes' Web/Video was Policy-dropped. There is no non-Tier-1
    route to sectors 0, 1, 5, 6 and 7 (AS 1–8, 21–29, 31, 32); LAN Lords
    (AS30) is reachable.
  - Jane Street: 68.5% of Trading was Policy-dropped.
- **Transit carried for 123455:** to and from AS9, 10, 11 and 12, and from
  AS14. Billed under #509. **[B]**
- **LAN Lords (AS30) lost 14.6% of 15.36 Mb out.** *Cause unknown*.

## All worlds

- **Web/Video over the Tier-1 arrives on time. [S]**
  - Inbound Web and Video from the Tier-1 was 99–100% on time in every world in
    both R3 and R4.
  - The `tier1.rs` comment says Web/Video is "late about 40%" over the Tier-1.
    The R3 and R4 readings do not support that.
  - The drop rule still holds on price ($1/Mb home value against the $1.50
    fee).
  - We have no outbound sample, because we drop it.
- **Calls over the Tier-1 are never on time. [S]**
  - Every Tier-1 Calls epoch, in and out, R3 and R4, in every world, was 0% on
    time.
  - The comment's 76 ms against the 80 ms target does not hold end to end.
  - In R4 only W1 sent Calls over the Tier-1 (8.16 Mb, $12.24 in fee). Calls in
    W2–W4 went only to ASes we reach without the Tier-1.
- **Trading over the Tier-1 can never make 30 ms** (each Tier-1 link is
  32 ms). All Tier-1 Trading was 0% on time. Jane Street q (0.24–0.51) is a
  reach problem. **[B]**
- **External content (AS201) is the largest Tier-1 inflow** (W1 178, W2 109,
  W3 176, W4 176 Mb). We cannot avoid it.

## Not explained by the data

| Observation | Cause |
|---|---|
| Some q values exceed 1 (W2 Zoom 1.001, W4 Zoom 1.006) | |
| W3 R3 and W4 R3 statements are identical for Calls and q | |
| GPT 1's loss pattern (41–45% in epoch 0, 18–19% in epoch 1) | |
| Loss on Network Champions' W3 link, 123455's W1 link, Packet Lanterns, LAN Lords | |
| W4 Zoom revenue fell from $843.73 to $573.43 at q ≈ 1.0 (the q² split depends on other ASes' q, which we cannot see) | |

## Recommendations

### Switch

1. **Never send a packet back out the link it arrived on;** drop it instead.
   - This stops the W3 loop from our side, whatever the backup seller does.
   - It also frees the queues that dropped 29.6 Mb of inbound traffic.
2. **Drop Calls on the Tier-1 too:** `A4_TIER1_DROP=web,video,trading,calls`.
   - Every Call on it was late, so this only saves fees.
   - Fix the `tier1.rs` comment at the same time.
3. **W4: decide whether traffic to Lucky Comets should use the direct peer
   route.**
   - The current path earns about $37 a round from 123455.
   - Recommend: keep it for now, and rank the direct route first if 123455
     raises it.

### Business

1. **Rewrite #713's refund before it renews.** Bill a refund only on Mb the
   seller actually carried, not on `returned`, which counts loops.
   - Until then, decline its renewal.
2. **Do not renew the backup purchase from jknetwork (#1272)** unless jknetwork
   shows its switch carries backup traffic across its crossing.
3. **W1: re-sign peering with network (AS8).** It is the cause of the company q
   drop and the late Calls.
4. **W1: buy a backup for our crossing.** W1 and W4 have none.
   - W1's 1.35 s failure dropped 36.0 Mb of inbound traffic and 12.6 Mb of our
     own cross-town traffic.
5. **W4 and W3: seek reach into the far sectors.** This is the largest dollar
   gap in both worlds.
6. **W2: keep GPT 1 ahead of RedBull,** and watch its loss next round.

## Reproduce

```sh
cd tools/a4_replay && cargo build --release --bin a4_traffic && cd ../..
tools/a4_replay/target/release/a4_traffic --replay runs/replay-w3-r4.simlog --out /path/w3.jsonl
python3 -I tools/replay_analysis/scan.py /path/w3.jsonl 13
python3 -I tools/replay_analysis/fate.py /path/w3.jsonl 13 1.70 3.05
python3 -I tools/replay_analysis/backup_use.py /path/w3.jsonl 13 15
python3 -I tools/replay_analysis/nbrates.py api-snapshot/readings-w3-r4.csv 13
```

Our AS: W1 5, W2 29, W3 13, W4 13.

| Script | What it shows |
|---|---|
| `scan.py` | Links, failures, egress and ingress by link, drops |
| `fate.py` | First outcome of every packet our apps sent |
| `transit.py` | Packets neither from nor to us |
| `backup_use.py` | Packets we handed to a neighbour that came back |
| `carry_path.py` | A neighbour's packets we carried back to it |
| `by_dst.py` | What we sent a neighbour, by destination |
| `exit_for_dst.py` | Which neighbour carried our traffic to one AS |
| `egress_detail.py` | Non-own traffic to one neighbour |
| `trace.py` | Hop-by-hop trace of sample packets |
| `in_drops.py` | Drops of traffic addressed to us, inside and outside a time window |

`egress_detail.py` and `scan.py`'s "transit" column count every egress event,
so a loop inflates them. The other scripts count unique packets.
