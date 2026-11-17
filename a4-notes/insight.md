# Insights

Strategy ideas worth keeping. Each says where it comes from and what limits it.

## Charge inattentive teams more (2026-11-16)

Idea: teams that are not paying attention will sign, or let renew, an
agreement at a price above what an attentive team would accept. Offer them a
higher price than we would offer an active team.

Why it can work:

- **Auto-renewal (R19).** An agreement renews for the same term unless either
  side declines before the next cutoff. A team that stops checking keeps paying
  whatever it signed; a team that stops playing keeps its last settings (R2).
- **No free text in offers (R19).** The other team sees only the template or
  program and its numbers, so a careless signer may not compare against the
  going rate.
- **Programmable agreements (R18).** A custom program can make the real price
  less obvious than a template's single `price` term (e.g. a ramp that rises).

Limits to check before acting:

- **R33 sham-deal review.** Each round, agreements whose payments are far from
  the value of the traffic they metered are flagged and reviewed, and can be
  reversed. Keep the price within a range we can defend from the traffic's
  value (home price per Mb, Tier-1 fee as their alternative); a price above
  their Tier-1 cost is also one a rational team would just route around.
- **The signer sees what it pays (R18).** The website shows a program's
  payments on test readings and recent real readings before signing, so the
  gap must survive a look at those numbers.
- **Their alternative is the Tier-1 (R4, R11).** Above `tier1_fee_per_mb`
  plus their latency cost, even an inattentive team's traffic is better off
  not crossing us; the upside is capped there.
- **AI seats** act on fixed logic each round and morning (R2); they are not
  "inattentive" and will not be fooled the same way.
- Renewal works both ways: they can decline after any round's results, so
  this is a few rounds of margin, not a standing income.

Status: idea only; nothing offered. Price numbers go through the usual
valuation (Round-3 pickup, section on valuing items) before any offer.

## Backup transit matters, but simulate its load first (2026-11-16)

Failures are getting more common. From the Round 3 cutoff (Tue Nov 17,
10:00 CT), each world and round: 6 or 7 passes down for 2.7 s each (was 4 for
1.8 s), plus one IXP port and one crossing down for 3 s each (was 2 s), at
spread-out times instead of fixed ones. A pass failure takes out both
crossings in it, and any AS can take up to 3 pass hits a round
(`Round-3-update-agent-pickup.md` §1). In the practice storm with every AS on
the starter, AS 3 fell from $97 to −$8 and AS 4 from $74 to −$39.

Backup transit (R17, R25) is therefore important: when
our crossing or a pass fails, a seller's route between our towns keeps our
east–west traffic on time instead of falling back to the Tier-1 (fee per Mb,
R11) or arriving late (no home pay, lower company q, R9–R10).

What it carries (R25; `src/a4/mod.rs` `offer`, `Rel::BackupProvider`): the
seller offers the buyer a route only to the **buyer's own address blocks**,
AS path `[seller, buyer]`, for failover between the buyer's two towns. Policies
do not rank or announce it, so it is never passed on. It does not reach the
seller's customers, providers or the Tier-1, and it carries nothing addressed
to the buyer's customers' blocks. The load is at most the buyer's traffic to
its own homes/companies that has to cross between its towns while its crossing
is down. (With only a backup between the two, the seller also hears the
buyer's blocks directly, path `[buyer]`.)

Before buying or selling one, simulate the impact on our loading:

- **As buyer:** how much traffic shifts onto the seller's path during a
  failure, and whether that path's capacity and latency keep it within
  `classes[].target_ms`; the per-Mb part of the fee scales with that volume.
- **As seller:** carrying another AS's traffic between its towns adds load to
  our crossing and hubs exactly when failures are frequent; check queues and
  `buffer_bytes_per_port` so our own homes and companies do not go late.
- Run with the local simulator on the Round-3 storm, with and without the
  backup (`worlds/practice/`, AS 3/4 for a pass hit, AS 6 for a crossing):
  `competitive_net_sim run-a4 mine.toml --failures failures/storm.toml`.
- A seller's own pass can fail during the same storm. Check whether a
  backup through a pass-mate shares our failure (same pass) and so buys
  nothing.

Status: idea only; no simulation run yet.

## What we can sell besides a plain backup (2026-11-16)

Fixed by the game: an agreement opens only `peer`, `transit` or `backup`
links; backup routing is platform-defined (R25: the buyer's own blocks only,
never ranked or announced); a settlement program sets only the money (R16).
So we cannot change how a backup routes, but we can build other products:

| Product | Built from | Buyer gets |
|---|---|---|
| Plain backup | `backup` link, template or own payment rule | its own blocks between its towns while its crossing is down |
| Failover transit | `transit` link + payment rule that charges mostly when used (fixed fee + per Mb, higher in failure epochs; rule sees per-5 s readings and the failure log) | our announced routes, ranked last by *their* policy so used only when their own paths fail |
| Partial transit | `transit` link + our `announce` restricted for that buyer | only the destinations we choose (announcing less is allowed; more is a leak, R23) |
| Transit / peering / paid peering | templates | the usual |
| Club / joint bid | agreement file (`club`, `joint_bid` starters) | shared cost or shared hardware |
| Hardware we own | trade for credits (R32) | credits only, never dollars |

Failover transit can carry far more than a backup (anything the buyer sends us
during its outages), so simulate its load on the storm schedule before
offering it. Prices stay subject to R33.

## Gouge backup prices in W2 and W3: no competing seller (2026-11-16)

A pass failure cuts both crossings in that pass, so an AS's pass-mate cannot
be its backup; only the two ASes in the sector's other pass can (A4 handout,
"Your AS"). The two ASes in the other pass in our sector therefore have
exactly two possible backup sellers: us and our pass-mate.

