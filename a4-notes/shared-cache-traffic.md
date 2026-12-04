# Shared-cache traffic: what it is, where it goes, how to split it

Evidence: the Round 4 replays (`runs/replay-w{1..4}-r4.simlog`, decoded with
`tools/a4_replay/target/release/a4_traffic`), the W3 Round 4 readings,
`tools/try-hardware.py`, `rules.json` and the switch source.

- **Scripts:** `tools/replay_analysis/cache_trace.py` and `cache_exits.py`.
- **Newest data:** Round 4 is the newest round saved in `runs/`. Rerun the
  scripts when later replays are saved.
- **Scale:** packet counts are from the replay, which is at 1/10 scale. One
  replay packet is about 0.08 real Mb. The W3 readings confirm the scale
  (see section 1).
- **Source:** nothing here was read from the website.
- **Not covered by the hardware handout.** It covers Auction 1 only and says
  nothing about the cache.

## 1. What traffic the cache sends

- **What it carries.** Each shared cache takes `hardware.shared_cache.share`
  (0.4) of the *external* Web and Video traffic: the content that only the
  Tier-1 reaches (`traffic.external`: Web 9, Video 21 Mb/s per AS). It serves
  our own homes and the homes of every joint-bid party at the cache's IXP.
  Homes in both towns are served.
- **Direction.** One way only: from the cache to homes. No Calls, no Trading,
  no company traffic, and nothing comes back.
- **Volume.** About 30 Mb/s × 10 s × 0.4 = **120 real Mb a round for each
  home AS served**. A second cache serving the same homes takes 0.4 of what is
  left, so two caches serve 0.64 of it, about 192 Mb. W2's Burst Lanterns and
  bevo_baddies get this: about 2,400 replay packets each, against about 1,500
  for single-cache partners. Our own W2 homes get the 0.64 share too.
- **Source addresses.** The cache's packets come from our own address space,
  in subnets 64 to 127. We saw `10.<us>.65.1` and `.66.1` (Web, Video), and in
  W2 also `.73`–`.76` for the second cache. Our homes and companies use
  subnets 1–3, 17–19, 32 and 129–131. So **`ip_src` inside
  `10.<us>.64.0/18` means a cache packet**.
- **Metering.** It crosses our border as our traffic to the partner and shows
  on the meter. W3 13→19 (spatulameow) shows Web 41.7 Mb and Video 95.9 Mb.
  A non-partner neighbour gets about 10.3 and 23.8 Mb. The extra is about
  103 Mb: 120 Mb less the Round 4 losses below. Settlement files bill this
  traffic like any other:
  - a transit file billed per Mb "either way" bills it;
  - in a paid-peering file it counts as Mb we sent.
- **Who earns.** The partner's homes pay the partner (R9). We earn nothing
  on it unless a file bills it. The partner saves the Tier-1 fee on that
  traffic: $1.50/Mb × 120 Mb = $180 a round. For our own homes, the cache
  saves us the same.

## 2. Where it enters our network

**In every world the cache sits on access switch x3, which hangs off the west
hub x1.** This is true even when the cache was bought for our east IXP. The
first switch that sees a cache packet is 53 (W1), 293 (W2) or 133 (W3, W4).
The IXP named in the joint bid only decides *whose homes are served*. It does
not decide where the packets start. Anything bound for the east IXP, or for
our own east town, crosses our crossing: 10 ms, and it fails with its pass.
Every world has the second cable, so the crossing carries 200 Mb/s. The
replay shows 20 Mb/s at 1/10 scale.

**Possible game bug.** The website lists W3's cache at "hub 132" and W2 #123
at "hub 292", both east hubs. Yet their packets start at 133 and 293, under
the west hubs. If a Round 5 replay shows the same, report it on Ed (R30).
The deadline is the second cutoff after that round's results.

This is inferred from one round of replays. The `AppAdded` events do not
name a switch, so we used the first ingress switch. `tools/try-hardware.py`
also always puts the cache on `10a+3`.

**How the cache can fail.** Because the cache is on x3, our IXP port failing
does not take the cache down. It does cut off the partners reached through
that port.

From there it is routed **by destination like any other packet**. Each hub
uses the route our policy picked for the partner's home prefix, so a partner
is reached at whichever of our IXPs our routing table prefers.

