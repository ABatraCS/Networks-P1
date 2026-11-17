# A4 findings

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Attribution: **Karmanyaah Malhotra**, line by line as requested. These notes
capture the findings and strategy questions from our discussion. Timestamps
are approximate **note-entry times in Central Time**, not reconstructed times
of individual chat messages. Numerical claims describe the local kit;
`rules.json` remains marked provisional, and the live website's frozen values
have not been verified. Proposed strategies below have not been implemented.

## 2026-11-09 ~23:30 CT — Route advertisements

- **Karmanyaah Malhotra:** Agreements enable inter-AS route exchange; our WASM policy decides which offered route to select (`rank`) and which neighbours hear about it (`announce`). The simulator computes those routes before the round. [API](../../docs/a4-api-guide.md)
- **Karmanyaah Malhotra:** Our current policy advertises our own destinations and customer-learned routes to peers/providers; transit customers hear all selected routes except Tier-1 routes, which the platform never exports. Here, a customer means another AS buying transit from us. [Policy](../../examples/a4_starter/src/policy.rs)
- **Karmanyaah Malhotra:** Peering with B does not automatically provide transit to B's peer C. The usual export policy does not pass peer-learned routes to another peer. [Policy](../../examples/a4_starter/src/policy.rs)
- **Karmanyaah Malhotra:** Our route preference is customer, peer, provider, then Tier-1; ties favour shorter AS paths. During the round, forwarding chooses among the selected neighbour's exits and reacts to internal failures. [Switch](../../examples/a4_switch/src/lib.rs)

## 2026-11-09 ~23:30 CT — Packet tags and scoring

- **Karmanyaah Malhotra:** Traffic classes are tagged in IP DSCP: Web=1, Video=2, Calls=3, Trading=4. Packets do not carry the routing policy's AS path or a peer/customer/provider relationship tag. [API](../../docs/a4-api-guide.md)
- **Karmanyaah Malhotra:** TinyVM can rewrite DSCP with `StoreField`. We can instead change our local class-to-queue mapping without altering the packet's class tag. [Packet fields](../../src/packet.rs), [queues](../../examples/a4_switch/src/queues.rs)
- **Karmanyaah Malhotra:** Home revenue and company delivery fractions use the source app's configured class and deadline, not the rewritten DSCP. Retagging Calls as Video does not turn a late Call into an on-time customer delivery. [Scoring](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Settlement meters use the packet's final DSCP and its deadline for all recorded border crossings. A Call delivered at 100 ms but retagged Video can be late for customer scoring yet on time in settlement readings. This is a local-kit accounting inconsistency; live-grader behaviour is unverified. [Meter](../../src/a4/meter.rs)

## 2026-11-09 ~23:30 CT — Packet generation and buffering

- **Karmanyaah Malhotra:** A timer callback can batch many injection actions. WASM execution consumes fuel and wall-clock runtime but does not itself advance simulation time; returned actions traverse the config pipe. Practice defaults are 10 microseconds of latency plus serialization at 1 Gb/s. [Dispatch](../../src/sim.rs), [pipe defaults](../../src/switch.rs)
- **Karmanyaah Malhotra:** A4 limits injection to 10,000 bytes/second per switch with a 10,000-byte burst bucket. Excess injections are dropped immediately, not deferred; our hellos and LSAs share this allowance. [Rules](../../rules.json), [dispatch](../../src/sim.rs)
- **Karmanyaah Malhotra:** A controller can hold a software backlog, but waiting does not accumulate more than 10 KB of injection credit. Base WASM memory is 128 MiB and a callback's encoded output is capped at 1 MiB. [Rules](../../rules.json)
- **Karmanyaah Malhotra:** Punt-and-reinject is not transparent buffering of customer traffic: there is no resume-original-packet action, and reinjection creates a controller-originated packet without the original customer's delivery history. Use egress queues to buffer original traffic. [Injection](../../src/wasm.rs), [actions](../../src/controller.rs)

## 2026-11-09 ~23:30 CT — Demand and prices