In W2 and W3 our pass-mate has not been active for a long time (team's
observation as of 2026-11-16; check the ledger/agreements on the website
before pricing). An inactive team makes no offers, so we are likely the only
backup seller those two ASes will see, and can price above what we would ask
with a competitor present. With failures heavier from Round 3, their value of
a backup is also higher.

Limits:

- **Their alternative is not nothing.** Without a backup they fall back to
  the Tier-1 (fee per Mb, R11) or to failover transit from someone else; our
  price must stay below what that costs them, or they decline.
- **R33.** Payments far from the value of the traffic metered get flagged.
  Backup traffic is small (a few seconds of outage a round), so a large fixed
  fee over a small metered volume is exactly what a reviewer looks at. Keep
  the fee defensible from what a failure costs them (late home traffic, lost
  company share, R9–R10).
- **The pass-mate can come back.** Inactive teams keep their settings but can
  return and undercut; terms are at most 3 rounds and they can decline
  renewal.
- **AI seats** in that pass decide by their own logic, not by attention.
- Applies only in W2 and W3; in W1/W4 assume our pass-mate competes.

Status: idea only; check pass-mate activity and the buyers' identities on
the website first, then value with the storm simulation.

## Ceiling on backup prices, per class (2026-11-16, rough estimates)

The most a buyer will pay to have a Mb carried during its outage is what it
loses on that Mb with its next-best option. The settlement readings are per
class (`ReadingW.class`), so a custom program can price each class separately:
sum `returned` over `input.readings` with `from` = buyer, `to` = seller, by
class. (`input.sum` sums all classes and filters only by epoch.)

The buyer's fallback during a crossing or pass failure is to hairpin through
the Tier-1: W hub → Tier-1 → E hub. That costs 2 × `tier1_fee_per_mb` = $3/Mb
(both Tier-1 links). Latency is about 6 + 32 + 32 + 6 = 76 ms before queueing,
on 40 Mb/s links that already carry about 30 Mb/s of external content. The
backup path is about 12 ms plus the seller's internal hops.

| Class | Home $/Mb | Target | Via Tier-1? | Per-Mb ceiling | Proposed |
|---|---|---|---|---|---|
| Web | 1 | 200 ms | on time if capacity holds | ≈ $1 (dropping costs them $1; Tier-1 costs $3) | $0.99 |
| Video | 1 | 400 ms | on time if capacity holds | ≈ $1 | $0.99 |
| Calls | 35 | 80 ms | 76 ms + queueing, mostly late | ≈ $35, plus Zoom q | $17.50 (room up to ~$30) |
| Trading | 0 | 30 ms | impossible | $0 home value; all value is in Jane Street q | $0.99 |

Web/video at $0.99 is at the ceiling: any higher and the buyer is better off
dropping the traffic, unless company q matters to them. Calls at $35/2 leaves
half the surplus to them, which is easy to defend under R33.

Trading is negligible as *revenue*, but it is not negligible to the buyer. No
Tier-1 path meets 30 ms, so without a backup every trading packet across the
cut is lost, and Jane Street pays $800 a sector by q². The same holds for
Zoom ($1600 a sector). Most of a backup's value is company share, not per-Mb
home pay. Per-Mb prices cannot capture that, because volumes are small: Zoom
to/from one AS's E-town homes is about 0.4 Mb/s, so a 2.7 s outage is about
1 Mb, or about $17 at $17.50/Mb. **The money is in the fixed fee.**

Fixed-fee ceiling. A pass outage is 2.7 s of a 10 s run (practice
`duration_ms`), so about 27% of the run. In the practice storm with starter
programs, a pass hit cost AS 3 $105 and AS 4 $113. That is an upper anchor,
since the backup does not fix everything (it carries only the buyer's own
blocks; traffic to other ASes still needs the crossing). Over Rounds 3–9,
6–7 of a world's 16 passes fail each round, each pass equally often, so a
given AS's pass is hit about 0.4 times a round. Expected loss avoided:
roughly 0.4 × (≤ $100) ≈ **$40 a round**. A fee near that is what a careful
buyer would accept, and a buyer with no competing seller (W2, W3; see above)
has no reason to refuse it.