**At x1 the split is by town, every time.** Partner homes have one subnet per
class in each town: Web, Video and Calls are `.1`–`.3` in the west and
`.129`–`.131` in the east.

- **West-town subnets** leave at the west IXP.
- **East-town subnets** of a sector-mate cross to x2 and leave at the east
  IXP (`cache_exits.py`).
- The few exceptions are the failure windows.
- **Our companies' traffic to the same homes takes exactly the same exits.**
  It includes Calls to `.131`.

### Round 4, per world

| World (us) | Cache bought at | Partner | Where it reaches them | Crosses our crossing? | What happened (replay packets) |
|---|---|---|---|---|---|
| W1 (AS5) | IXP 1 (west) | 123455 (AS3, adjacent) | west hub 51 → 32 | no | 1,513 handed over |
| | | Bmobile (AS6, sector-mate) | west 51→61 for ~840, **east 52→62 for ~650** | **half** | 17 lost (LinkDrop at 51) when the crossing failed at 3.0–4.35 s |
| | | our homes | both towns | east town | 1,410 of 1,512 delivered; 82 Policy-dropped, 18 LinkDrop during the failure |
| W2 (AS29) | IXP 7 (west) and IXP 0 (east) | Rapid Otters (AS26, adjacent) | west 291→262 | no | 1,502 handed over |
| | | spatulameow (AS3, adjacent) | east 292→31 | **yes** | 1,510 |
| | | Burst Lanterns, bevo_baddies (AS31, AS32, sector-mates, both caches) | **~50/50** west 291→311/321, east 292→312/322 | **half** | ~2,400 each |
| | | our homes | both towns | east town | 2,396 delivered; 37 QueueFull at 291 across all destinations |
| W3 (AS13) | IXP 4 (east) | spatulameow (AS19, adjacent) | east 132→191 | **yes** | 177 Policy-dropped at 133 during the crossing failure (1.7–3.05 s); 38 more lost at 131 |
| | | jknetwork (AS15, sector-mate) | west 131→151 and east 132→152 | **partly** | caught in the 13↔15 loop during the failure ([round-4-findings.md](round-4-findings.md), W3) |
| | | our homes | both towns | east town | 1,410 of 1,513 delivered; 82 QueueFull + 16 LinkDrop at 131 |
| W4 (AS13) | IXP 3 (west) | Bmobile (AS10, adjacent) | west 131→102 | no | 1,508 handed over; clean |

The W2 crossing carried about 5,070 cache packets in Round 4, about 405 real
Mb. That is 40 Mb/s on average, a fifth of the 200 Mb/s crossing:

- about 1,190 to our own east town (unavoidable);
- 1,490 to spatulameow (unavoidable: they are only at the east IXP);
- about 2,380 to the two sector-mates. **These can be avoided.**

The W3 Policy drops come from our Tier-1 drop rule (`examples/a4_switch/src/tier1.rs`).
With the crossing down, the best route to AS19 was the Tier-1, and Web and
Video sent toward the Tier-1 are dropped.

## 3. How we can split routes for it

Ordered by value for effort. None of these is decided. Each one is a switch
change the team has to choose.

### S1. Sector-mates: hand over at the west IXP (hot potato)

- **Who it applies to:** sector-mate partners, who are at both of our IXPs:
  - W1 Bmobile;
  - W2 Burst Lanterns and bevo_baddies;
  - W3 jknetwork.
- **The change:** at the west hub x1, point the partner's prefixes (both of
  their towns) at our **west** IXP port, even where the policy's route goes
  east. Then their east-town homes are reached over *their* crossing, not
  ours.
- **Gain:**
  - frees our crossing: about 190 real Mb a round in W2 and about 52 in each
    of W1 and W3. With 200 Mb/s that is minor in normal running;
  - their cache traffic no longer dies when our crossing fails.
There are two ways to build it. Leave x2 alone in both: traffic from our east
town still exits at the east IXP.

- **Destination only (cheap).**
  - **What it does:** at x1, route the partner's east-town **Web and Video**
    subnets (`.129`, `.130`) to the west IXP port. Leave Calls (`.131`) on the
    current route.
  - **Side effect:** it also moves our **company** Web and Video to those
    homes. In Round 4 that was about 600 replay packets a round per
    sector-mate (W1 Bmobile 363, W2 about 415 each, W3 jknetwork 352). That
    traffic then rides the partner's crossing and counts in our company q
    (R10). It is still well inside its 200 / 400 ms targets, but if their
    crossing fails, our company traffic is lost there.