- **Karmanyaah Malhotra:** Web: 200 ms deadline, $1 per on-time home Mb, $200 Amazon contract per sector/round. Average unique generated demand allocated per AS is 33 Mbps: 6 company + 18 outbound inter-sector home + 9 external. [Rules](../../rules.json)
- **Karmanyaah Malhotra:** Video: 400 ms deadline, $1 per on-time home Mb, $600 Netflix contract per sector/round. Average unique generated demand allocated per AS is 84 Mbps: 21 company + 42 outbound inter-sector home + 21 external. [Rules](../../rules.json)
- **Karmanyaah Malhotra:** Calls: 80 ms deadline, $35 per on-time home Mb, $1,600 Zoom contract per sector/round. Demand is 1.5 Mbps company-to-home plus 1.5 Mbps home-to-company per AS. Trading: 30 ms, no home revenue, $800 Jane Street contract per sector/round, 1.4 Mbps originating per AS. These are real rates; practice scales rates to one tenth and rescales money. [Rules](../../rules.json)
- **Karmanyaah Malhotra:** Company Web/Video traffic goes to homes in the same sector; additional Web/Video traffic goes home-to-home across sectors and from external content to homes. Calls run both ways between Zoom and homes. Trading runs between Jane Street sites in different sectors. These generated demand totals count each packet once, not both endpoints or every transit hop. [Rules](../../rules.json)

## 2026-11-09 ~23:30 CT — Revenue incentives

- **Karmanyaah Malhotra:** Company contracts are fixed pools divided among the sector's four ASes in proportion to their on-time fractions squared: `contract * q_ours^2 / sum(q_i^2)`. Equal performance gives each 25%; if all fractions are zero, the local implementation also splits equally. [Scoring](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Home revenue is not a fixed pool: every additional on-time Mb can earn more. Delivering faster within the same deadline earns nothing extra; reducing loss or changing late delivery to on-time delivery does. [Scoring](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Calls are about 2.5% of unique generated traffic but about 40% of expected gross customer revenue under perfect delivery in a 10-second, 32-AS world. The corresponding gross pools are Web $17,920, Video $45,120, Calls $46,400, Trading $6,400, before fees and settlements. These are idealized expectations, not measured earnings; home-to-home traffic can pay both endpoints. [Rates and prices](../../rules.json)
- **Karmanyaah Malhotra:** Tier-1's propagation delay fitting Web/Video deadlines does not guarantee delivery under congestion. Our healthy full-ring candidate run delivered about 82% of Amazon and 61% of Netflix company traffic on time. Improving our Netflix fraction from 60% to 90% while the other three stay at 60% increases our $600 contract share from $150 to about $257. [Recorded run](../../examples/a4_switch/target/practice/full-tier1-healthy-candidate.json), [formula](../../src/a4/mod.rs)

## 2026-11-09 ~23:30 CT — Tier-1 costs and selective dropping