Before offering, run the storm with and without the backup for a buyer in a
pass-hit seat (AS 3/4) to replace these estimates. Then set the fee from the
measured difference × 0.4, and keep the per-class prices above as the
per-Mb part.

## Transit bills peer traffic too (2026-11-17)

A transit file's settlement sums every byte on the link between the two
parties (`input.sum(0,1,..)` in the `transit` starter). The meter has no
destination field, so a transit file also charges for direct traffic between
our customers and the seller's, which free peering carries at $0.

Data: `runs/readings-w{2,4}-r{1,2}.csv`, `runs/statement-w*-r*.json`; offers
from `runs/badgers-w1/live-state.json` (API `as_of` 2026-11-17T06:12:47Z).
Readings are bytes; ×8/1e6 gives Mb.

- **W4, #555 (dinnyrob19, $1.20/Mb, cap $2000).** Its "would have paid"
  $89.18 for R2 is exactly our R2 *free-peering* traffic with dinnyrob19
  (74 Mb, symmetric) × $1.20. Signing turns free traffic into paid. It pays
  off only if they also carry traffic that now goes to the Tier-1, and each
  such Mb saves just $1.50 − $1.20 = $0.30: break-even ≈ 300 Mb a round,
  more than any neighbour link carried for us in R2. Our R1–R2 peering with
  dinnyrob19 (old form) has ended and no R3 peering file exists, so traffic
  with them stops at the R3 cutoff unless one is signed.
- **W2, #434/#498 (123455, RedBull, $0.85/Mb).** Both sit in sectors 3/4,
  across the ring from us (sector 7), reached over an auctioned link. Each
  link carried ≈190 Mb in R2; direct traffic with a non-sector neighbour is
  ≈37 Mb (4.7 MB), so ≈20% direct, ≈80% beyond.

**Rule of thumb:** transit is worth buying when
`price < $1.50 (Tier-1 fee) × share of its traffic that goes beyond the seller`.
At 80% beyond: $1.20, so $0.85 is under it. Ignores on-time quality effects.

**Limit:** R1→R2 Tier-1 traffic fell about as much in W4 (no transit bought,
126 → 61 MB) as in W2 (two transits, 153 → 57 MB), so the switch changes did
most of the work. The W2 transit saving was perhaps $50–100 a round, not
$574 − $315.

**Side finding, unchecked:** in R2 we sent 0 MB *out* on the Tier-1 in
every world, and on-time share fell (W4 92% → 78%, W1 88.5% → 74%). If the
switch drops traffic it has no peer route for, that costs home income.

**Counter-offer shapes that avoid paying for peer traffic:**

1. Free allowance: the transit price applies only above ≈40 Mb a round.
2. Separate free peering file for direct traffic, plus a transit file that
   charges only the excess over a ratio (paid-peering style).
3. A lower flat price meeting the rule of thumb (for a neighbour-sector
   seller with little traffic beyond, well under $0.50).

Selling side (#509, we sell to 123455 in W4): the same effect works for us,
since 123 pays for direct traffic too. Team choice for a counter: keep the
flat $50 refund but trigger it only below 75% on time.

## In the middle of a chain, sign two files, not one (2026-11-17)

Which file shape to use depends on where we sit in a transit chain through a
cross-ring link.

- **At the head (we buy):** one chain file
  ([chain_transit](../examples/agreements/chain_transit/README.md)). Only a
  multi-party file sees both borders, so only it can make us pay for the Mb
  actually passed on rather than for everything on our border.
- **In the middle (we resell):** two 2-party files, buyer–us and us–seller.
  Inside one file every party sees all its terms and its source (it must be
  attached, the wasm can be run, and `reads` must state the deal), so the
  buyer would see our upstream cost, i.e. our margin, and the seller would
  see our resale price. With two files each partner sees only its own price.

What stays visible either way. The website guide says every signature,
renewal, cancellation and payment goes on the public ledger. Others see that
the deals exist and their dollars a round, but not per-Mb prices: border
readings are private to the two teams on that border. A buyer can always
work its price out from its own payments and readings. Writing prices into
code instead of terms hides nothing from a partner. R33 review sees
everything.

The cost of splitting: our file with the buyer cannot see our upstream
border, so we carry the passed-on cost ourselves and set one per-Mb price
above it. Keep a separate Trading price: Trading over a microwave is worth
about $20/Mb to a buyer, against $1.50 for bulk (Microwave map tab, chain
view), so that is where the margin is.

Not built yet: a "we are in the middle" view on the Microwave map tab (rank
our resale positions and the margin per class) and a 2-party resale template
with a Trading price.
