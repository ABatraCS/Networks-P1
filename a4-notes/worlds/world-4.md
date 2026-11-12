# World 4 — saved seat and link snapshot

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W4 | 2026-11-11T23:38:05-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-11T23:48:13-06:00`. Regenerating Markdown does not refresh the source observation.

[Full link conversion](world-4-links.md): agreements, offers, cross-ring links, and physical IXP attachments.

Source: [saved HTML](<../../runs/a4-r1/NetworkArena Grid · Worlds4.html>). SHA-256: `85b146ca76427f93bc6de87143dc58167cc48dd27df43ec66b6f1207661600a7`.

Our team: **JalebiStreet**, team ID **10**, AS **13**, sector **3**, slot **0**.

This is the saved Round 2 preparation snapshot, not a live view or the Round 1 cutoff state. AS IDs are world-specific; team IDs identify the same team across worlds. The HTML's `me` field is a team ID. JSON fields are transcribed; IXP and switch endpoints below are inferred from the kit's numbering convention.

## Seats

| AS | Team | Team ID | Sector | Slot | Base IXPs | Pass | Our neighbor flag |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | AI · 2 | 30 | 0 | 0 | 0, 1 | N | no |
| 2 | Net_doesnt_work | 16 | 0 | 1 | 0, 1 | N | no |
| 3 | spatulameow | 11 | 0 | 2 | 0, 1 | S | no |
| 4 | network | 4 | 0 | 3 | 0, 1 | S | no |
| 5 | Lucky Herons | 9 | 1 | 0 | 1, 2 | N | no |
| 6 | RedBull | 22 | 1 | 1 | 1, 2 | N | no |
| 7 | Stray Lanterns | 8 | 1 | 2 | 1, 2 | S | no |
| 8 | bevo_baddies | 14 | 1 | 3 | 1, 2 | S | no |
| 9 | AI · 3 | 31 | 2 | 0 | 2, 3 | N | yes |
| 10 | Bmobile | 3 | 2 | 1 | 2, 3 | N | yes |
| 11 | Network Champions | 24 | 2 | 2 | 2, 3 | S | yes |
| 12 | Stray Otters | 28 | 2 | 3 | 2, 3 | S | yes |
| 13 | JalebiStreet | 10 | 3 | 0 | 3, 4 | N | no |
| 14 | Lucky Comets | 20 | 3 | 1 | 3, 4 | N | yes |
| 15 | Anycast Owls | 26 | 3 | 2 | 3, 4 | S | yes |
| 16 | boneless | 25 | 3 | 3 | 3, 4 | S | yes |
| 17 | AI · 4 | 32 | 4 | 0 | 4, 5 | N | yes |
| 18 | Rapid Otters | 13 | 4 | 1 | 4, 5 | N | yes |
| 19 | 123455 | 1 | 4 | 2 | 4, 5 | S | yes |
| 20 | dinnyrob19 | 15 | 4 | 3 | 4, 5 | S | yes |
| 21 | Toyotathon | 19 | 5 | 0 | 5, 6 | N | no |
| 22 | Anycast Badgers | 27 | 5 | 1 | 5, 6 | N | no |
| 23 | jknetwork | 17 | 5 | 2 | 5, 6 | S | no |
| 24 | networkarena | 5 | 5 | 3 | 5, 6 | S | no |
| 25 | AI · 1 | 29 | 6 | 0 | 6, 7 | N | no |
| 26 | Packet Lanterns | 18 | 6 | 1 | 6, 7 | N | no |
| 27 | Silent Falcons | 6 | 6 | 2 | 6, 7 | S | no |
| 28 | Lossless Pilots | 21 | 6 | 3 | 6, 7 | S | no |
| 29 | Jumbo Comets | 23 | 7 | 0 | 7, 0 | N | no |
| 30 | LAN Lords | 12 | 7 | 1 | 7, 0 | N | no |
| 31 | Burst Lanterns | 2 | 7 | 2 | 7, 0 | S | no |
| 32 | fastnetworkteam | 7 | 7 | 3 | 7, 0 | S | no |

Pass assignment and base IXPs follow the handout/kit; `nb` is the saved page's neighbor flag. A neighboring or reachable AS is not automatically covered by an agreement.

## Our signed or renewing agreements

These rows describe our agreements only. Repeated counterpart rows and `n` are retained; do not count repeated contracts as extra physical ports. Price/cap/refund terms are absent from this map JSON.

| Peer AS | Team | Kind | Our side | Count n | State | Rounds | Possible physical endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 18 | Rapid Otters | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–181 |
| 15 | Anycast Owls | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–151; IXP 4: 132–152 |
| 11 | Network Champions | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–112 |
| 20 | dinnyrob19 | peer | peer | 2 | renews | R2 · renews | IXP 4: 132–201 |
| 14 | Lucky Comets | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–141; IXP 4: 132–142 |
| 10 | Bmobile | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–102 |
| 12 | Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–122 |
| 19 | 123455 | transit | YOU SELL | 1 | renews | R2 · renews | IXP 4: 132–191 |
| 16 | boneless | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–161; IXP 4: 132–162 |

## Pending offers — excluded from active links

| Offer ID | Peer AS | Team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 887 | 9 | AI · 3 | peer | out | peer | False |
| 888 | 17 | AI · 4 | peer | out | peer | False |

Offer/held status is transcribed without treating it as a signature or acceptance.

## Installed hardware shown on the map

| AS | Team | Item | Since round | Placement / physical effect |
| --- | --- | --- | --- | --- |
| 6 | RedBull | Link across the ring, microwave | 2 | IXP 1 → 5; internal 61–65; far-switch IXP attachments require agreements |
| 11 | Network Champions | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 20 | dinnyrob19 | Second cable | 2 | Crossing 201–202: +100 real Mb/s; same pass failure |
| 13 | JalebiStreet | Second cable | 2 | Crossing 131–132: +100 real Mb/s; same pass failure |
| 30 | LAN Lords | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 23 | jknetwork | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 24 | networkarena | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 10 | Bmobile | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 18 | Rapid Otters | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 8 | bevo_baddies | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 24 | networkarena | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |

Map entries establish installed hardware as represented by this saved page, with its effective round. Auction cost is not included here; join the ledger's award rows by world, team and item. A missing hardware row does not prove the team owns no uninstalled inventory.

## Limits for simulation and cost comparisons

- The map exposes all seats and displayed hardware, but only our signed/renewing agreements and pending offers.
- Cross-ring endpoints are known when `ixp` and `far` are present. Buffer upgrades omit the target switch; private-interconnect placements cannot be inferred from an auction win.
- Unknown other-team agreements remain unknown, rather than absent or a full mesh.
- Hardware purchases use credits; traffic and settlements use dollars. Keep the two cost columns separate.