- **Cache only (exact).**
  - **What it does:** match `ip_src` in `10.<us>.64.0/18` as well, so that
    only cache packets move.
  - **Cost:** it needs the source match described under S3.

**Check first, for either way:**

- that the partner announces its east-town prefixes to us at the west IXP
  (R23: we may send only what they announced there);
- that their crossing is not a worse place to lose the traffic.

### S2. Adjacent partners at the east IXP: decide what happens when our crossing is down

- **Who it applies to:** W2 spatulameow (AS3) and W3 spatulameow (AS19). They
  are only at our east IXP, and the cache is in the west, so their traffic
  must cross.
- **When the crossing fails, there are three choices:**
  - **Drop.** This is what happens today, through the Tier-1 drop rule. It
    costs us nothing; the partner loses those Mb for that window.
  - **Tier-1.** We pay $1.50/Mb and earn $0. Do not do this without a fee
    file.
  - **Through a sector-mate's crossing.** That is transit; it needs a signed
    agreement with that sector-mate and is not worth it for unpaid traffic.
- **Recommendation:** keep dropping. Instead, say plainly to these partners
  that cache delivery depends on our crossing.

### S3. Put unpaid cache traffic behind paid traffic in our queues

- **The problem:** cache-to-partner packets share x1's queues and the
  crossing with traffic we are paid for. In W2 they put about 40 Mb/s on
  average on the 200 Mb/s crossing.
- **Weak evidence so far.** Round 4 shows little paid traffic actually
  displaced:
  - W2 x1 dropped 99 packets as QueueFull: 37 cache, 29 home, 9 company,
    24 other.
  - Most of W3's QueueFull at 131 was the 13↔15 loop, not normal load.
- **When to do it:** this is insurance for heavier rounds, not a measured
  loss. Measure non-cache QueueFull again
  on later replays before building it.
- **The change:** give packets with `ip_src` in `10.<us>.64.0/18` *and* a
  destination outside our AS a lower queue. Our own homes' cache traffic
  stays where it is.
- **This one needs a source match.** Today the pipeline routes on `ip_dst`
  only (`T_ROUTE`, LPM) and picks a queue on DSCP only (`T_CLASS`); see
  `examples/a4_switch/src/router.rs`. Stage 4 already loads `ip_src` masked
  to /16 for a border check.
- **Unverified:** whether a /18 compare and a queue override fit in the
  budgets.
  - Stage 4 already makes three table lookups against `mem=3`.
  - Check the stage ALU and memory limits (`switch_program` in
    `rules.json`) and the `make test` grid.

### S4. A separate route for cache traffic (most general, most work)

- **The idea:** pick the exit for cache packets independently of the
  destination's normal route. Examples: always the IXP nearest the cache,
  never the crossing, never the Tier-1.
- **How:** fold a "from the cache" bit into the route lookup key
  (`ip_dst | 1<<32`), and install a second set of `T_ROUTE` entries for
  cache traffic.
- **Unverified:** how the SDK applies `prefix_len` to a 64-bit LPM key
  (`docs/tinyvm.md` says LPM masks the high bits, but `route_entry` puts the
  address in the low 32). Test this in the kit before relying on it.
- **When:** only worth doing if S1 and S3 turn out not to be enough.

## 4. Selling or charging for cache traffic

### Where things stand

Read API, `as_of` 2026-11-30T18:49:34Z.

- **Every cache partner is a free peer with us.** No file bills any cache
  traffic.
- **The joint bids pay $0** (`cap: 0`). They run Rounds 4–9 and cannot be
  declined.
  - Their code promises nothing.
  - Their `reads` say the cache "serves" each party. That is the only
    promise.
- **Renewals at tonight's cutoff.** Peer files whose term ends with Round 4
  renew at the Round 5 cutoff (2026-12-01 04:00Z) unless declined:
  - W1 Bmobile #571;
  - W4 Bmobile #594;
  - W2 Burst Lanterns #454;
  - W3 jknetwork #841.
