# Hardware, joint bids, specializations and peering

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Written 2026-11-11 ~19:30 CT, 30 minutes before Auction 1 closes (20:00, extended by late bids up to ~20:19).
Builds on [findings.md](../../a4-notes/findings.md) (microwave, transit, backup) and [microwave-map/](../../a4-notes/microwave-map/README.md).
Rules: the rule book (R7, R14, R19, R32, R33), the hardware handout and the website guide. Website actions stay manual (R34).

Every dollar figure below is **our AS's utility per 10 s round**, measured on the local full ring (`worlds/practice/full.toml`,
32 ASes, seed 0, one traffic draw), AS 1 (sector 0, N pass) running `submission/switch.wasm` (built 2026-11-10 19:32, which
includes the uncommitted home-Tier-1 filter), every other AS on the starter. "Mesh" means every AS peers with all 11 of its
neighbours, which is what we expect organized teams to do. Script and raw output: [hardware-sims/](hardware-sims/).
These are local measurements, not the live game; see [Evidence limits](#evidence-limits).

## Bottom line

1. **Peer with everyone you can.** Every peering we dropped cost us money; dropping a sector-mate cost about $600 a round.
   Your working assumption holds (section 7).
2. **The cross-ring link is the only hardware with a large, steady payoff:** +$569/round for a microwave at our west hub
   with 8 far peers, +$605 with transit from just **one** far AS and no far peers, +$719 with both. The ordinary link gets about 80% of that (+$456). It is worth nothing until
   an AS at the far IXP signs with us, so only bid where at least one far-IXP team or AI seat will sell us transit.
3. **Repair crew is cheap insurance:** +$210 to +$350 each time a failure hits us. Bid in every world at a modest price.
4. **Second cable, buffer and program memory are near worthless for a plain peering AS** (+$1, +$5 to $13, nothing).
   **For a big transit provider, cable (+$16 to +$107) and buffers (+$24 to +$61) pay** (section 8). Memory never does.
5. **Saving credits from Auction 1 to Auction 2 costs nothing in credits** (100 + 100 = the 200 cap), only two rounds of use.
   **Credits left after Auction 2 are almost all lost.** So save in a world only when nothing on sale tonight is worth it there.

## 1. What a credit is worth: the timeline

Credits are per world, buy only hardware, and are worth nothing at the end (R14). Per world:

| Date | Event | Credits | Hardware bought here works for |
|---|---|---|---|
| Mon Nov 9 | game opens | 100 | |
| Wed Nov 11 20:00 | Auction 1 closes | spend s1 ≤ 100 | Rounds 2-9: **8 rounds** (install before Thu 10:00) |
| Mon Nov 16 | +100, cap 200 | 200 − s1 (never capped) | |
| Wed Nov 18 20:00 | Auction 2 closes | spend s2 | Rounds 4-9: **6 rounds** |
| Mon Nov 23, Nov 30 | +100 each, cap 200 | **200, whatever is left after A2** | |
| Thu Dec 3 20:00 | Auction 3 closes | spend ≤ 200 | Rounds 7-9: **3 rounds** |
| Mon Dec 7 | +100 | worthless except for buying from teams | |

Consequences:

- **Auctions 1 and 2 share one 200-credit pool.** Anything not spent tonight is still there at Auction 2.
- **Anything not spent at Auction 2 is wiped by the cap**, because two Mondays refill us to 200 before Auction 3 either way.
  The only ways to use leftovers between A2 and A3 are buying hardware from another team (R32) or, if A3's lots are
  posted before Monday's credits land, holding them in bids (held credits do not count toward the cap). Do not plan on that.
- **Auction 3 credits are plentiful for everyone** (200 each) but buy only 3 rounds, so expect high credit prices there.
- An item worth V dollars a round is worth 8V bought tonight, 6V at Auction 2 and 3V at Auction 3.
- A single team can bid at most 100 cr tonight (its whole balance). **Joint bids are not allowed in Auction 1** (announced on Ed),
  so 100 cr is the ceiling on every lot tonight. From Auction 2, a joint bid can go above one team's balance (up to 200 cr each).

### Dollars to score

Score = 100 × (utility − floor) / (par − floor) per world and round (R12). If the reference program behaves like our starter
and the reference agreements look like full peering, floor ≈ $50 and par ≈ $2,220 (measured locally:
everyone on the starter, with and without the mesh). Then **$100/round ≈ 4.5 score points per world-round**, and the
microwave's +$569 is about +26 points per round, or about +200 points per world over 8 rounds, before the clamp at 200.
The reference agreements have not been published, so treat this as a scale, not a prediction.

## 2. Measured value of each Auction 1 item

Full ring, AS 1, mesh unless stated. "Gain" is against the same run without the item.

| Item (reserve, units/world) | Scenario | Utility | Gain per round |
|---|---|---:|---:|
| none | mesh, healthy | $2,373 | (baseline) |
| Second cable (10 cr, 4) | healthy | $2,374 | **+$1** |
| Second cable | we also sell transit to AS 5 and AS 29 | $2,450 vs $2,449 | **+$1** |
| Buffer upgrade (5 cr, 4) | west hub / east hub | $2,382 / $2,378 | **+$9 / +$5** |
| Buffer upgrade, both hubs | selling transit to 2 ASes | $2,462 vs $2,449 | +$13 |
| Buffer upgrade, west hub | microwave + transit from 1 far AS | $2,986 vs $2,978 | +$8 |
| Buffer upgrade, far switch of the microwave | same | $2,982 vs $2,978 | +$4 |
| Buffer upgrade, both hubs | landslide in our pass | $1,747 vs $1,734 | +$13 |
| Buffer upgrade, both hubs | Tier-1 only, no agreements | $374 vs $374 | $0 |
| Microwave (25 cr, 1) | west hub, peer with the 8 far-IXP ASes | $2,942 | **+$569** |
| Microwave | east hub (to IXP 5), peer with its 8 far ASes (17-24) | $2,821 | +$448 |
| Microwave | west hub, **transit from far AS 17 only** ($0.50/Mb, paid $189), no far peerings | $2,978 | **+$605** |
| Ordinary link | west hub, transit from far AS 17 only (paid $191) | $2,798 | +$425 |
| Ordinary link (20 cr, 1) | west hub, same peers | $2,829 | **+$456** |
| Microwave | + buy transit from far AS 17 at $0.50/Mb (paid $78) | $3,092 | **+$719** |
| Microwave | + sell transit to far AS 17 at $0.50/Mb (received $180) | $3,059 | +$686 |
| Repair crew (8 cr, 4) | landslide in our pass, 3-7 s (−$639) | $2,083 vs $1,734 | **+$349 per event** |
| Repair crew | our crossing alone fails (−$647) | $2,056 vs $1,726 | +$330 per event |
| Repair crew | our IXP-0 port fails (−$449) | $2,134 vs $1,924 | +$210 per event |
| Backup transit from AS 3 (other pass), free | landslide | $1,937 vs $1,734 | +$203 per event |
| Repair crew + backup | landslide | $2,180 vs $1,734 | +$446 per event |
| Repair crew | landslide, Tier-1 only (no agreements) | $306 vs $210 | +$96 per event |
| Private interconnect (3 cr, 4) | not simulated: IXP ports are 200 Mb/s and nothing we ran filled one | | ~$0 now |
| Program memory (3 cr, 4) | must pass the dry run at 128 MiB anyway | | $0 |

Why the cheap capacity items do nothing: our crossing (100 Mb/s) and IXP ports (200 Mb/s) never filled in any healthy run,
even when we sold transit to two neighbours. Capacity matters only where it is the bottleneck, and here the bottlenecks
are the 40 Mb/s Tier-1 links and the 30 ms Trading target. A second cable also fails with the crossing, so it adds
nothing during a landslide.

### Repair crew: value depends on how often we are hit

The rate of failures is not published (R29: every sector and pass equally often). Expected value per round =
P(a failure hits our AS that round) × ~$300. If our AS is hit once every 4 rounds, that is ~$75/round, ~$600 over the
season; once every 8 rounds, ~$300. **Check Round 1's failure list on the website (by hand)** to estimate the rate: count
the events per round across the world and divide by 32 ASes. The crew gains more the better peered we are
(+$349 meshed vs +$96 Tier-1 only), because a failure costs more when there is more to lose.

## 3. Each item: pros and cons within the rules

**Link across the ring (microwave or ordinary)**
- Pros: the only item with a large every-round payoff. Raises Trading q (0.29 → 0.58, or 0.72 with transit from a far AS),
  cuts Tier-1 fees ($925 → $735 or $641), and adds 8 possible partners. It never fails in the failure schedule.
  It makes us a natural transit seller to the far side.
- Cons: one unit per world, so expect a bidding war; tonight a single team is capped at 100 cr. It is worth $0 until far-IXP
  ASes sign, and agreements start only at the next cutoff (R19); AI seats act 8:00-9:00 CT each morning, so an AI seat at the far IXP can sign an offer sent tonight before the Round 2 cutoff (Thu 10:00): send them offers tonight. Seats with no team never sign.
  Our link to a far AS fails when that AS's port fails. It helps the far side too: +$40 each for peers, +$642 for the AS
  that buys transit from us.
- Microwave vs ordinary: +$569 vs +$456 at the west hub. Install either at the **west hub**, where Trading enters
  (east hub: +$448). If the microwave goes above what we can pay, the ordinary link at its 20 cr reserve keeps most of the value.

**Repair crew**
- Pros: cheap (8 cr reserve, 4 units per world); halves every outage of our crossing, second cable and IXP ports for the rest of
  the game; needs no partner and no agreement; stacks with backup transit.
- Cons: pays only when a failure hits us; worth less if we are poorly peered; a second crew adds nothing.

**Backup transit (an agreement, not hardware)**
- Pros: no credits; +$203 per landslide; buy it only from an AS in the *other* pass.
- Cons: fees every round whether or not a failure happens; the seller's crossing is shared, so on-time delivery drops.
  Prefer a low fixed fee plus a per-Mb price.

**Second cable** — Pros: doubles crossing capacity. Cons: our crossing never filled; it fails with the crossing.
Becomes worth it only if we sell enough transit to fill the crossing (watch crossing utilization in the replay first).

**Buffer** — Pros: cheap; +$5 to $13. Cons: small. Best use: the far switch of a cross-ring link, whose 200 Mb/s port feeds
a 50 Mb/s microwave, where queues can build (not measured).

**Private interconnect** — Pros: +200 Mb/s to one neighbour; cheap (3 cr). Cons: needs the neighbour's consent before installation;
it fails with that IXP port; we never saw an IXP port fill. Revisit if a replay shows one IXP link running full.

**Program memory** — Cons: the program must pass its dry run at 128 MiB anyway, so extra memory is only headroom. Skip.

## 4. Joint bids

**Not allowed in Auction 1, per Ed.** Everything below applies from Auction 2 (Nov 18) on.

Mechanics (hardware handout, Section 3): the lead places the whole bid and names partners and shares in whole credits. The lead's
credits hold the full bid until each partner confirms on the website; an unconfirmed share stays on the lead. The lead installs
the item on its own AS. If outbid, everyone gets their share back. Hardware may change hands only for credits, never for
dollars or through an agreement (R32).

| | Pros | Cons |
|---|---|---|
| Raising the ceiling | Two teams can bid up to 200 cr tonight; nobody bidding alone can follow above 100 | The lead must have the whole bid free until partners confirm; a partner who never confirms leaves us paying their share |
| Lining up the far side | The best partner is a far-IXP AS: it must sign with us anyway for the link to carry anything. Selling us transit gained AS 17 ~$226/round; buying transit from us gained it ~$640 | Chat binds no one (R15); the partner may refuse the agreement later. The link still reaches 7 other far-IXP ASes, so it is not stranded |
| Splitting cost | Each side pays only its share | Only the lead owns and installs; the partner's benefit depends entirely on continuing agreements with us |
| Rivals | We can partner with a team that is not a sector rival: the far side is never in our sector | A sector-mate as partner gains less (our microwave costs each sector-mate ~$85/round) and has reason to defect |
| Private interconnect | A joint one is split in the ratio each paid if either complains | Small value here; needs consent anyway |

What a joint bid should **not** be: credits for a promise of below-cost transit, or a "discount" written into a settlement program.
R33 flags agreements whose payments are far from the metered traffic's value, and hardware may not be paid for through an
agreement. Keep the agreement priced at ordinary terms (e.g. transit at $0.25-0.75/Mb) and the cost split in credits.

**Who to partner with, per item:** cross-ring link: one or two far-IXP teams (`Xi+4` from our west hub's IXP). Repair crew,
second cable, buffer: no partner; they help only the owner. Private interconnect: the neighbour on the other end.

## 5. Approaches (specializations) and their pros and cons

These are not exclusive. Pick per world, from the seat (section 6).

**A. Cross-ring gateway.** Win a cross-ring link (jointly from Auction 2 if needed), peer with the 8 far-IXP ASes, buy transit from one,
sell transit to another. Measured +$569 to +$719/round.
- Pros: the largest measured gain; scarce (1 microwave and 1 ordinary per world), so there is little competition once we hold it;
  can sell transit across it for settlement income.
- Cons: uses most of the 200-credit A1+A2 pool; needs far-side partners who actually sign; helps those partners too.

**B. Reliability / contract quality.** Repair crew, backup transit from the other pass, our switch's failover and queues.
Protects home revenue and contract q in failures (+$446 per landslide with both).
- Pros: cheap; no partner; Zoom ($1,600) and Calls home revenue ($35/Mb) are where the money is, and both drop in failures
  (Zoom q 1.00 → 0.85 in a landslide).
- Cons: pays only on failure rounds; frequency unknown until we read Round 1's failure list.

**C. Peering hub, low capital.** Peer with all 11 neighbours, buy no big hardware, spend credits only on the crew.
- Pros: peering alone is worth ~$2,550/round to us (no peering: −$179; full mesh: $2,373); it is free and reversible at renewal.
- Cons: credits not spent by Auction 2 are lost, so "saving" is not a strategy past Auction 2. Others' cross-ring links still
  reshape traffic around us.

**D. Transit seller near home.** Sell transit to adjacent-sector ASes.
- Pros: settlement income (+$75/round from two buyers at $0.50/Mb); our crossing had spare capacity.
- Cons: in a meshed world the buyers gain nothing (they already reach those destinations through peers), so rational buyers decline
  or do not renew. Only sells where a buyer lacks peers (its neighbours are AI or empty seats) or across a cross-ring link.

**E. Backup seller.** Sell backup transit to the pair in the other pass.
- Pros: we are their only good backup (their pass-mate fails with them); carrying it is cheap (~$32 per landslide earlier).
- Cons: small income; carrying it uses our crossing during their outage.

**F. Spoiler / denial.** Buy the cross-ring link mainly so a sector-mate cannot.
- A sector-mate's microwave costs us about $85/round; ours earns +$569. Denial is a side benefit of A, not a reason by itself.
  Refusing to peer with a sector-mate as denial is a loss (section 7).

**G. Trading specialist.** Chase the $800 Jane Street contract with the cross-ring link and Trading-first queues.
- Measured: q 0.29 → 0.72 with microwave plus far transit. It is part of A, not a separate path: Trading is 1.4 Mb/s per AS,
  so no other lever moves it.

## 6. Per world: bid, save, or partner?

Seats differ per world (R2): different neighbours, sector, pass, and AI or empty seats. For each world, a person looks at the map
(R34) and answers:

| Question | If yes | If no |
|---|---|---|
| Will at least one far-IXP AS (team or AI) sell us transit, or several peer, before Thu 10:00? One transit seller alone gave +$605 | Bid on the microwave, else the ordinary link (no joint bids tonight; from Auction 2, look for a joint bid with one of them) | Do not bid on a cross-ring link in this world |
| Is the microwave already above ~100 cr with no partner willing? | Fall back to the ordinary link at its reserve | |
| Repair crew still near its reserve? | Bid. Where a cross-ring link is in play, cap the crew near 10-15 cr: every credit on it lowers the most we can bid alone on the link (100 cr tonight). Elsewhere ~30 cr or more | |
| Any credits left after those? | **Save them for Auction 2** (no loss); do not buy cable, buffer or memory just to spend | |

**When saving is right in a world:** no far-IXP partner will sign, so nothing on sale tonight is worth much; or prices are above value.
The cost is only two rounds (R2-R3) of whatever we would have bought, and we arrive at Auction 2 with 200 cr against rivals who
spent. A2's lots are posted Mon Nov 16; link-capacity and faster-port upgrades were not in A1 and may appear.

**When saving is wrong:** a world where a cross-ring link is winnable and useful. Two rounds of it are worth ~$1,100, and the
single unit may not be on sale again. And never carry credits past Auction 2.

## 7. Peer with everyone, or only some?

Measured: every other AS peers with all its neighbours; AS 1 peers with a subset. The other ASes run the starter.

| AS 1 peers with | AS 1 utility | Change vs all 11 | AS 2 / 3 / 4 utility |
|---|---:|---:|---|
| all 11 (mesh) | $2,373 | | $2,276 / 2,277 / 2,261 |
| all but sector-mate AS 2 | $1,762 | **−$611** | $1,666 / 2,388 / 2,376 |
| all but AS 3 / AS 4 | $1,784 / $1,776 | −$589 / −$597 | |
| all but one adjacent-sector AS (each of 8 tried) | $2,242 to $2,249 | **−$124 to −$131** | ~unchanged |
| all but the west-side sector (4 ASes) | $1,880 | −$493 | |
| all but the east-side sector (4 ASes) | $1,876 | −$497 | |
| only the 3 sector-mates | $1,496 | −$877 | |
| all but the 3 sector-mates | $597 | −$1,776 | |
| nobody | −$179 | −$2,552 | $1,953 / 1,949 / 1,931 |

What it shows:

- **Every peering pays.** The losses add up almost exactly (4 adjacent ASes × ~$125 ≈ $497), so each one stands on its own.
- **Sector-mates matter most (~$600 each), even though they are contract rivals.** Three quarters of Zoom's traffic to our homes enters
  through sector-mates; without the peering it goes over the Tier-1 and misses the 80 ms Calls target. Dropping AS 2 cost us $272 in
  Calls home revenue and $111 of the Zoom contract.
- **Denial does not pay.** Refusing AS 2 costs AS 2 $610 but costs us $611 too, and the other two sector-mates gain ~$110 each. We
  end up worse off against everyone in the sector.
- **Adjacent-sector peerings (~$125 each)** save Tier-1 fees and carry our homes' inter-sector traffic.

When to be selective anyway (none measured here):

- A peer that drops or delays our traffic (the open TODO in [findings.md](../../a4-notes/findings.md)): its service can be worse than the Tier-1. Decline renewal.
- Strongly asymmetric traffic: paid peering, where the side sending more than an agreed multiple pays for the excess, can earn more than free peering.
  This needs measured byte ratios from Round 1's meters.
- Seats with no team never sign, and AI seats deal only through offers; send offers anyway, they cost nothing.
- Transit is different: buy it from adjacent-sector ASes, not from sector-mates (findings.md), and only for reach peering does not give.

## 8. If we are a big transit provider

AS 1 sells transit to all 11 neighbours at $0.50/Mb (the transit template bills every Mb between us, both directions).
Two worlds: **solo**, where the customers have no other agreements, and **mesh**, where every other AS peers with its neighbours
(AS 1's 11 links are transit instead of peering).

| Scenario | Solo: our utility | Gain | Mesh: our utility | Gain |
|---|---:|---:|---:|---:|
| Transit to all 11 (transit income) | $7,397 ($5,037) | | $3,386 ($1,018) | (+$1,013 over peering with all 11) |
| + second cable | $7,504 | **+$107** | $3,402 | +$16 |
| + buffer on both hubs | $7,458 | **+$61** | $3,410 | +$24 |
| + cable + both buffers | $7,522 | **+$125** | $3,414 | +$28 |
| Landslide in our pass | $6,344 | −$1,053 | $2,435 | −$951 |
| Landslide + repair crew | $6,895 | **+$551 per event** | $2,941 | **+$506 per event** |
| + microwave, 8 far peers (solo) | $8,293 | **+$896** | | |
| + microwave + cable + buffers incl. the far switch (solo) | $8,586 | +$293 over microwave alone | | |

Do the customers come out ahead? (They must, or they will not sign or renew.)

- **Solo:** each customer gains $1,330-1,580/round net after paying us $430-530. Easy sale, but only while they have no peers of their own.
- **Mesh:** the 8 adjacent-sector customers gain about **+$80 each, net of ~$100 paid** (they reach the sector on our other side through us).
  The 3 sector-mates **lose $76 each**: transit replaced the free peering they had. So in a meshed world: **peer with sector-mates,
  sell transit to the 8 adjacent-sector ASes.** That is about +$785/round for us over plain peering.

What changes for hardware:

- **Second cable becomes worth buying** (+$16 to +$107/round at a 10 cr reserve): our crossing is the path between our two sides' customers.
- **Buffers become worth buying** (+$24 to +$61, both hubs; 5 cr each, limit one per team per lot, so one hub per world from Auction 1).
- **Repair crew is worth ~60% more** (+$506 to +$551 per landslide): an outage now also drops customer traffic we are paid for.
- **Microwave is worth more** (+$896 solo) because we resell far-side reach to 11 customers.
- **Memory is still $0.**

Risks of the strategy (R23: announcing is a promise to carry): customers' traffic fills our crossing and Tier-1-free paths, a failure in our pass
hits our customers too (they may ask for a refund clause, R17), and in a meshed world sector-mates have no reason to buy.
Customers' ceiling is the Tier-1's $1.50/Mb, but in a mesh their real alternative is their own peers, so price on the reach we add, not on the Tier-1.
Not measured: prices other than $0.50, and customers that run better switches than the starter.

## Evidence limits

- One traffic draw (seed 0), 10 s rounds, the provisional local `rules.json` numbers, and every other AS on the starter. Real teams will run
  better switches, and their peering choices change what each of ours is worth.
- Failures were modelled one at a time, 4 s long, with the crew modelled as ending them 2 s earlier; real schedules and outage lengths differ.
- `submission/switch.wasm` includes the uncommitted, untested home-Tier-1 filter; it lifts the Tier-1-only baseline ($374 vs ~$1 for the starter)
  but should affect the differences above little, since peered traffic does not use the Tier-1.
- The floor and par estimates assume the reference program and agreements look like our starter with full peering; they are unpublished.
- The private interconnect was not simulated; its value follows from no IXP port filling in any run.

Reproduce: `python3 -I a4-notes/hardware-sims/hw.py OUTDIR [scenario ...]` (scenario names in `scenarios()`; ~30 s each, 3 in parallel).
