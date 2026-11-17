# World 2 — saved seat and link snapshot

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W2 | 2026-11-12T02:21:11-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.

[Full link conversion](world-2-links.md): agreements, offers, cross-ring links, and physical IXP attachments.

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds2.html>). SHA-256: `3af126453dd57f4b18b6fa524e31675e60eb575ab87b19b35fd05552f1950f4a`.

Our team: **JalebiStreet**, team ID **10**, AS **29**, sector **7**, slot **0**.

This is the saved Round 2 preparation snapshot, not a live view or the Round 1 cutoff state. AS IDs are world-specific; team IDs identify the same team across worlds. The HTML's `me` field is a team ID. JSON fields are transcribed; IXP and switch endpoints below are inferred from the kit's numbering convention.

## Seats

| AS | Team | Team ID | Sector | Slot | Base IXPs | Pass | Our neighbor flag |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | GPT 1 | 32 | 0 | 0 | 0, 1 | N | yes |
| 2 | Packet Lanterns | 18 | 0 | 1 | 0, 1 | N | yes |
| 3 | spatulameow | 11 | 0 | 2 | 0, 1 | S | yes |
| 4 | Stray Otters | 28 | 0 | 3 | 0, 1 | S | yes |
| 5 | Toyotathon | 19 | 1 | 0 | 1, 2 | N | no |
| 6 | LAN Lords | 12 | 1 | 1 | 1, 2 | N | no |
| 7 | Stray Lanterns | 8 | 1 | 2 | 1, 2 | S | no |
| 8 | boneless | 25 | 1 | 3 | 1, 2 | S | no |
| 9 | Claude 1 | 29 | 2 | 0 | 2, 3 | N | no |
| 10 | Net_doesnt_work | 16 | 2 | 1 | 2, 3 | N | no |
| 11 | Network Champions | 24 | 2 | 2 | 2, 3 | S | no |
| 12 | dinnyrob19 | 15 | 2 | 3 | 2, 3 | S | no |
| 13 | Jumbo Comets | 23 | 3 | 0 | 3, 4 | N | no |
| 14 | RedBull | 22 | 3 | 1 | 3, 4 | N | yes |
| 15 | Anycast Owls | 26 | 3 | 2 | 3, 4 | S | no |
| 16 | networkarena | 5 | 3 | 3 | 3, 4 | S | no |
| 17 | Claude 2 | 30 | 4 | 0 | 4, 5 | N | no |
| 18 | Bmobile | 3 | 4 | 1 | 4, 5 | N | no |
| 19 | 123455 | 1 | 4 | 2 | 4, 5 | S | yes |
| 20 | Lossless Pilots | 21 | 4 | 3 | 4, 5 | S | no |
| 21 | Lucky Herons | 9 | 5 | 0 | 5, 6 | N | no |
| 22 | Lucky Comets | 20 | 5 | 1 | 5, 6 | N | no |
| 23 | jknetwork | 17 | 5 | 2 | 5, 6 | S | no |
| 24 | fastnetworkteam | 7 | 5 | 3 | 5, 6 | S | no |
| 25 | GPT 2 | 31 | 6 | 0 | 6, 7 | N | yes |
| 26 | Rapid Otters | 13 | 6 | 1 | 6, 7 | N | yes |
| 27 | Silent Falcons | 6 | 6 | 2 | 6, 7 | S | yes |
| 28 | network | 4 | 6 | 3 | 6, 7 | S | yes |
| 29 | JalebiStreet | 10 | 7 | 0 | 7, 0 | N | no |
| 30 | Anycast Badgers | 27 | 7 | 1 | 7, 0 | N | yes |
| 31 | Burst Lanterns | 2 | 7 | 2 | 7, 0 | S | yes |
| 32 | bevo_baddies | 14 | 7 | 3 | 7, 0 | S | yes |

Pass assignment and base IXPs follow the handout/kit; `nb` is the saved page's neighbor flag. A neighboring or reachable AS is not automatically covered by an agreement.