- **Karmanyaah Malhotra:** Tier-1 costs us **$1.50/Mb in both directions**. Incoming traffic is not free. The implementation charges actual transmitted bytes on the Tier-1 links, including controller-generated traffic. [Rules](../../rules.json), [fee calculation](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** For pure Web/Video from our homes to remote homes, one on-time Mb sent through our Tier-1 link earns $1 and costs $1.50: a marginal loss of $0.50 before any other applicable revenue. Dropping it before Tier-1 transmission avoids both revenue and fee. The stated A4 score has no separate minimum-home-delivery floor. [Rules](../../rules.json), [scoring](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** For traffic already received from Tier-1, the fee is sunk. Dropping it does not refund that fee; delivering it on time recovers the home revenue. Therefore incoming and outgoing traffic require different decisions even though both directions are charged. [Fee calculation](../../src/a4/mod.rs)
- **Karmanyaah Malhotra:** **Untested strategy:** selectively drop our outbound home-originated Web/Video only when it would use Tier-1. Do not generalize this to Calls, our company traffic, paid transit traffic, or traffic with usable peer routes: their home, company, or settlement value can justify carrying them. Validate the net utility in practice before enabling this policy.
- **Karmanyaah Malhotra:** **Untested competitive strategy:** R10 explicitly allows slowing competitors' company traffic into our homes, but this sacrifices our own home revenue. Any gain in company contract share must exceed that loss. This is distinct from exploiting the DSCP settlement inconsistency. [Rule book, R10](../../CS356-A4-Handout-2026-11-07.pdf)

## 2026-11-10 — Peering findings and follow-up work

Logged by Codex from the follow-up discussion with Karmanyaah Malhotra. The
measurements below are Codex's local experiments, not live-game results or
claims of an optimal strategy.

- **Codex — finding:** Broad free peering performed well in the tested scenarios, but this does not prove every individual agreement increases our utility. Evaluate each agreement by `change in home revenue + change in company revenue - change in Tier-1 fees + change in net settlements`, including congestion and failure effects.
- **Codex — finding:** A peer can be worse than Tier-1 if its service is poor; our usual policy prefers peer routes without measuring their delivery quality. Routing policy runs before the round and has no persistent state between calls. Our current switch detects internal failures, but does not detect border-link failures. A useful response must respect those interface limits. [API](../../docs/a4-api-guide.md), [current switch limits](../../examples/a4_switch/README.md)
- **Codex — finding:** Same-sector peers are also competitors for company contracts. Improving their delivery can reduce our contract share, even while saving Tier-1 fees and improving home delivery. Free peering has no settlement payment, but can still consume crossing capacity and buffers. The usual export policy does not automatically give a peer transit through our other peers.
- **Codex — finding:** A same-pass neighbour may be a useful peer but is not a reliable backup for our crossing: a pass failure cuts both crossings. Peering and backup service are separate decisions. [Handout](../../CS356-A4-Handout-2026-11-07.pdf)

### Local benchmarks from the discussion

Full ring, AS 1, current submission, seed 0, healthy 10-second runs, ordinary
zero-payment peerings and the local provisional numbers:

| Other ASes' configuration | Our 11 local peers | Our 11 local peers plus microwave and 8 far-side peers |
|---|---:|---:|
| Every AS runs our current switch and peers with all its local neighbours | $2,217.64 | $2,849.89 |
| Other ASes run the starter and accept our peerings, but make no other agreements | $3,344.93 | $3,746.73 |

- **Codex — evidence limits:** Only our AS owns the microwave in those columns, with a far-switch buffer upgrade. These are organized-versus-passive configurations, not models proving equally intelligent or irrational opponents' optimal choices. All four runs completed without stopped programs, policy failures, unsettled routes, or settlement failures. Statements, world files, logs and the experiment script were retained temporarily under `/tmp/p4-peering-estimates/` and `/tmp/p4-peering-estimates.py`; those temporary files may not persist. No exhaustive search, failure sweep, or live submission was performed.
- **Codex — interpretation:** Without microwave, our company revenue was about $799 against organized neighbours versus $1,982 against passive neighbours. In the latter run we received all $800 of Jane Street's contract because our sector competitors delivered none of its traffic on time. The advantage depends on relative performance and can disappear when competitors improve; the earlier two-peer $1,268.53 small-ring result is not a ceiling.

### TODOs, in order

- [ ] **Karmanyaah Malhotra — first: detect and respond to poorly performing peers.** Determine which observations can identify poor service: border meters, end-to-end on-time/late/lost readings after a round, and any valid in-round signals. Separate a peer's fault from our congestion, downstream problems, and traffic-mix changes; missing traffic alone is not proof of poor service. Define what we should do and when: change exit/queueing, use another permitted route if available, revise the next round's policy, or decline renewal. Test the utility impact, detection delay and recovery behavior, with current agreement and routing constraints.
- [ ] **Karmanyaah Malhotra — then: free peering versus charging above a traffic ratio.** Investigate whether ordinary peering should remain free or use paid peering when one side sends more than an agreed multiple of what it receives. Verify the template's exact measurement and charging semantics, then sweep ratios and excess-Mb prices. Compare both parties' utility, Tier-1 alternatives, traffic classes, congestion and company-contract effects; byte imbalance alone need not mean unequal benefit. Include scarce cross-ring connectivity and avoid charging multiple times for the same promised service. Record when either party would rationally decline or not renew. This remains an investigation, not a decision to charge every peer.

### TODOs: far-sector transit, microwave versus the cheaper route (added 2026-11-11)

Logged by Claude from the discussion with Karmanyaah Malhotra. We own no cross-ring link. The question is whether to buy
transit over another AS's microwave (dearer) or over the ring or an ordinary 22 ms cross-ring link (cheaper), given that
`rank` picks one neighbour per destination AS and so cannot send Trading and bulk Web/Video to different neighbours.
Every number below is back-of-envelope arithmetic from `rules.json` and the microwave map's latency model (10 s round,
propagation only, all agreements assumed). **None is simulated; each item is to replace an estimate with a measurement.**

Estimates to check:

- Trading is late on the ring only to the 12 ASes three or four sectors away (33-44 ms). Per round those 12 take about
  360 Mb of our home Web/Video (both ways) and about 12 Mb of Trading.
- Choosing the cheaper route gives up Trading to those 12 (43% of our Trading traffic): roughly $90-200 a round per world,
  depending on sector-mates' q. Break-even microwave premium: roughly $0.25-0.55/Mb.
- Far Trading destinations a provider's link makes on time, of 12: microwave leaving from our west IXP 8 (12 if the owner
  has transit on the far side); microwave from our east IXP, or one IXP further west, 4; ordinary link from our west IXP 4;
  ordinary link elsewhere 0.

