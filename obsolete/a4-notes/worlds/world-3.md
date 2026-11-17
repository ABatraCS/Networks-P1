# World 3 — saved seat and link snapshot

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W3 | 2026-11-12T02:21:21-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.
Equivalent saved mapdata also appears in W3: `runs/a4-r1/NetworkArena Grid · Worlds.html` (2026-11-12T02:21:15-06:00). The selected copy has the latest recorded local modification time; the JSON retains both source hashes.


[Full link conversion](world-3-links.md): agreements, offers, cross-ring links, and physical IXP attachments.

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds3.html>). SHA-256: `f93cac608ed9227c365d59eb11c0272222a2462fe3040aac4947d60530d71015`.

Our team: **JalebiStreet**, team ID **10**, AS **13**, sector **3**, slot **0**.

This is the saved Round 2 preparation snapshot, not a live view or the Round 1 cutoff state. AS IDs are world-specific; team IDs identify the same team across worlds. The HTML's `me` field is a team ID. JSON fields are transcribed; IXP and switch endpoints below are inferred from the kit's numbering convention.

## Seats

| AS | Team | Team ID | Sector | Slot | Base IXPs | Pass | Our neighbor flag |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | GPT 2 | 31 | 0 | 0 | 0, 1 | N | no |
| 2 | LAN Lords | 12 | 0 | 1 | 0, 1 | N | no |
| 3 | 123455 | 1 | 0 | 2 | 0, 1 | S | no |
| 4 | bevo_baddies | 14 | 0 | 3 | 0, 1 | S | no |
| 5 | Toyotathon | 19 | 1 | 0 | 1, 2 | N | no |
| 6 | Bmobile | 3 | 1 | 1 | 1, 2 | N | no |
| 7 | Burst Lanterns | 2 | 1 | 2 | 1, 2 | S | no |
| 8 | dinnyrob19 | 15 | 1 | 3 | 1, 2 | S | no |
| 9 | Claude 2 | 30 | 2 | 0 | 2, 3 | N | yes |
| 10 | Anycast Badgers | 27 | 2 | 1 | 2, 3 | N | yes |
| 11 | Network Champions | 24 | 2 | 2 | 2, 3 | S | yes |
| 12 | fastnetworkteam | 7 | 2 | 3 | 2, 3 | S | yes |
| 13 | JalebiStreet | 10 | 3 | 0 | 3, 4 | N | no |
| 14 | Net_doesnt_work | 16 | 3 | 1 | 3, 4 | N | yes |
| 15 | jknetwork | 17 | 3 | 2 | 3, 4 | S | yes |
| 16 | Stray Otters | 28 | 3 | 3 | 3, 4 | S | yes |
| 17 | Claude 1 | 29 | 4 | 0 | 4, 5 | N | yes |
| 18 | Lucky Comets | 20 | 4 | 1 | 4, 5 | N | yes |
| 19 | spatulameow | 11 | 4 | 2 | 4, 5 | S | yes |
| 20 | networkarena | 5 | 4 | 3 | 4, 5 | S | yes |
| 21 | Lucky Herons | 9 | 5 | 0 | 5, 6 | N | no |
| 22 | Packet Lanterns | 18 | 5 | 1 | 5, 6 | N | no |
| 23 | Anycast Owls | 26 | 5 | 2 | 5, 6 | S | no |
| 24 | network | 4 | 5 | 3 | 5, 6 | S | no |
| 25 | GPT 1 | 32 | 6 | 0 | 6, 7 | N | no |
| 26 | RedBull | 22 | 6 | 1 | 6, 7 | N | no |
| 27 | Silent Falcons | 6 | 6 | 2 | 6, 7 | S | no |
| 28 | boneless | 25 | 6 | 3 | 6, 7 | S | no |
| 29 | Jumbo Comets | 23 | 7 | 0 | 7, 0 | N | no |
| 30 | Rapid Otters | 13 | 7 | 1 | 7, 0 | N | no |
| 31 | Stray Lanterns | 8 | 7 | 2 | 7, 0 | S | no |
| 32 | Lossless Pilots | 21 | 7 | 3 | 7, 0 | S | no |

Pass assignment and base IXPs follow the handout/kit; `nb` is the saved page's neighbor flag. A neighboring or reachable AS is not automatically covered by an agreement.

## Our signed or renewing agreements

These rows describe our agreements only. Repeated counterpart rows and `n` are retained; do not count repeated contracts as extra physical ports. Price/cap/refund terms are absent from this map JSON.

| Peer AS | Team | Kind | Our side | Count n | State | Rounds | Possible physical endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 15 | jknetwork | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–151; IXP 4: 132–152 |
| 11 | Network Champions | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–112 |
| 18 | Lucky Comets | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–181 |
| 19 | spatulameow | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–191 |
| 16 | Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–161; IXP 4: 132–162 |
| 12 | fastnetworkteam | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–122 |
| 10 | Anycast Badgers | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–102 |
| 20 | networkarena | peer | peer | 1 | starts | from R2 | IXP 4: 132–201 |
| 15 | jknetwork | peer | peer | 1 | starts | from R2 | IXP 3: 131–151; IXP 4: 132–152 |
| 9 | Claude 2 | peer | peer | 1 | starts | from R2 | IXP 3: 131–92 |
| 17 | Claude 1 | peer | peer | 1 | starts | from R2 | IXP 4: 132–171 |
| 18 | Lucky Comets | transit | YOU BUY | 1 | starts | from R2 | IXP 4: 132–181 |

## Pending offers — excluded from active links

| Offer ID | Peer AS | Team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 885 | 14 | Net_doesnt_work | peer | out | peer | False |
| 1123 | 15 | jknetwork | backup | out | YOU BUY | True |

Offer/held status is transcribed without treating it as a signature or acceptance.

## Installed hardware shown on the map

| AS | Team | Item | Since round | Placement / physical effect |
| --- | --- | --- | --- | --- |
| 18 | Lucky Comets | Link across the ring, microwave | 2 | IXP 4 → 0; internal 181–185; far-switch IXP attachments require agreements |
| 5 | Toyotathon | Link across the ring, ordinary | 2 | IXP 1 → 5; internal 51–55; far-switch IXP attachments require agreements |
| 5 | Toyotathon | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 2 | LAN Lords | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 2 | LAN Lords | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 20 | networkarena | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 8 | dinnyrob19 | Second cable | 2 | Crossing 81–82: +100 real Mb/s; same pass failure |
| 2 | LAN Lords | Second cable | 2 | Crossing 21–22: +100 real Mb/s; same pass failure |
| 13 | JalebiStreet | Second cable | 2 | Crossing 131–132: +100 real Mb/s; same pass failure |
| 30 | Rapid Otters | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 6 | Bmobile | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 4 | bevo_baddies | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 20 | networkarena | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |

Map entries establish installed hardware as represented by this saved page, with its effective round. Auction cost is not included here; join the ledger's award rows by world, team and item. A missing hardware row does not prove the team owns no uninstalled inventory.

## Limits for simulation and cost comparisons

- The map exposes all seats and displayed hardware, but only our signed/renewing agreements and pending offers.
- Cross-ring endpoints are known when `ixp` and `far` are present. Buffer upgrades omit the target switch; private-interconnect placements cannot be inferred from an auction win.
- Unknown other-team agreements remain unknown, rather than absent or a full mesh.
- Hardware purchases use credits; traffic and settlements use dollars. Keep the two cost columns separate.
