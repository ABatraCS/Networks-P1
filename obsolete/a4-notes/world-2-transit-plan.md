# World 2: the two cross-ring transit offers (Round 2)

Plan disposition: [consolidated retired plans](../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Original analysis written 2026-11-12 ~00:30 CT from the Nov 11 23:37 snapshot. Local simulation, not the live game.
Script: [hardware-sims/w2.py](hardware-sims/w2.py); raw output: [hardware-sims/w2-results.txt](hardware-sims/w2-results.txt).

## Current status — Nov 12 02:21 CT saved map

The [updated W2 snapshot](worlds/world-2.md) shows **both AS19/123455 and
AS14/RedBull transit signed to start R2, with us buying**. AS1 (GPT 1) and
AS25 (GPT 2) peering are also signed; we now have ten distinct peer neighbours:
1, 2, 3, 4, 25, 26, 28, 30, 31, 32. Remaining offers are AS27 peering (#883)
and buying backup from AS31 (#1048). Pending offers remain unsigned.

The [ledger](round-1-ledger-links.md) records our AS19 agreement signed Nov 12
00:05 for **R2–2**, $0.85/Mb, cap $800, refund $10 below 70% on time. This is
the signed evidence; the earlier chat quoted three rounds. The map has no prices,
and this ledger copy has no signed AS29–AS14 row: RedBull's $1.20/Mb/$450 below
is the earlier offer, not verified final signed terms. The ledger ends at 00:17.

The [W2 export decision](../../a4-notes/routing-policy.md#w2-export-001--reserve-123455-connectivity-for-our-own-endpoints)
keeps AS19 routes for our attached homes and companies, excluding transit AS
customers. Agreement status does not establish deployment of that policy.

The topology, recommendations and simulations below record the earlier state.
They have **not been rerun** for this ten-peer snapshot; their assumed provider
directions, mesh, prices and settlement implementation remain experiment inputs.

## Historical topology (~00:30 CT)

- We are AS 29 (sector 7): west hub 291 at IXP 7, east hub 292 at IXP 0. We own a second cable.
- **RedBull (AS 14, sector 3): microwave IXP 3 → IXP 7**, landing at our west hub. Pending transit offer 854 (we buy).
- **123455 (AS 19, sector 4): ordinary link IXP 4 → IXP 0**, landing at our east hub. Pending transit offer 870 (we buy).
- Signed peers: 2, 3, 4, 26, 28, 30, 31, 32. Pending peering offers we sent: AS 1 (AI), AS 25 (AI), AS 27.
- Offer terms, from the Agreements page saved 2026-11-12 00:01 (`runs/a4-r1/NetworkArena Grid · Agreements.pdf`); both lapse at the cutoff:
  - RedBull: $1.20/Mb both directions, cap $450/round, Round 2 only, then renews for 1.
  - 123455: $0.85/Mb both directions, refund $10 if under 70% on time, cap $800/round, Round 2 only, then renews for 1.
- Ledger (signed Nov 11 20:00-23:01): RedBull's only W2 transit deal is with Rapid Otters (AS 26) at $0.90, cap $400. RedBull's other deals:
  $0.80 (W1, jknetwork) and $0.90 (W4, Rapid Otters), all cap $400. No RedBull deal with our sector-mates AS 30, 31, 32.
  The ledger window shows RedBull peering only with 123455; agreements signed before Round 1 are not in the saved pages, so RedBull's reach in sectors 2-4 is unconfirmed.

Trading leaves our west hub. One-way latency to a Trading site (30 ms target): via RedBull 14 ms (sector 3), 24-25 ms (sectors 2 and 4);
via 123455 at least 33 ms everywhere (our crossing 10 + 1 + 22). **Only RedBull's link can put Trading on time.**

## Measured (full ring, AS 29 on our switch, others on the starter, seed 0, no failures)

"Mesh": every other pair of neighbours peers, plus the two ledger transit deals (26 buys from 14, 2 buys from 19).

| Our agreements | Utility | Change | Trading q (contract $) | Tier-1 fee | Paid |
|---|---:|---:|---:|---:|---|
| 8 signed peers | $2,037 | | 0.17 ($93) | $1,080 | |
| + 3 pending peers (1, 25, 27) | $2,425 | **+$388** | 0.28 ($205) | $924 | |
| + RedBull transit at $1.20 | $2,663 | **+$238** | 0.52 ($436) | $639 | $427 (356 Mb) |
| + 123455 transit at $0.85 (no RedBull) | $2,576 | +$151 | 0.28 ($205) | $639 | $314 (369 Mb) |
| + both | $2,728 | +$303 | 0.52 ($436) | $544 | $395 + $130 |

- RedBull is worth buying up to **$1.87/Mb** (gain before payment $665 on 356 Mb): more than the Tier-1's $1.50, because of the Trading contract.
  Every 10c off the price is +$36/round.
- 123455 is worth buying up to **$1.27/Mb**. On top of RedBull it adds +$65 at $0.85 and about $0 at $1.20.
- If the prices are the other way round (RedBull $0.85, wire $1.20): RedBull alone $2,788, both $2,789. The wire then adds nothing.
- With both signed, the usual rule already splits by destination: 329 Mb via RedBull, 153 Mb via 123455. A perfect per-class split
  (impossible: one neighbour per destination) would save at most about $110/round.
- W2 par − floor = $2,757, so $100 ≈ 3.6 score points.

"Known" (other teams have only the agreements in the ledger): the two transits are worth about $0-35, because the owners reach few ASes.
**The value depends on how many agreements each owner has at its home IXPs.**

## If our sector-mates also buy from RedBull

RedBull's link lands at IXP 7, where AS 30, 31 and 32 also sit. Same mesh setup; sector-mates buy RedBull transit at $1.20. Our utility:

| Our transit | No sector-mate buys | AS 30 buys | All three buy |
|---|---:|---:|---:|
| none (11 peers) | $2,425 | | $2,365 |
| wire only | $2,576 | | **$2,516** |
| RedBull only | $2,663 | | $2,355 |
| both | **$2,728** | $2,561 | $2,421 |

- RedBull's value to us on top of the wire: **+$152 if no sector-mate buys, about $0 if one does, −$95 if all three do.**
- With four customers on the 50 Mb/s microwave, everyone's Trading q only reaches about 0.33 and our home revenue falls too (congestion; RedBull on the starter, FIFO).
- The wire is worth about +$151 in every case.
- As of the ledger transcription, RedBull's only W2 transit deal is with Rapid Otters (AS 26, sector 6, not a contract rival). Re-check the ledger before the cutoff.

So: sign the wire; sign RedBull for one round only, or only if no sector-mate has a RedBull deal on the ledger.

## Actions (a person does these on the website)

1. Get AS 1, AS 25 and AS 27 signed (AI seats act 8:00-9:00 CT): +$388.
2. RedBull's transit: sign for **one round**, and only if the ledger shows no RedBull deal with AS 30, 31 or 32. Ask for a cap near $400/round and check that RedBull peers in sectors 2-4.
3. Sign 123455's transit at $0.85 (confirmed in chat); ask for a cap and a refund clause.

Limits: one traffic draw; other ASes run the starter (no class queues on RedBull's 50 Mb/s link); ledger transit directions assumed;
our build includes the untested home-Tier-1 filter.

## Update 2026-11-12 ~00:40: bevo_baddies signed with RedBull; we signed the wire

Ledger (35-page copy, saved 00:25): bevo_baddies (AS 32, our sector-mate) ↔ RedBull transit at **$0.80/Mb, cap $300**, Round 2 (signed 00:17).
JalebiStreet ↔ 123455 transit at $0.85, refund $10 under 70%, cap $800, Round 2 (signed 00:05).

Same mesh setup, AS 32 buys RedBull transit. Our utility:

| Our transit | Utility | vs wire only | Trading q (contract $) |
|---|---:|---:|---:|
| none | $2,343 | | 0.28 ($123) |
| wire only (what we have now) | $2,494 | | 0.28 ($123) |
| wire + RedBull at $1.20 | $2,524 | +$30 | 0.40 ($257) |
| wire + RedBull at $0.90 | $2,614 | +$120 | 0.40 ($257) |
| wire + RedBull at $0.80 (computed from 299 Mb) | $2,644 | +$150 | 0.40 ($257) |

RedBull on top of the wire now breaks even at about $1.30/Mb. Counter at $0.80, cap $300 (bevo_baddies' public terms); sign at $1.00 or less;
$1.20 is roughly break-even and turns negative if another sector-mate signs.
