# Auction 2 dollar analysis — November 18, 2026

Analysis requested by the team; no bids, partners, terms, program changes, or
installations decided. The Hardware dashboard exposes these calculations and
lets the team change the shared-service price, partner count, and horizon.

Sources: all four `runs/statement-wN-r3.json`, `readings-wN-r3.csv`,
`replay-wN-r3.simlog`; local `rules.json` (`provisional: false`);
`docs/a4-auction-2-items.md`, `tools/try-hardware.py`, and current
`examples/a4_switch/src/tier1.rs`. Auction state: approved read API,
**2026-11-18T17:46:13Z (11:46:13 AM Central)**. Check bids on the website by
hand before acting. Auction 2 closes November 18 at 8 PM Central, subject to
per-lot extensions. That API snapshot reports Round 4 cutoff as
**November 19 at 10 PM Central**, later than the original handout's 10 AM.

All dollars below are incremental per-round amounts or explicitly identified
exposures/ceilings. These are calculations using historical observations, **not
counterfactual simulator runs**, guaranteed returns, or score predictions.
Six repeats would multiply by six for R4–R9; actual failures, partners, demand,
and competitors will change. Credits are separate and are not subtracted from
utility. Existing installed second cables are part of the R3 baseline.

## Pass 1: direct effects, all six items

| Item / meaning of number | W1 | W2 | W3 | W4 |
|---|---:|---:|---:|---:|
| Content cache: modeled fees saved minus east-town outage exposure | $161.61–179.57 | $179.42 | $179.52 | $179.52 |
| Shared cache: owner's own benefit before payments and extra service load | $161.61–179.57 | $179.42 | $179.52 | $179.52 |
| Microwave: conditional Web/Video gain, best hub, all eight far ASes peer | $213.36 east | $51.64 west | $235.20 east | $230.60 west |
| Ordinary link: same Web/Video assumption | $213.36 east | $51.64 west | $235.20 east | $230.60 west |
| Repair crew: own-home drop value during recoverable half-outage, **not measured gain** | $94.80 exposed | $0 exposed | $0 exposed | $0 exposed |
| Low-latency access: **loose home late-income ceiling**, not predicted benefit | $0–32.90 | $0–3.60 | $0–265.30 | $0–265.30 |

**Cache arithmetic.** External Web/Video entering our AS was 299.28, 299.04,
299.20, 299.20 billed Mb respectively. A first cache diverts 40%, saving
`external Mb × 0.4 × $1.50`. This is approximately $180, **not 40% of the
whole Tier-1 bill** ($731.89, $582.88, $808.76, $745.38). Our switch drops
outbound Web/Video/Trading when the selected exit is Tier-1. Incoming external
content has already incurred its fee and is not cost-dropped; installing a
cache does not require disabling the outbound drop rule.

The supplied cache transformation originates content at our west access switch,
including content for east homes. W1's own crossing was down 3.2–6.2 s;
without a working backup, the modeled east-home revenue exposed is
`299.28 × 0.4 × 0.5 × 3/10 × $1 = $17.96`. The range subtracts zero to this
amount from fee savings. It assumes uniform demand, retained baseline delivery,
and no other new loss; it is not a formal total-utility bound. Backup payments,
new cache congestion, and improved delivery of other traffic are separate.
W2–W4 had no observed own-link failures in these R3 replays.
The helper has no installation-IXP parameter: its west-access source is a kit
representation, not proof that west shared-cache installation performs better
than east in the game. Compare eligible partners separately from that model.

**Cross-ring arithmetic.** For each possible hub, identify the eight ASes at its
opposite IXP. Conditional benefit is observed own-home Web/Video cost drops to
those ASes recovered at $1/Mb, plus observed incoming home-to-home Tier-1 bytes
from them moved to the new link at $1.50/Mb saved. Assume all eight sign peering,
our new routes win, incoming revenue is retained, and recovered packets arrive
on time. No missing/unseen incoming demand, company gains, or upstream-bill
savings are included. With no far agreement, both links have $0 direct benefit.
A slower ordinary link can support this Web/Video scenario, but has different
Trading possibilities and twice the capacity. Neither item by itself induces
new peering or route selection.

