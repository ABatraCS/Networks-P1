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
