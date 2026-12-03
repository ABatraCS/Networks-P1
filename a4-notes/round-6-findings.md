# Round 6 findings: red flags and missed opportunities

Written 2026-12-03 from the Round 6 results. Each item carries its numbers,
its source and a proposed action; nothing here is decided. Decisions go in
[round-decisions.md](round-decisions.md). Every dollar figure comes from a
single round, so treat it as an estimate. Check the website before clicking.

Deadlines:
- Auction 3 closes Thu Dec 3, 20:00 CT.
- The Round 7 cutoff is Fri Dec 4, 22:00 CT (2026-12-05T04:00Z).

These come from the read API at `as_of` 2026-12-03T05:51:28Z.

## Sources

- **Read API** (2026-12-03T05:51:28Z), saved in `runs/`:
  - statements, `statement-wN-r6.json`;
  - meter readings, `readings-wN-r6.csv`;
  - border reports for Rounds 5 and 6, `border-wN-r5.csv` and `border-wN-r6.csv`;
  - Race Director messages, `rd.json`;
  - agreements, `state.json`.
- **Results page downloads:**
  - switch logs, `log-wN-r6.log`, decoded with `a4_diary`;
  - replays `replay-w2/3/4-r6.simlog`, decoded with `a4_traffic`.
  - The W1 replay downloaded as 0 bytes, so W1 relies on readings, border
    report and log only.
- **Replay scale:** the replay runs at a tenth of real rate (Tier-1 link
  4 Mb/s against the real 40). Replay figures below are multiplied by 10.
  They match the meter readings within 1–2 Mb.
- **Our seat:** AS5 in W1, AS29 in W2, AS13 in W3 and W4.

## Scores

| World | R4 | R5 | R6 | R6 utility | Change from R5 |
|---|---|---|---|---|---|
| W1 | 81.8 | 94.4 | **100.5** | $3,125 | +$829 |
| W2 | 94.2 | 107.9 | **110.4** | $3,330 | +$476 |
| W3 | 105.9 | 101.9 | **104.3** | $3,286 | +$128 |
| W4 | 106.5 | 115.7 | **128.5** | $3,593 | +$504 |

Every world improved. Every statement payment reproduces from the meter
readings: each agreement billed what its terms say.

## Red flags

Ranked by dollars a round.

### 1. W1 network: the $400 cap binds, and its transit via Network Champions costs us money

- **Volume:** 955.8 Mb crossed between us and network (472.5 out, 483.3 in).
- **Bill:** #1614 would bill (955.8 − 160) × $0.80 = $637, but its cap is
  $400. That leaves **$237 unbilled**.
- **What network sends:** 406.5 of the 483.3 Mb network hands us is transit
  (border report). We hand Network Champions 367 Mb of transit (154 Mb in
  total in Round 5) and 123455 378 Mb (340 Mb in total in Round 5).
