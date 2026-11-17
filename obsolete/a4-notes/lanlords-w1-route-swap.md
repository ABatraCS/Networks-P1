# W1 route swap with LAN Lords (AS 10)

Plan disposition: [consolidated retired plans](../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Logged 2026-11-12 (early morning, before the Round 2 cutoff at 10:00 CT) by Claude from the discussion with Karmanyaah
Malhotra. Dollar figures are averages worked out from `rules.json` for a 10 s round; **none is simulated**. Chat binds no
one (R15); only the signed offer does. Website actions are done by hand (R34).

## Snapshot update — Nov 12 02:21 CT

The [current W1 map](worlds/world-1.md) still shows AS10/LAN Lords as one
renewing peer, with no new AS10 offer. It does not expose settlement terms or
route-policy code, so it does **not confirm** the proposed paid-peering swap,
cap, return direction or deployment. The discussion and estimates below remain
historical assumptions, not measured results.

AS1 (Claude 1) peering is now signed to start R2. Our signed sector-0 peers are
therefore AS1, AS3 and AS4; AS2 peering remains pending. The proposed AS3/AS4
scope in the chat is preserved below; adding AS1 to a swap would be a separate
policy decision. The snapshot shows our installed program-memory upgrade,
buffer upgrade and second cable; no private interconnect is shown installed.

## The deal

In W1 we are AS 5 (sector 1); LAN Lords are AS 10 (sector 2), already a free peer at IXP 2. Sector 3 is two sectors
from us and sector 0 is two sectors from them, so today that traffic rides the Tier-1 for both of us.

| Item | State on 2026-11-12 |
|---|---|
| Their proposal (chat, Nov 11 23:24 – Nov 12 00:56) | They announce their sector-3 routes to us; we announce our sector-0 routes to them. Paid peering, $0.25/Mb above 1.25:1, $400 cap. Each side changes its own policy code. |
| Our reply (sent by Karmanyaah) | Agreed. Asked for a $100 cap for the first term, told them we reach AS 3 (123455) and AS 4 (boneless) in sector 0, and asked which of ASes 13–16 they reach. |
| Our follow-up (sent by Karmanyaah) | Proposed the return direction too: they announce our routes to their sector-3 peers; we announce their routes to AS 3 and 4. |
| Not yet known | Their answer on the cap and the return direction; which sector-3 ASes they reach; whether the offer is signed. |
| Private interconnect | They own one in W1. Agreeing to it costs us nothing and adds nothing at these volumes (see below). |

## What it is in the game's terms

- **Payment:** the plain `paid_peering` template, label "peer". It charges the side that sends more than `ratio` × what it
  receives, `price` per Mb of the excess, on all traffic on the link between the two ASes.
- **Routes:** not part of the agreement. Each side adds exceptions to its own `announce`. Announcing a peer-learned route
  to a peer is more than the usual rule, which R23 calls a leak: allowed, and the announcer carries that traffic unpaid.
- **Our `rank` needs no change:** a peer route already beats the Tier-1.

Announcements needed:

| Traffic | Who must announce what |
|---|---|
| Our homes and Jane Street site → sector 3 | LAN Lords announce sector-3 routes to us |
| Sector 3 → our homes and Jane Street site | LAN Lords announce our routes to their sector-3 peers |
| LAN Lords → sector 0 | We announce our routes to AS 3 and 4 (and 1, 2 if they sign) to AS 10 |
| Sector 0 → LAN Lords | We announce AS 10's routes to our sector-0 peers |

## What each kind of our traffic gains (per round)

| Customer traffic | Today | With their sector-3 routes (outbound) | If they also announce us to sector 3 (inbound) |
|---|---|---|---|
| Our homes → sector 3 homes, Web/Video, ~60 Mb | Tier-1: home pays $1, fee $1.50, 82–92% on time | No fee, better on-time: about +$90–100 (about +$60 if our home-Tier-1 filter is dropping it today) | no further change |
| Sector 3 homes → our homes, Web/Video, ~60 Mb | Tier-1: home pays $1, fee $1.50, on time | no change | No fee: about +$90 |
| Jane Street, our site → sector 3 sites, ~2 Mb | Always late on the Tier-1 (64 ms vs 30 ms), fee ~$3 | About 22 ms via AS 10, on time: q +~0.07 | no further change |
| Jane Street, sector 3 sites → our site, ~2 Mb | Always late, fee ~$3 | no change | On time: q +~0.07 |
| Zoom, Amazon, Netflix | Inside our sector | no change | no change |
| Tier-1-only content → our homes | Tier-1 only | no change | no change |

- Homes pay $1 per on-time Mb whichever way it arrives; the gain is our $1.50/Mb Tier-1 fee, charged in both directions.
- Trading may be the larger part. The $800 contract is split by q², and our Round 1 q was 0.09–0.20. Going from 0.15
  to 0.29 with three sector-mates at 0.15 moves our share from 25% to about 55% (about +$240); outbound only, about +$130.
  This depends on the sector-mates' q and on queueing.
- The figures assume LAN Lords reach all four sector-3 ASes. Scale by (ASes they reach ÷ 4).

## Settlement under $0.25/Mb above 1.25:1

Base peer traffic between us is about 50 Mb each way a round (W4 Round 1 readings for adjacent-sector peers; no W1
readings were downloaded).

| We announce | They announce | We send / receive | Who pays |
|---|---|---|---|
| AS 3, 4 | all 4 of sector 3 | 110 / 80 Mb | we pay ~$2.50 |
| AS 3, 4 | 2 of sector 3 | 80 / 80 Mb | nobody |
| AS 3, 4 | nothing | 50 / 80 Mb | they pay us ~$4 |
| nothing | all 4 of sector 3 | 110 / 50 Mb | we pay ~$12 |

With both directions on both sides the extra traffic is the same each way, so the payment stays near zero. The cap
never binds at these volumes; $100 was asked for only because neither side has tested its change.

## Why not transit, and why AS 1–4 do not pay

- The transit template bills the customer for **every** Mb between the two ASes, both directions (R17). Our W4 Round 1
  statement shows it: AS 19 paid $79.12 on 158.24 Mb. A peer that converts to transit pays on its old free traffic too.
- A settlement program sees only per-epoch, per-direction, per-class byte counts for the link between the two ASes
  (R16). It cannot tell traffic to our homes from traffic carried onward, so it cannot bill only the latter. The nearest
  thing is a custom program with a free baseline and a price above it.
- AS 3 and 4 get a small free ride (inbound from LAN Lords off the Tier-1, about $22 a round each). Paid peering with
  them would charge **us**, the sender. Not worth a negotiation before the cutoff.
- Selling real transit to adjacent-sector ASes is a separate idea for Round 3 ([hardware-strategy.md](hardware-strategy.md) section 8).

## Failover: left alone this round

Checked by a subagent (code reading plus a short practice-world simulation with AS 10 as a stand-in transit customer;
W1 itself was not simulated):

- Forwarding looks only at the destination, so peer-in to peer-out traffic is forwarded like any other.
- If the link to AS 3 or 4, or our crossing, goes down, the route is withdrawn and carried traffic falls through to the
  Tier-1 default at the hub where it entered, at $1.50/Mb to us. Nothing filters it.
- At Round 1's outage lengths that is about $1.50 per border outage and about $6 per crossing outage. Both ways of
  dropping it instead (drop any destination whose route failed; drop foreign-source traffic headed for the Tier-1) also
  drop traffic that earns us money, so neither was adopted.
- The switch has no check for traffic a neighbour sends for a destination we never announced; it also goes out the
  Tier-1. Worth revisiting in a later round.
- `port_capacity_bps` is read only by the `source-fairness` feature, off in the default build, so a private
  interconnect changes nothing in the switch.

## Private interconnect

In the kit it is only more capacity on the existing link to that neighbour (200 → 400 Mb/s): same latency, same failure,
same metering ([API guide](../../docs/a4-api-guide.md) section 6). W4 Round 1 readings put each neighbour link at 1.5–4% of
200 Mb/s and all neighbours at one IXP together at about 15%. The earlier inventory note records one owned per world, none installed; the
02:21 W1 map confirms no installed private interconnect but does not establish inventory.

## What we could not find out

Who LAN Lords peer with in W1. The saved world map lists only our own agreements, and the saved ledger PDF covers only
Nov 11 20:00 – Nov 12 00:17 (older rows rolled off); it has no W1 agreement row for LAN Lords.

## To do

- [ ] Implement the `announce` exceptions, with tests (in progress, separate PR).
- [ ] Sign the paid-peering offer by hand once the cap is agreed; upload the new program and pass the dry run before 10:00.
- [ ] If LAN Lords decline the return direction, remove our return-direction exception before uploading.
- [ ] After Round 2: check from the W1 readings and statement whether sector-3 traffic left through AS 10, what the
      settlement paid, and Jane Street q.
