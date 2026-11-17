# World 1 — saved seat and link snapshot

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W1 | 2026-11-12T02:21:03-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.

[Full link conversion](world-1-links.md): agreements, offers, cross-ring links, and physical IXP attachments.

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds1.html>). SHA-256: `20726f306678e779d738f80b0a6129e97c39c195e0472b7fc5876211c61873c6`.

Our team: **JalebiStreet**, team ID **10**, AS **5**, sector **1**, slot **0**.

This is the saved Round 2 preparation snapshot, not a live view or the Round 1 cutoff state. AS IDs are world-specific; team IDs identify the same team across worlds. The HTML's `me` field is a team ID. JSON fields are transcribed; IXP and switch endpoints below are inferred from the kit's numbering convention.

## Seats

| AS | Team | Team ID | Sector | Slot | Base IXPs | Pass | Our neighbor flag |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Claude 1 | 29 | 0 | 0 | 0, 1 | N | yes |
| 2 | Anycast Badgers | 27 | 0 | 1 | 0, 1 | N | yes |
| 3 | 123455 | 1 | 0 | 2 | 0, 1 | S | yes |
| 4 | boneless | 25 | 0 | 3 | 0, 1 | S | yes |
| 5 | JalebiStreet | 10 | 1 | 0 | 1, 2 | N | no |
| 6 | Bmobile | 3 | 1 | 1 | 1, 2 | N | yes |
| 7 | Stray Lanterns | 8 | 1 | 2 | 1, 2 | S | yes |
| 8 | network | 4 | 1 | 3 | 1, 2 | S | yes |
| 9 | Claude 2 | 30 | 2 | 0 | 2, 3 | N | yes |
| 10 | LAN Lords | 12 | 2 | 1 | 2, 3 | N | yes |
| 11 | Silent Falcons | 6 | 2 | 2 | 2, 3 | S | yes |
| 12 | networkarena | 5 | 2 | 3 | 2, 3 | S | yes |
| 13 | Toyotathon | 19 | 3 | 0 | 3, 4 | N | no |
| 14 | Rapid Otters | 13 | 3 | 1 | 3, 4 | N | no |
| 15 | Anycast Owls | 26 | 3 | 2 | 3, 4 | S | no |
| 16 | Stray Otters | 28 | 3 | 3 | 3, 4 | S | no |
| 17 | GPT 2 | 31 | 4 | 0 | 4, 5 | N | no |
| 18 | RedBull | 22 | 4 | 1 | 4, 5 | N | no |
| 19 | spatulameow | 11 | 4 | 2 | 4, 5 | S | no |
| 20 | fastnetworkteam | 7 | 4 | 3 | 4, 5 | S | no |
| 21 | Jumbo Comets | 23 | 5 | 0 | 5, 6 | N | no |
| 22 | Packet Lanterns | 18 | 5 | 1 | 5, 6 | N | no |
| 23 | jknetwork | 17 | 5 | 2 | 5, 6 | S | no |
| 24 | dinnyrob19 | 15 | 5 | 3 | 5, 6 | S | no |
| 25 | GPT 1 | 32 | 6 | 0 | 6, 7 | N | no |
| 26 | Lucky Comets | 20 | 6 | 1 | 6, 7 | N | no |
| 27 | Network Champions | 24 | 6 | 2 | 6, 7 | S | no |
| 28 | bevo_baddies | 14 | 6 | 3 | 6, 7 | S | no |
| 29 | Lucky Herons | 9 | 7 | 0 | 7, 0 | N | no |
| 30 | Net_doesnt_work | 16 | 7 | 1 | 7, 0 | N | no |
| 31 | Burst Lanterns | 2 | 7 | 2 | 7, 0 | S | no |
| 32 | Lossless Pilots | 21 | 7 | 3 | 7, 0 | S | no |

Pass assignment and base IXPs follow the handout/kit; `nb` is the saved page's neighbor flag. A neighboring or reachable AS is not automatically covered by an agreement.

## Our signed or renewing agreements

These rows describe our agreements only. Repeated counterpart rows and `n` are retained; do not count repeated contracts as extra physical ports. Price/cap/refund terms are absent from this map JSON.

| Peer AS | Team | Kind | Our side | Count n | State | Rounds | Possible physical endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 3 | 123455 | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–32 |
| 10 | LAN Lords | peer | peer | 1 | renews | R2 · renews | IXP 2: 52–101 |
| 6 | Bmobile | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–61; IXP 2: 52–62 |
| 7 | Stray Lanterns | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–71; IXP 2: 52–72 |
| 8 | network | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–81; IXP 2: 52–82 |
| 4 | boneless | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–42 |
| 12 | networkarena | peer | peer | 1 | starts | from R2 | IXP 2: 52–121 |
| 9 | Claude 2 | peer | peer | 1 | starts | from R2 | IXP 2: 52–91 |
| 1 | Claude 1 | peer | peer | 1 | starts | from R2 | IXP 1: 51–12 |

## Pending offers — excluded from active links

| Offer ID | Peer AS | Team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 876 | 2 | Anycast Badgers | peer | out | peer | False |
| 879 | 11 | Silent Falcons | peer | out | peer | False |
| 919 | 7 | Stray Lanterns | backup | out | YOU BUY | True |
| 923 | 7 | Stray Lanterns | backup | out | YOU SELL | True |
| 1122 | 1 | Claude 1 | transit | out | YOU BUY | True |
| 1124 | 1 | Claude 1 | backup | out | YOU SELL | True |

Offer/held status is transcribed without treating it as a signature or acceptance.

## Installed hardware shown on the map

| AS | Team | Item | Since round | Placement / physical effect |
| --- | --- | --- | --- | --- |
| 14 | Rapid Otters | Link across the ring, microwave | 2 | IXP 3 → 7; internal 141–145; far-switch IXP attachments require agreements |
| 3 | 123455 | Link across the ring, ordinary | 2 | IXP 0 → 4; internal 31–35; far-switch IXP attachments require agreements |
| 27 | Network Champions | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 10 | LAN Lords | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 5 | JalebiStreet | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 12 | networkarena | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 28 | bevo_baddies | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 6 | Bmobile | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 24 | dinnyrob19 | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 13 | Toyotathon | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 5 | JalebiStreet | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 10 | LAN Lords | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 5 | JalebiStreet | Second cable | 2 | Crossing 51–52: +100 real Mb/s; same pass failure |
| 13 | Toyotathon | Second cable | 2 | Crossing 131–132: +100 real Mb/s; same pass failure |
| 24 | dinnyrob19 | Second cable | 2 | Crossing 241–242: +100 real Mb/s; same pass failure |

Map entries establish installed hardware as represented by this saved page, with its effective round. Auction cost is not included here; join the ledger's award rows by world, team and item. A missing hardware row does not prove the team owns no uninstalled inventory.

## Limits for simulation and cost comparisons

- The map exposes all seats and displayed hardware, but only our signed/renewing agreements and pending offers.
- Cross-ring endpoints are known when `ixp` and `far` are present. Buffer upgrades omit the target switch; private-interconnect placements cannot be inferred from an auction win.
- Unknown other-team agreements remain unknown, rather than absent or a full mesh.
- Hardware purchases use credits; traffic and settlements use dollars. Keep the two cost columns separate.