To do:

- [ ] **Simulate both routes at the prices actually on offer.** Per world, AS utility with far-sector transit over the
  microwave owner versus over the ring or ordinary-link provider, at each offer's price, cap and refund terms. Report the
  bulk fee difference and the Trading contract difference separately.
- [ ] **Measure what far Trading is worth.** Jane Street q and contract share with and without the 12 far destinations
  on time, against sector-mates' q from the Round 1 and Round 2 statements, not against the starter.
- [ ] **Check the landing-point table per world.** For each installed cross-ring link on the saved world maps: owner,
  which hub it leaves from, and how many of our 12 far Trading destinations it brings under 30 ms. Confirm in the
  simulator, with queueing.
- [ ] **Test a per-destination split in `rank`.** With both agreements signed, send over the microwave only the ASes it
  brings under 30 ms and everything else over the cheaper route. Measure against all-microwave and all-cheap, and check
  the routes settle.
- [ ] **Compare whole bills, not per-Mb prices.** Count the Mb the transit template bills with each provider, including
  traffic to the provider's own homes and inbound traffic the far side chooses to send. Find out whether a peering and a
  transit agreement with the same AS can coexist, and which one meters what.
- [ ] **Load the microwave.** 50 Mb/s, shared with the owner and its other customers; our bulk to the three far sectors
  alone is about 18 Mb/s each way. Find the load at which Trading goes late or bulk drops.
- [ ] **Drop outbound Trading at a Tier-1 exit.** It is always late there (64 ms) and costs $1.50/Mb; the saving is at
  most about $21 a round. Measure, and confirm q does not fall (those packets already count as late).
- [ ] **Explain the free Trading we are missing.** The ring allows q up to 0.57 (16 of 28 destinations within 22 ms);
  Round 1 gave 0.09-0.20. Find from the replays whether the cause is missing agreements along the path, the far side's
  return route, or queueing.
- [ ] **Per-class settlement program (R18).** Meter readings are per class, so a custom program could price Trading and
  bulk separately on a microwave provider's link. Check that it is feasible and does not look like a sham deal (R33).
- [ ] **Optional: Trading-reach colour mode on the microwave map**, shading destinations by on time or late, ring versus link.

### TODOs: backup transit, to keep Calls on time through failures (added 2026-11-11)

Logged by Claude from the discussion with Karmanyaah Malhotra. Calls stay inside our sector, so once every sector-mate is
peered they fail only when a crossing does. Round 1: W1's crossing was down 1.6 s and Calls fell to 96%; W4 had no failures
and 100%. The Zoom contract ($1,600 per sector) is split by q², so keeping our Calls on time while others' crossings fail
is how we win contract share. Slowing rivals loses money: see [slowing-neighbours.md](slowing-neighbours.md). Backup was
worth +$203 per landslide in the practice world ([hardware-strategy.md](hardware-strategy.md); measurement below under
"Backup transit in a landslide").