## Our signed or renewing agreements

These rows describe our agreements only. Repeated counterpart rows and `n` are retained; do not count repeated contracts as extra physical ports. Price/cap/refund terms are absent from this map JSON.

| Peer AS | Team | Kind | Our side | Count n | State | Rounds | Possible physical endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 32 | bevo_baddies | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–321; IXP 0: 292–322 |
| 26 | Rapid Otters | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–262 |
| 31 | Burst Lanterns | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–311; IXP 0: 292–312 |
| 3 | spatulameow | peer | peer | 1 | renews | R2 · renews | IXP 0: 292–31 |
| 4 | Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 0: 292–41 |
| 28 | network | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–282 |
| 30 | Anycast Badgers | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–301; IXP 0: 292–302 |
| 31 | Burst Lanterns | peer | peer | 1 | starts | from R2 | IXP 7: 291–311; IXP 0: 292–312 |
| 32 | bevo_baddies | peer | peer | 1 | starts | from R2 | IXP 7: 291–321; IXP 0: 292–322 |
| 2 | Packet Lanterns | peer | peer | 1 | starts | from R2 | IXP 0: 292–21 |
| 19 | 123455 | transit | YOU BUY | 1 | starts | from R2 | IXP 0: 292–195 |
| 14 | RedBull | transit | YOU BUY | 1 | starts | from R2 | IXP 7: 291–145 |
| 1 | GPT 1 | peer | peer | 1 | starts | from R2 | IXP 0: 292–11 |
| 25 | GPT 2 | peer | peer | 1 | starts | from R2 | IXP 7: 291–252 |

## Pending offers — excluded from active links

| Offer ID | Peer AS | Team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 883 | 27 | Silent Falcons | peer | out | peer | False |
| 1048 | 31 | Burst Lanterns | backup | out | YOU BUY | True |

Offer/held status is transcribed without treating it as a signature or acceptance.

## Installed hardware shown on the map

| AS | Team | Item | Since round | Placement / physical effect |
| --- | --- | --- | --- | --- |
| 14 | RedBull | Link across the ring, microwave | 2 | IXP 3 → 7; internal 141–145; far-switch IXP attachments require agreements |
| 19 | 123455 | Link across the ring, ordinary | 2 | IXP 4 → 0; internal 191–195; far-switch IXP attachments require agreements |
| 5 | Toyotathon | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 6 | LAN Lords | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 11 | Network Champions | Upgrade: buffer | 2 | +12,500 bytes per port on one switch; target switch missing |
| 6 | LAN Lords | Upgrade: program memory | 2 | +128 MiB for switch program; no new link |
| 5 | Toyotathon | Second cable | 2 | Crossing 51–52: +100 real Mb/s; same pass failure |
| 12 | dinnyrob19 | Second cable | 2 | Crossing 121–122: +100 real Mb/s; same pass failure |
| 29 | JalebiStreet | Second cable | 2 | Crossing 291–292: +100 real Mb/s; same pass failure |
| 6 | LAN Lords | Private interconnect | 2 | Placement not specified in map JSON |
| 16 | networkarena | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 32 | bevo_baddies | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 26 | Rapid Otters | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |
| 18 | Bmobile | Repair crew | 2 | Eligible owned outages ×0.5 duration; no new link |

Map entries establish installed hardware as represented by this saved page, with its effective round. Auction cost is not included here; join the ledger's award rows by world, team and item. A missing hardware row does not prove the team owns no uninstalled inventory.

## Limits for simulation and cost comparisons

- The map exposes all seats and displayed hardware, but only our signed/renewing agreements and pending offers.
- Cross-ring endpoints are known when `ixp` and `far` are present. Buffer upgrades omit the target switch; private-interconnect placements cannot be inferred from an auction win.
- Unknown other-team agreements remain unknown, rather than absent or a full mesh.
- Hardware purchases use credits; traffic and settlements use dollars. Keep the two cost columns separate.