**Crew.** Only W1 had an own failure. A crew would move restoration from 6.2 s
to 4.7 s. The $94.80 is the home price of locally dropped own-home traffic in
that interval, including traffic the crew might not rescue. It does not establish
causality or count remote losses, changed fees, or company-share gains. A working
backup reduces the crew's incremental benefit. A second crew adds nothing.
Zero R3 exposure in another world says nothing about its next-round failures.

**Low latency.** The meters show late traffic but not how much lies within
4 ms of its deadline. The displayed ceiling sums each class's metered late Mb
at home prices, capped by that class's missing home income. This deliberately
loose ceiling includes unrelated transit in meters, excludes no proven subset,
and is not a measurement of rescuable packets. Drops cannot be cured merely by
removing propagation delay. Trading endpoints attach to hubs, so this item
provides **zero direct company-to-company Trading delay reduction**. Web/Video
and Zoom sites are on access switches in the kit, so their traffic can benefit;
two affected access traversals can save 8 ms.

## Pass 2: advanced opportunities, all six items

| Scenario, with assumptions below | W1 | W2 | W3 | W4 |
|---|---:|---:|---:|---:|
| Second private cache, marginal gain (24% of original external content) | $96.97–107.74 | $107.65 | $107.71 | $107.71 |
| Shared cache: own modeled benefit + three partners paying $0.90/Mb for 120 Mb each | $485.61–503.57 | $503.42 | $503.52 | $503.52 |
| Microwave at **west hub**: additional Jane Street income ceiling, rivals fixed | $302.26 | $180.59 | $277.38 | $224.89 |
| Ordinary at **west hub**: additional Jane Street income ceiling, rivals fixed | $181.45 | $99.39 | $180.56 | $145.03 |
| Crew: gross backup-service income per 1 Mb/s sold during a 1.5 s recovered interval at $0.90/Mb | $1.35 | $1.35 | $1.35 | $1.35 |
| Low latency: Zoom q→1 headroom with rivals fixed, **not upgrade value** | $24.93 | unknown* | $222.22 | $222.99 |

*W2's statement reports Zoom q=1.005510 and on-time Calls above offered Calls.
The source discrepancy is retained; the dashboard does not silently clip it
and manufacture a q-based estimate.

### Private cache

The second cache captures 40% of the remaining 60%, not another 40% of the
original. Unit n diverts `0.4 × 0.6^(n−1)` of initial external demand. First two
units cover 64%, first three 78.4%. Private caches cannot automatically serve
neighbours. Their additional opportunities are reduced Tier-1 congestion and
possibly better delivery of other inbound traffic; those effects are unpriced.
Shared/private caches overlap, so independently calculated benefits cannot be
added. W1's second cable increases capacity but does not cure the cache's shared
crossing-failure dependency.

### Shared cache and 90¢ service

Published external demand is 30 Mb/s per AS. A 40% cache serves 12 Mb/s,
about 120 Mb per 10-second round. At $0.90/Mb the owner receives **$108 per
partner**, or **$324 for three**; the partner avoids about $180 of Tier-1
fees and retains about **$72 net savings**, if delivery/home revenue is unchanged.
These are expected-volume scenarios, not observed partner traffic. The owner
must account for the additional 36 Mb/s of cache output, crossing/IXP loads,
partner failures, signed payment caps, and any refunds or lost own revenue.

Eligibility is fixed by the joint-bid file: owner plus up to three partners
at the installation IXP. Ordinary transit customers who did not join the bid
are not automatically served. The dashboard lists candidates at each of our
two IXPs. Eligible location does not establish willingness to sign.

The remaining 60% external content still arrives through each customer's
Tier-1. Our policy cannot simply export a Tier-1 default, so do not charge
$0.90 on all 300 Mb in this model. If one imagined a full-content wholesale
service anyway, its gross margin would be `300×0.90 − 180×1.50 = $0` before
other costs, rather than the $108 cache-only margin. That full-content service
is not established as implementable by the kit.