- **The rest run through Round 5:** #420, #620, #618, #632, #330.
- **Fee files are already built for all eight partner pairs.**
  - Files: `submission/sell/w*/…_cache_access.wasm`.
  - Each is a flat fee: $0.75 × 120 Mb = $90 a round, 5 s periods with an
    outage free, cap $90.
  - Each also carries a peer link. That is harmless next to an existing
    peer file, because two teams may hold several agreements.
  - Index: `submission/sell/README.md`.
- **Burst Lanterns** made "no ongoing fee" a condition of joining, in chat.
- **The user dropped cache fees on 2026-11-19.** Reopening them is a new
  decision.

### Ways to charge

1. **Flat fee file (already built).**
   - **Why flat:** the meter cannot tell cache packets from our other Web
     and Video to them, so a flat fee is the only clean bill.
   - **Value to them:** the cache saves them about $180 a round in Tier-1
     fees, or $288 with two caches. It also takes about 12 Mb/s off their
     40 Mb/s Tier-1 links, which lifts their on-time Web and Video.
   - **Price:** $90 leaves them about $90 better off. Anything up to about
     $180 still leaves them ahead.
   - **R33 (sham deals):** $90 against about 120 Mb of metered Web and Video
     is $0.75/Mb, close to what the traffic is worth, so it should not look
     like a sham deal.
2. **Transit file instead.**
   - **How it bills:** a buyer billed per Mb "either way" pays for cache Mb
     automatically, because they are metered as our traffic to them. At
     $0.85 that is about $102 a round for cache traffic alone.
   - **Only for adjacent partners.** We do not sell transit to sector-mates
     (logged rule).
3. **Metered excess (not recommended).**
   - **How it would bill:** charge for our Web and Video to them above a
     baseline. Non-partners get about 10 Mb Web and 24 Mb Video a round.
   - **Why not:** it is fragile. The baseline moves with our routing and
     with failures.

### Leverage: what we can withhold

- **The peer files don't decide cache delivery.**
  - [user, 2026-11-30] Cache traffic is not part of the peering, and our
    switch can send it wherever we choose.
  - The docs don't say otherwise.
  - Round 4 cannot test it: every partner also had a peer file.
  - So declining or renewing a peer file is not the lever, and the peer
    files can renew on their own merits. Sector-mates still carry our
    company traffic.
- **Our switch decides, alone.**
  - **The change:** drop or deprioritise packets with `ip_src` in
    `10.<us>.64.0/18` toward a partner that has not signed a fee file. Our
    other traffic is untouched.
  - **Build cost:** the source match from S3, plus a per-world AS list. The
    sell README already notes that a peer link "can gate it only by an
    AS-number list".
  - **Softer version:** fee payers get S1's direct handover and normal
    queues; non-payers get the lowest queue and nothing during our crossing
    failures.
- **Risks.**
  - Partners paid 25–50 credits each toward these caches. The `reads` text
    says the cache serves them.
  - Burst Lanterns joined on a no-fee condition.
  - The instructor said (user-reported) that whatever real businesses do
    outside a contract is fine. The partners will still see the drop in
    their own readings.
  - The likely cost is goodwill for later renewals and backups. A rule is
    unlikely to bite.

## 5. Do two caches save twice as much?

**No.** The second cache serves 0.4 of what is *left*: 0.4 + 0.6 × 0.4 =
0.64 of the Tier-1-only Web and Video. The first serves 0.4, so the second
adds 60% of what the first did.

| | Served a round | Our Tier-1 fee saved ($1.50/Mb) |
|---|---|---|
| No cache | 0 of 300 Mb | — |
| One cache | 120 Mb | $180 |
| Two caches (W2) | 192 Mb | $288 (+$108 for the second) |

- **The replay agrees.** W2 sent 2,396 replay packets to our own homes,
  against about 1,510 in the one-cache worlds: 1.59×, against 1.6 predicted.
- **Only homes both caches serve get the 0.64.** In W2 that is us, Burst
  Lanterns and bevo_baddies. Rapid Otters (west only) and spatulameow (east
  only) get 0.4.
- **Caveat:** fee savings assume the external traffic would otherwise cross
  our Tier-1 links. The Round 4 statements fit this:

  | World | Caches | Tier-1 traffic (Mb) | Tier-1 fee |
  |---|---|---|---|
  | W2 | two | 171 | $256 |
  | W1, W3, W4 | one each | 271–345 | $407–517 |

  Routing also differs by world, so this is consistent with the saving, not
  proof of it.