We are in the **N pass in every world**, so our pass-mate (the other N-pass AS in our sector) can never be our backup.
Sellers must come from the S pass (from the saved world pages, `a4-notes/worlds/world-*.md`):

| World | Our AS | Pass-mate (never a backup) | Possible backup sellers (S pass) |
|---|---|---|---|
| W1 | 5 | 6 Bmobile | 7 Stray Lanterns, 8 network |
| W2 | 29 | 30 Anycast Badgers | 31 Burst Lanterns, 32 bevo_baddies |
| W3 | 13 | 14 Net_doesnt_work | 15 jknetwork, 16 Stray Otters |
| W4 | 13 | 14 Lucky Comets | 15 Anycast Owls, 16 boneless |

- [ ] **Offer to buy backup transit from one S-pass AS in each world.** Low fixed fee plus a per-Mb price, so we pay mostly
  when it is used ([findings.md](../../a4-notes/findings.md) recommendation). Check that a backup can coexist with our peering with the
  same AS.
- [ ] **Offer to sell backup transit to the S-pass pair.** We are their only good backup, as their pass-mate fails with
  them. It uses our ports and crossing for 1–2 s per event, which we have room for.
- [ ] **Swap backups.** Each N/S pair sells to the other. That makes for an easy deal with the same sector-mates we peer with.
- [ ] **Verify Calls during a landslide in simulation.** Run the full ring with our crossing down and a backup in place,
  and confirm our failover routes east-town Calls through the backup seller rather than the Tier-1 (the Tier-1 path,
  32 + 32 ms plus access links, misses the 80 ms target). Measure Zoom q with and without the backup.
- [ ] **Keep transit off the Tier-1 in failover.** When our crossing is down, drop customers' transit traffic instead of
  carrying it over our Tier-1 at $1.50/Mb.

## 2026-11-10 — Microwave value, transit vs peering, backup transit

Logged by Claude from the discussion with Karmanyaah Malhotra. Numbers come from local models and practice-world runs, not
the live game. Interactive version (private; ask Karmanyaah to share it): https://claude.ai/artifact/7aeasxNvKAFwkRHqbzhphK.
Model and tests: [microwave-map/](../../a4-notes/microwave-map/README.md).

### Latency: the microwave rarely decides on-time delivery

- **Claude — finding:** The slowest ring route between any two hubs is 44 ms (one-way propagation, all agreements assumed). Tier-1 (64 ms hub to hub) is never faster. Web (200 ms), Video (400 ms) and Calls (80 ms, own sector only) are on time on every ring route, so a cross-ring link does not change them.
- **Claude — finding:** Only Trading (30 ms, 2.8 of 182.8 Mb/s per AS) can be late. Trading sites attach directly to the **west** hub (`worlds/practice/full.toml`), so Trading runs west hub to west hub: 12 of its 28 destinations are over 30 ms on the ring. A microwave installed at the owner's west hub fixes all 12; at the east hub only 4. **If we buy a cross-ring link, install it at our west hub.**

### Dollars per AS per round

Round = 10 s of traffic at real rates (`duration_ms` in `worlds/practice/full.toml`; not in rules.json, assumed for graded rounds).

| | Contracts split evenly | We win all four contracts |
|---|---:|---:|
| Homes: Web / Video / Calls | $510 / $1,260 / $1,050 | same |
| Contracts: Web / Video / Calls / Trading | $50 / $150 / $400 / $200 | $200 / $600 / $1,600 / $800 |
| Gross | $3,620 | $6,020 |
| Tier-1 fee on Tier-1-only content | −$450 | −$450 |

- **Claude — finding:** The Tier-1-only content costs $450 in fees and earns $300, and we cannot stop it: it is an open-loop push (two `role = "external"` apps, no requests to block), and dropping it after it arrives keeps the fee and loses the $300.
- **Claude — finding:** Latency value of a link (Trading contract only, sector-mates without a link): microwave at west hub **+$204/round**, at east hub +$74; ordinary 22 ms link at west hub +$74, east hub $0. If we already win the whole Trading contract this is $0.