- **Network Champions bill:** $234 → **$523**. That's +360.6 on-time Mb at
  $0.80 (#1139).
- **Why it loses:** reselling Network Champions' routes to network only
  breaks even below network's cap. Above it, each Mb costs us $0.80 and
  earns nothing.
- **Net:** still positive. The deal brought in $400; the W1 Tier-1 bill
  fell by 92 Mb ($138); Calls on time went from 21.4 to 30.4 Mb.
- **Data gap:** without the W1 replay, the part of the extra Network
  Champions traffic that is network's can't be measured. Download the W1
  replay again.
- **Proposed:** before the Round 7 cutoff, offer network a new file at
  about a $650 cap (Round 6 volume), and decline #1614's renewal only once
  they sign it. If they won't, offer the near tier: $0.50, without the
  routes across the ring. Not signed and not declined, #1614 renews at the
  $400 cap.

### 2. W1 123455 (#1459, their own file): the $100 cap binds, and they slowed our Video

- **Volume:** 725.1 Mb crossed (614.3 out, 110.8 in).
- **Bill:** at $0.50 above 80 Mb free it would be $323; it paid $100. That
  leaves **$223 unbilled**.
- **What we hand them:** 378 of the 614 Mb is transit to 123455's
  customers. Some of it is network's, so both buyers' caps bind on the
  same bytes.
- **Delay:** 123455 held our Video 138.6 ms against 50.8 ms for everyone
  else's (Round 5: 18.9 against 25.0). Video's target is 400 ms, so it
  still arrived on time. This could be throttling, or congestion from our
  near-doubled volume. One round is a question, not an answer.
- **Proposed:** offer `w1_123455_near_transit` with a higher cap
  ($250–300), and decline #1459 only once they sign it. 123455 is also a
  cache partner, so cache access is part of the bargain.

### 3. W2 GPT 1 (#1273): about a third of our traffic is lost inside it, two rounds running

- **Loss inside GPT 1:** 77.6 of 240.4 Mb (32%) in Round 6; 81 of 218 Mb
  (37%) in Round 5.
- **Cause:** the switch log shows GPT 1's queues full (`queue_full`), so
  it's congestion rather than a deliberate drop.
- **Whose traffic:** all of it is our own (replay), mostly Video, so we
  lose about **$78 a round** of home value. We pay only for on-time Mb
  ($163 in Round 6).
- **Constraints:** GPT 1 is an AI seat, so we can't chat with it. Moving
  these destinations to 123455 (#434, $0.85 on every Mb, ~0% loss) costs
  more than it recovers at Web/Video prices.
- **Proposed:** watch. Revisit if Calls or company q start to suffer.

### 4. W3 Network Champions (peer #629): 38–52% of what we hand it is lost inside it

- **Loss inside them:** 67.7 of 178 Mb (38%) in Round 6; 93 of 179 Mb
  (52%) in Round 5.
- **Cause:** the switch log shows Network Champions' queues full on Video.
- **Cost:** it's free peering, so the cost is about **$68 a round** of
  home value. W3 Video arrives on time only 77% of the time, the lowest of
  our four worlds.
- **Proposed:** a person sends a facts-only message: "Round 5 and Round 6,
  World 3: 93 and 68 Mb of our Video/Web lost inside you, 52% and 38% of
  what we handed you; your queues were full. Is a link of yours
  congested?" If it persists, rank another route above them for the
  destinations that have one.

### 5. W4 failover through Anycast Owls lost most of the traffic

- **Failures:**
  - our crossing, 1.00–2.35 s;
  - an IXP port, 3.20–4.70 s.
- **Loss in the first meter epoch (0–5 s):**
  - we handed Anycast Owls 244 Mb, of which 34 arrived on time and 209 were lost;
  - they handed us 273 Mb, of which 191 were lost.
- **Backup (#1449):** it carried 38 Mb of our traffic between our towns,
  14 of it on time, so we paid $0.
- **Unexplained:** the border report counts only 22 Mb lost inside Anycast
  Owls and 17 Mb inside us, so most of the loss was elsewhere: on the
  failed links, or after they handed it on.
- **Switch gap, open since Round 5:** the switch has no backup preference
  and no loop guard ([round-decisions.md](round-decisions.md), W1/W4
  backup row).
- **Proposed:**
  - trace one failover flow in the W4 replay (`tools/replay_analysis/trace.py`);
  - build the backup preference (boneless first in W4) and the loop guard;
  - keep #1449, since an unused or failing backup costs $0.

### 6. W3 unpaid transit through the shared AS13 seat (already known)

- **Volume:** 224 Mb a round with no paying neighbour at either end
  (Round 5: 424–506 Mb). That's 298 Mb counted, less 74 Mb of Stray
  Otters' backup traffic, which #849 pays for ($94).
- **Biggest flows:**
  - spatulameow ↔ Network Champions, 54 Mb;
  - Claude 2 → Lucky Comets, 27 Mb;
  - spatulameow → Anycast Badgers, 16 Mb.
- **W2 and W4:** every Mb of transit enters or leaves through a paying buyer.
- **Proposed:** keep (the Round 6 decision sheet, option a). W4 income
  from the shared-seat buyers was $395 in Round 6. W3's cost is capacity,
  and our W3 queue drops stayed small.

### 7. Data and tooling

- The W1 replay downloaded as 0 bytes: download it again.
- `tools/sync_sales.py` blocks cache partners whose only file is their own
  transit upload (W1 123455, W2 Rapid Otters). It is corrected by hand
  after each run; fix the script.
- Two test files fail because an uncommitted `submission/sell/README.md`
  edit removed two rows.
- The log's Calls delivery disagrees with the meter: sampled 0.960 against
  0.486.

## Missed opportunities

| # | World | What | Rough value a round | Proposed action |
|---|---|---|---|---|
| A | W1 | **Sign #1422** (consortium cable, IXP 2 → IXP 6). Claude 2 and network have signed; we and LAN Lords haven't. W1 Jane Street q is 0.26, our lowest: Trading through Network Champions arrives late (Network Champions alone holds it 30 ms, the target is 30 ms) | Jane Street pays $175 now; a q near 1 is worth more | A person signs before **Thu Dec 3, 20:00 CT**; LAN Lords must sign too |
| B | W3 | ~145 Mb a round to nine ASes (1, 4, 5, 7, 8, 24, 27, 28, 30) we can reach only through the Tier-1, so the switch drops it | ~$145 of Web/Video | Sectors 0, 1 and 7 (six of the nine) should come through 123455's microwave from Round 7, when #1060 ends and #1544 stands alone. Check in Round 7. AS24, 27 and 28 still need a route |
| C | W2 | bevo_baddies: 188 Mb of cache blocked (cache gate); our offers #1617 and #1618 are unsigned | Up to $144 (cache-access file) | Follow up with bevo_baddies |
| D | W2, W1 | Silent Falcons (AS27) and AS10 in W2 are reachable only through the Tier-1: ~53 Mb dropped. Peer offers #1605 (W2) and #1603 (W1) are unsigned | ~$50 | Follow up with Silent Falcons |
| E | All | Near transit's 160 Mb free allowance absorbs the cache: a partner's ~120 Mb of cache sits inside it. W2 Rapid Otters gets 122 Mb of cache plus transit for $61 under its own file (#1542); the cache-only price is $90 | $30–90 a partner | Next sell-file build: count the cache outside the free allowance, or lower it for cache partners |
| F | W4 | AS27 is reachable only through the Tier-1 (~16 Mb dropped); Lucky Comets doesn't announce its prefixes over peering #1277 | ~$20 | Low priority |

## Checked and fine

- **No dumping on us.** `unannounced` into us is 0 in every world and
  class, Round 5 and Round 6. Our own `unannounced` into others is also 0.
- **Every payment matches its terms:**
  - network $400 (cap);
  - Burst Lanterns $400 = $256 transit ((461 − 160) × $0.85) + $144 cache (cap);
  - Network Champions W1 $523 = 653.2 on-time Mb × $0.80;
  - GPT 1 W4 $177 = 354 on-time Mb × $0.50;
  - LAN Lords $220 = 275 on-time Mb × $0.80;
  - 123455 W2 $258 = 304 Mb × $0.85;
  - W4 GPT 2 $219 and 123455 $176 at $0.50;
  - Bmobile W4 $85 (cap).
- **W2 123455 bill, +$134 on Round 5:** Burst Lanterns' traffic (64 Mb out,
  59 Mb in), which Burst Lanterns pays for at the same $0.85: break-even,
  as designed.
- **W2 network → sector 0 (57 Mb):** enters from GPT 2 (AS25), our transit
  buyer, which pays for it.
- **W3 #1544 (123455):** 76.5 Mb crossed, inside the 100 Mb free, so $0.
- **W4 Round 6 checks pass:**
  - GPT 1 (#1573) carries 131.5 Mb beyond AS17, and LAN Lords (#1438)
    132.2 Mb beyond AS30, so both give real reach;
  - W4 utility rose $504, and Jane Street q went from 0.3 to 0.7.
- **Cache gate:** only bevo_baddies is blocked. Each paying partner got
  ~117–122 Mb of cache (Burst Lanterns 189 Mb, from two caches).
- **W2 TTL drops** (400 in the replay) are our own 51-byte control packets,
  not a routing loop.
- **Our own drops ("policy")** are the Tier-1 drop ([tier1.rs](../examples/a4_switch/src/tier1.rs))
  and the bevo_baddies cache block, both by design.

## Before the Round 7 cutoff

1. **Person, by Thu 20:00 CT:** sign #1422.
2. **Person:** download the W1 Round 6 replay again.
3. **Team:** decide on items 1 and 2 (network and 123455 caps). Then a
   person offers the new files and declines the old renewals only once
   they're signed.
4. **Person:** send the Network Champions W3 message (item 4), and follow
   up with bevo_baddies (C) and Silent Falcons (D).
5. **Agent, after the team decides:**
   - rebuild the sell files (caps; free allowance for cache partners);
   - run `tools/sync_sales.py`; check `signed.txt` drops network if #1614
     ends;
   - rebuild the switch.
6. **Agent (switch, Round 7):** border filter, backup preference and loop
   guard. See the Round 6 switch rows in [round-decisions.md](round-decisions.md).

## Reproduce

```sh
python3 tools/money/fetch.py                       # state, statements, readings (read API)
# border reports and RD messages: na4.get("/api/border.csv?r=6&w=W"), na4.get("/api/rd")
tools/a4_replay/target/release/a4_traffic --replay runs/replay-w2-r6.simlog --out /tmp/w2.jsonl
tools/a4_replay/target/release/a4_diary --log runs/log-w2-r6.log --out /tmp/diary-w2   # drop_causes.csv
```

- **Payments:** readings Mb = `bytes` × 8 / 1e6, summed per pair. A
  file's terms are in `state.json` `agreement_files[].terms`.
- **Border report:** `to_them + announced + unannounced = bytes`. Compare
  `inside_ms` with `others_inside_ms`.
- **Replay Mb:** multiply by 10 (Tier-1 link 4 Mb/s in the replay, 40 Mb/s
  real).
- **Who pays for transit:** decided by the neighbour the traffic enters or
  leaves through (`PacketIngress` port → link → far owner), not by its
  source and destination AS.
