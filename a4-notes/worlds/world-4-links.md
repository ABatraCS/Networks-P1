# World 4 — network links

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W4 | 2026-11-11T23:38:05-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-11T23:48:13-06:00`. Regenerating Markdown does not refresh the source observation.

[Seat map](world-4.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)

Source: [saved HTML](<../../runs/a4-r1/NetworkArena Grid · Worlds4.html>), plus the [ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. There are **18 known AS pairs** in 18 agreement evidence rows. Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. Other teams’ unobserved agreements remain unknown.

## Our agreement links from the HTML

| AS pair | Teams | Kind | Our side | Count n | State | Rounds | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 13 ↔ 18 | JalebiStreet ↔ Rapid Otters | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–181 |
| 13 ↔ 15 | JalebiStreet ↔ Anycast Owls | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–151; IXP 4: 132–152 |
| 13 ↔ 11 | JalebiStreet ↔ Network Champions | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–112 |
| 13 ↔ 20 | JalebiStreet ↔ dinnyrob19 | peer | peer | 2 | renews | R2 · renews | IXP 4: 132–201 |
| 13 ↔ 14 | JalebiStreet ↔ Lucky Comets | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–141; IXP 4: 132–142 |
| 13 ↔ 10 | JalebiStreet ↔ Bmobile | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–102 |
| 13 ↔ 12 | JalebiStreet ↔ Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–122 |
| 13 ↔ 19 | JalebiStreet ↔ 123455 | transit | YOU SELL | 1 | renews | R2 · renews | IXP 4: 132–191 |
| 13 ↔ 16 | JalebiStreet ↔ boneless | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–161; IXP 4: 132–162 |

The HTML does not include prices, caps, or refunds for these rows. Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.

## Additional signed-link evidence from the ledger

Ledger party order does not identify the customer/provider. Transit direction remains unresolved unless independently evidenced.

| AS pair | Teams | Template | Rounds | Terms | Cap $/round | PDF page / row | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 6 ↔ 18 | RedBull ↔ Rapid Otters | transit | 2–2 | {"price": 0.9} | 400 | 1 / 2 | IXP 5: 65–182 |
| 31 ↔ 26 | Burst Lanterns ↔ Packet Lanterns | peering | 2–2 | {} | 0 | 2 / 1 | IXP 7: 311–262 |
| 24 ↔ 26 | networkarena ↔ Packet Lanterns | peering | 2–2 | {} | 0 | 2 / 4 | IXP 6: 242–261 |
| 30 ↔ 26 | LAN Lords ↔ Packet Lanterns | peering | 2–2 | {} | 0 | 2 / 6 | IXP 7: 301–262 |
| 23 ↔ 26 | jknetwork ↔ Packet Lanterns | peering | 2–2 | {} | 0 | 2 / 10 | IXP 6: 232–261 |
| 28 ↔ 26 | Lossless Pilots ↔ Packet Lanterns | peering | 2–2 | {} | 0 | 2 / 11 | IXP 6: 281–261; IXP 7: 282–262 |
| 23 ↔ 28 | jknetwork ↔ Lossless Pilots | peering | 2–2 | {} | 0 | 3 / 9 | IXP 6: 232–281 |
| 31 ↔ 28 | Burst Lanterns ↔ Lossless Pilots | peering | 2–2 | {} | 0 | 3 / 10 | IXP 7: 311–282 |
| 24 ↔ 28 | networkarena ↔ Lossless Pilots | peering | 2–2 | {} | 0 | 3 / 11 | IXP 6: 242–281 |

## Pending offer links — not signed connections

| Offer ID | AS pair | Other team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 887 | 13 ↔ 9 | AI · 3 | peer | out | peer | False |
| 888 | 13 ↔ 17 | AI · 4 | peer | out | peer | False |

## Installed cross-ring links

These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. The faint background diameters in the saved map drawing are not evidence of installed links.

| Owner AS | Team | Hardware | Since round | Endpoints |
| --- | --- | --- | --- | --- |
| 6 | RedBull | Link across the ring, microwave | 2 | IXP 1 → 5; internal 61–65; far-switch IXP attachments require agreements |

## Physical IXP attachments

Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; those links are not peer agreements.

| AS | Team | IXP | Switch | Attachment |
| --- | --- | --- | --- | --- |
| 1 | AI · 2 | 0 | 11 | base west hub |
| 1 | AI · 2 | 1 | 12 | base east hub |
| 2 | Net_doesnt_work | 0 | 21 | base west hub |
| 2 | Net_doesnt_work | 1 | 22 | base east hub |
| 3 | spatulameow | 0 | 31 | base west hub |
| 3 | spatulameow | 1 | 32 | base east hub |
| 4 | network | 0 | 41 | base west hub |
| 4 | network | 1 | 42 | base east hub |
| 5 | Lucky Herons | 1 | 51 | base west hub |
| 5 | Lucky Herons | 2 | 52 | base east hub |
| 6 | RedBull | 1 | 61 | base west hub |
| 6 | RedBull | 2 | 62 | base east hub |
| 6 | RedBull | 5 | 65 | cross_ring.microwave |
| 7 | Stray Lanterns | 1 | 71 | base west hub |
| 7 | Stray Lanterns | 2 | 72 | base east hub |
| 8 | bevo_baddies | 1 | 81 | base west hub |
| 8 | bevo_baddies | 2 | 82 | base east hub |
| 9 | AI · 3 | 2 | 91 | base west hub |
| 9 | AI · 3 | 3 | 92 | base east hub |
| 10 | Bmobile | 2 | 101 | base west hub |
| 10 | Bmobile | 3 | 102 | base east hub |
| 11 | Network Champions | 2 | 111 | base west hub |
| 11 | Network Champions | 3 | 112 | base east hub |
| 12 | Stray Otters | 2 | 121 | base west hub |
| 12 | Stray Otters | 3 | 122 | base east hub |
| 13 | JalebiStreet | 3 | 131 | base west hub |
| 13 | JalebiStreet | 4 | 132 | base east hub |
| 14 | Lucky Comets | 3 | 141 | base west hub |
| 14 | Lucky Comets | 4 | 142 | base east hub |
| 15 | Anycast Owls | 3 | 151 | base west hub |
| 15 | Anycast Owls | 4 | 152 | base east hub |
| 16 | boneless | 3 | 161 | base west hub |
| 16 | boneless | 4 | 162 | base east hub |
| 17 | AI · 4 | 4 | 171 | base west hub |
| 17 | AI · 4 | 5 | 172 | base east hub |
| 18 | Rapid Otters | 4 | 181 | base west hub |
| 18 | Rapid Otters | 5 | 182 | base east hub |
| 19 | 123455 | 4 | 191 | base west hub |
| 19 | 123455 | 5 | 192 | base east hub |
| 20 | dinnyrob19 | 4 | 201 | base west hub |
| 20 | dinnyrob19 | 5 | 202 | base east hub |
| 21 | Toyotathon | 5 | 211 | base west hub |
| 21 | Toyotathon | 6 | 212 | base east hub |
| 22 | Anycast Badgers | 5 | 221 | base west hub |
| 22 | Anycast Badgers | 6 | 222 | base east hub |
| 23 | jknetwork | 5 | 231 | base west hub |
| 23 | jknetwork | 6 | 232 | base east hub |
| 24 | networkarena | 5 | 241 | base west hub |
| 24 | networkarena | 6 | 242 | base east hub |
| 25 | AI · 1 | 6 | 251 | base west hub |
| 25 | AI · 1 | 7 | 252 | base east hub |
| 26 | Packet Lanterns | 6 | 261 | base west hub |
| 26 | Packet Lanterns | 7 | 262 | base east hub |
| 27 | Silent Falcons | 6 | 271 | base west hub |
| 27 | Silent Falcons | 7 | 272 | base east hub |
| 28 | Lossless Pilots | 6 | 281 | base west hub |
| 28 | Lossless Pilots | 7 | 282 | base east hub |
| 29 | Jumbo Comets | 7 | 291 | base west hub |
| 29 | Jumbo Comets | 0 | 292 | base east hub |
| 30 | LAN Lords | 7 | 301 | base west hub |
| 30 | LAN Lords | 0 | 302 | base east hub |
| 31 | Burst Lanterns | 7 | 311 | base west hub |
| 31 | Burst Lanterns | 0 | 312 | base east hub |
| 32 | fastnetworkteam | 7 | 321 | base west hub |
| 32 | fastnetworkteam | 0 | 322 | base east hub |

Missing: the complete other-team agreement graph, actual port IDs, route announcements, unlisted installation placements, and the six ledger transit contracts’ payer roles. These files do not reconstruct the earlier Round 1 cutoff.