### Agreements: reach per agreement (routing model)

Model: usual rule, everyone else peers with all 11 neighbours, reach counted one direction, example AS = S1C. Of 180 Mb/s an AS sends, 150 can leave the Tier-1.

| Our agreements | Mb/s kept off the Tier-1 |
|---|---:|
| Peer with all 11 neighbours (11 agreements) | 90 |
| Buy transit from one sector-mate (1) | 90 |
| Buy transit from one AS on each side of our sector, e.g. S0A + S2A (2) | 114, the most possible without a cross-ring link |
| With a microwave: transit from S0A + S2A + one far-IXP AS (3) | 150 (+36 Mb/s ≈ +$540/round in Tier-1 fees) |

- **Claude — finding:** A peer gives only its own addresses; transit gives everything the provider reaches. The transit template bills the customer for **every byte between the two ASes, both directions**, including traffic they would swap free as peers. Routes prefer peers over providers, so peer wherever possible and use transit only for gaps.
- **Claude — finding:** At $0.50/Mb, 2 transit purchases cost about $420/round (~840 Mb billed); adding all 11 peerings cuts the billed part to ~240 Mb (~$120). The extra 11 agreements are worth about $300/round.
- **Claude — finding:** A non-owner who only peers with a microwave owner reaches just the owner; to use the link it must buy transit from the owner. This is in line with Codex's full-ring benchmark above (+$632 / +$402 for microwave plus 8 far peers).
- **Claude — recommendation (judgment, not computed):** Peer with sector-mates (they compete for contracts, so do not buy transit from them); buy or sell transit with adjacent-sector ASes. Buyers' ceiling is $1.50/Mb (Tier-1), roughly $0.25–0.50 to pay and $0.50–0.75 to ask. When selling, watch our crossing (100 Mb/s): customer traffic entering and leaving at the same IXP uses only that port. Seats with no team run the starter and never sign, so the "everyone peers" assumption overstates reach.

### Backup transit in a landslide (measured, practice world)

`worlds/practice/practice.toml`, AS 1 on `submission/switch.wasm` (which uses backup routes for failover; the starter does not),
`failures/landslide.toml` (AS 1 and AS 2 crossings down 3–7 s of 10 s), backup bought from AS 3 (other pass). Deterministic runs, AS 1 utility per round:

| AS 1's agreements | Calm | Landslide | + backup (free) | + repair crew | + both | Backup Mb |
|---|---:|---:|---:|---:|---:|---:|
| none | −$11 | −$168 | −$156 | −$77 | | 0 |
| peer with 3 sector-mates | $1,837 | $1,509 | $1,552 | $1,672 | | 41 |
| peer with all 11 neighbours | $4,015 | $3,212 | $3,439 | $3,618 | $3,726 | 81 |

- **Claude — finding:** The better peered we are, the more a landslide costs (−$803) and the more backup recovers (+$227, ~28% of the loss), mostly by avoiding Tier-1 failover fees ($1,257 → $886) while home on-time drops 93% → 87% (the seller's crossing is shared). At $1/Mb the 81 Mb costs $81, net +$146 per landslide. Carrying it free cost the seller ~$32.
- **Claude — finding:** A repair crew recovers more (+$406) and costs only credits; with both, +$514.
- **Claude — recommendation:** Value per round = (chance our pass fails that round) × gain; the rate is not published (R29: every pass equally often). Prefer a low fixed fee plus a per-Mb price so we pay mainly when it is used. Buy backup only from an AS in the **other** pass.
- **Claude — evidence limits:** One traffic draw; small practice ring whose other ASes have no agreements; a 4 s outage is long. Reproduce: copy `practice.toml` with `../../` replaced by the repo path, append `[[a4.agreement]]` rows (`kind = "backup"`, `a = 1`, `b = 3`, `settle_backup.wasm`, `terms = { fee = 0, price = 0 }`), run `competitive_net_sim run-a4 <world> --program submission/switch.wasm --as 1 --failures worlds/practice/failures/landslide.toml --json out.json`; `price = 1` shows carried Mb in `paid_to`; for the repair crew set AS 1's `up_ms` to 5000.