The meter provides party, direction, class, epoch and outcomes, **not cache
source identity**. An arbitrary `$0.90 × all Web/Video bytes` settlement would
also bill ordinary traffic. The deal needs a reviewed service-accounting rule
(e.g. an agreed, traffic-grounded allowance/baseline), and its cap must accommodate
payments. Duplicate transit/joint-bid files can charge the same bytes twice.
No settlement file has been created or approved here. Jointly won hardware
stays installed for the rest of the season and cannot itself be sold for dollars
or traded away; “selling cache” here means selling the service.

### Microwave and ordinary links

A west-hub microwave has nominal propagation below 30 ms to all eight far
company sites; an ordinary link does so to four. This uses the item's latency,
1 ms far IXP link, 0.1 ms at each Trading app link observed in the replay,
and a 10 ms remote crossing for the other sector. Own east-hub installation
adds our 10 ms crossing, reducing nominal qualifying sites to four/zero.
Queueing, serialization, return routing, and existing timely routes matter.

The company ceilings add at most 8/28 or 4/28 to our observed Jane Street q,
capped at 1, and recompute `800 × q² / (q² + inferred rival q²)`. They assume
all that fraction becomes **newly** timely in both directions. Some already is,
particularly W2, so these are generous ceilings. Do not add west-hub Trading
ceilings to east-hub Web/Video numbers as though one installation achieves both.

Selling far-side transit provides another business model. At the published
home traffic rates, traffic between one local customer and eight far ASes is
approximately 240 Mb per 10-second round (120 each way). At $0.90/Mb that is
**$216/customer gross**, before caps, upstream payments and displacement.
With our comparable 12 Mb/s in each direction, three customers bring a
microwave to 48/50 Mb/s each way before Trading/control; seven bring ordinary
to 96/100 Mb/s. These are near-capacity illustrations, not safe service promises.
Choose customers whose policies can use the routes, check both directions,
and account for added IXP/crossing queues. The cross-ring cable itself never
fails, but a remote customer's IXP port can.

W2 already paid **$274.108** to AS14/AS19 in R3. A direct free far-side deal
might avoid part of that existing bill in addition to the table's Web/Video
opportunity. The full amount is only an upper pool: neither a new link nor
peering with eight ASes necessarily replaces every paid path. Current local
policy intentionally prevents resale of routes bought from those providers;
a new owned/free link is a different scenario. No routing policy was changed.

### Repair crew

Besides local home delivery, value can come from retained company share,
less purchased backup, fewer refunds on sold backup, and additional backup
service during recovered time. At the user's example price, every 1 Mb/s
carried for 1.5 extra seconds yields $1.35 gross; 10 Mb/s yields $13.50,
provided another AS actually needs backup then and the agreement meters it.
Avoid adding both a recovered packet's hypothetical old backup fee and its
old Tier-1 fee. A crew does not repair another AS's failed IXP port. A repair
crew plus cache can reduce the W1 east-home cache penalty; those benefits overlap.

### Low-latency access

The clearest advanced opportunity is rescuing marginal Calls and increasing
our Zoom contract share. The q→1 numbers above show the maximum remaining
company headroom under fixed competitors, including loss and delays that this
item cannot fix. They are not a bid valuation. Better sector peering, changed
queueing and this upgrade overlap: allocating the entire missing Calls/Zoom
income to each would multiply-count the same traffic. Extra performance for
transit customers earns us money only if it changes carried volume or the
settlement's quality/refund terms; their home income is theirs.

## Reproduction and limitations

`/api/hardware-analysis` builds the calculations from the latest local statement
per world and its matching replay/readings. Raw bytes are scaled using fixed
Tier-1 capacity, then checked against total border meter Mb (within 1% required).
Replay hashes, rule hash, data timestamps and per-placement calculations appear
in the Hardware tab's expandable evidence panels. The page reads local APIs only.

The API snapshot is current only as of the time above; R3 outcomes are historical.
No other team's program or hidden traffic is inferred. No future-utility number
is known exactly from these downloads. Precise marginal latency benefits and
future crew values remain unresolved; the dashboard displays the available
bounds/exposures instead of false point estimates.
