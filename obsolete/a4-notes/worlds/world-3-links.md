# World 3 — network links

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


[Seat map](world-3.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds3.html>), plus the [ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. There are **21 known AS pairs** in 23 agreement evidence rows. Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. Other teams’ unobserved agreements remain unknown.

## Our agreement links from the HTML

| AS pair | Teams | Kind | Our side | Count n | State | Rounds | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 13 ↔ 15 | JalebiStreet ↔ jknetwork | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–151; IXP 4: 132–152 |
| 13 ↔ 11 | JalebiStreet ↔ Network Champions | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–112 |
| 13 ↔ 18 | JalebiStreet ↔ Lucky Comets | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–181 |
| 13 ↔ 19 | JalebiStreet ↔ spatulameow | peer | peer | 1 | renews | R2 · renews | IXP 4: 132–191 |
| 13 ↔ 16 | JalebiStreet ↔ Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–161; IXP 4: 132–162 |
| 13 ↔ 12 | JalebiStreet ↔ fastnetworkteam | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–122 |
| 13 ↔ 10 | JalebiStreet ↔ Anycast Badgers | peer | peer | 1 | renews | R2 · renews | IXP 3: 131–102 |
| 13 ↔ 20 | JalebiStreet ↔ networkarena | peer | peer | 1 | starts | from R2 | IXP 4: 132–201 |
| 13 ↔ 15 | JalebiStreet ↔ jknetwork | peer | peer | 1 | starts | from R2 | IXP 3: 131–151; IXP 4: 132–152 |
| 13 ↔ 9 | JalebiStreet ↔ Claude 2 | peer | peer | 1 | starts | from R2 | IXP 3: 131–92 |
| 13 ↔ 17 | JalebiStreet ↔ Claude 1 | peer | peer | 1 | starts | from R2 | IXP 4: 132–171 |
| 13 ↔ 18 | JalebiStreet ↔ Lucky Comets | transit | YOU BUY | 1 | starts | from R2 | IXP 4: 132–181 |

The HTML does not include prices, caps, or refunds for these rows. Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.

## Additional signed-link evidence from the ledger

Ledger party order does not identify the customer/provider. Known buyer → seller roles are shown only when independently evidenced by our saved map agreement; others remain unresolved.

Signed rows are historical evidence, not a complete active-agreement list. An unidentified cancellation may concern one shown or an older unlisted agreement. It is flagged on every potentially affected parallel contract; it does not prove all were cancelled.

| AS pair | Teams | Template | Transit buyer → seller | Rounds | Terms | Cap $/round | Status caveat | PDF page / row | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4 ↔ 2 | bevo_baddies ↔ LAN Lords | peering | — | 2–2 | {} | 0 | Signed evidence | 1 / 5 (35-pg copy) | IXP 0: 41–21; IXP 1: 42–22 |
| 7 ↔ 2 | Burst Lanterns ↔ LAN Lords | peering | — | 2–2 | {} | 0 | Signed evidence | 1 / 6 (35-pg copy) | IXP 1: 71–22 |
| 3 ↔ 30 | 123455 ↔ Rapid Otters | transit | Unresolved | 2–2 | {"min_on_time": 0.7, "price": 0.5, "refund": 20} | 300 | Signed evidence | 1 / 1 (34-pg copy) | IXP 0: 31–302 |
| 21 ↔ 22 | Lucky Herons ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 1 / 4 (34-pg copy) | IXP 5: 211–221; IXP 6: 212–222 |
| 20 ↔ 22 | networkarena ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 3 (34-pg copy) | IXP 5: 202–221 |
| 19 ↔ 22 | spatulameow ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 9 (34-pg copy) | IXP 5: 192–221 |
| 4 ↔ 32 | bevo_baddies ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 12 (34-pg copy) | IXP 0: 41–322 |
| 2 ↔ 32 | LAN Lords ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 4 / 1 (34-pg copy) | IXP 0: 21–322 |
| 30 ↔ 32 | Rapid Otters ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 4 / 2 (34-pg copy) | IXP 7: 301–321; IXP 0: 302–322 |
| 31 ↔ 32 | Stray Lanterns ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 22 / 2 (34-pg copy) | IXP 7: 311–321; IXP 0: 312–322 |
| 3 ↔ 32 | 123455 ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 22 / 9 (34-pg copy) | IXP 0: 31–322 |

## Pending offer links — not signed connections

| Offer ID | AS pair | Other team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 885 | 13 ↔ 14 | Net_doesnt_work | peer | out | peer | False |
| 1123 | 13 ↔ 15 | jknetwork | backup | out | YOU BUY | True |

## Installed cross-ring links

These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. The faint background diameters in the saved map drawing are not evidence of installed links.

| Owner AS | Team | Hardware | Since round | Endpoints |
| --- | --- | --- | --- | --- |
| 18 | Lucky Comets | Link across the ring, microwave | 2 | IXP 4 → 0; internal 181–185; far-switch IXP attachments require agreements |
| 5 | Toyotathon | Link across the ring, ordinary | 2 | IXP 1 → 5; internal 51–55; far-switch IXP attachments require agreements |

## Physical IXP attachments

Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; those links are not peer agreements.

| AS | Team | IXP | Switch | Attachment |
| --- | --- | --- | --- | --- |
| 1 | GPT 2 | 0 | 11 | base west hub |
| 1 | GPT 2 | 1 | 12 | base east hub |
| 2 | LAN Lords | 0 | 21 | base west hub |
| 2 | LAN Lords | 1 | 22 | base east hub |
| 3 | 123455 | 0 | 31 | base west hub |
| 3 | 123455 | 1 | 32 | base east hub |
| 4 | bevo_baddies | 0 | 41 | base west hub |
| 4 | bevo_baddies | 1 | 42 | base east hub |
| 5 | Toyotathon | 1 | 51 | base west hub |
| 5 | Toyotathon | 2 | 52 | base east hub |
| 5 | Toyotathon | 5 | 55 | cross_ring.ordinary |
| 6 | Bmobile | 1 | 61 | base west hub |
| 6 | Bmobile | 2 | 62 | base east hub |
| 7 | Burst Lanterns | 1 | 71 | base west hub |
| 7 | Burst Lanterns | 2 | 72 | base east hub |
| 8 | dinnyrob19 | 1 | 81 | base west hub |
| 8 | dinnyrob19 | 2 | 82 | base east hub |
| 9 | Claude 2 | 2 | 91 | base west hub |
| 9 | Claude 2 | 3 | 92 | base east hub |
| 10 | Anycast Badgers | 2 | 101 | base west hub |
| 10 | Anycast Badgers | 3 | 102 | base east hub |
| 11 | Network Champions | 2 | 111 | base west hub |
| 11 | Network Champions | 3 | 112 | base east hub |
| 12 | fastnetworkteam | 2 | 121 | base west hub |
| 12 | fastnetworkteam | 3 | 122 | base east hub |
| 13 | JalebiStreet | 3 | 131 | base west hub |
| 13 | JalebiStreet | 4 | 132 | base east hub |
| 14 | Net_doesnt_work | 3 | 141 | base west hub |
| 14 | Net_doesnt_work | 4 | 142 | base east hub |
| 15 | jknetwork | 3 | 151 | base west hub |
| 15 | jknetwork | 4 | 152 | base east hub |
| 16 | Stray Otters | 3 | 161 | base west hub |
| 16 | Stray Otters | 4 | 162 | base east hub |
| 17 | Claude 1 | 4 | 171 | base west hub |
| 17 | Claude 1 | 5 | 172 | base east hub |
| 18 | Lucky Comets | 4 | 181 | base west hub |
| 18 | Lucky Comets | 5 | 182 | base east hub |
| 18 | Lucky Comets | 0 | 185 | cross_ring.microwave |
| 19 | spatulameow | 4 | 191 | base west hub |
| 19 | spatulameow | 5 | 192 | base east hub |
| 20 | networkarena | 4 | 201 | base west hub |
| 20 | networkarena | 5 | 202 | base east hub |
| 21 | Lucky Herons | 5 | 211 | base west hub |
| 21 | Lucky Herons | 6 | 212 | base east hub |
| 22 | Packet Lanterns | 5 | 221 | base west hub |
| 22 | Packet Lanterns | 6 | 222 | base east hub |
| 23 | Anycast Owls | 5 | 231 | base west hub |
| 23 | Anycast Owls | 6 | 232 | base east hub |
| 24 | network | 5 | 241 | base west hub |
| 24 | network | 6 | 242 | base east hub |
| 25 | GPT 1 | 6 | 251 | base west hub |
| 25 | GPT 1 | 7 | 252 | base east hub |
| 26 | RedBull | 6 | 261 | base west hub |
| 26 | RedBull | 7 | 262 | base east hub |
| 27 | Silent Falcons | 6 | 271 | base west hub |
| 27 | Silent Falcons | 7 | 272 | base east hub |
| 28 | boneless | 6 | 281 | base west hub |
| 28 | boneless | 7 | 282 | base east hub |
| 29 | Jumbo Comets | 7 | 291 | base west hub |
| 29 | Jumbo Comets | 0 | 292 | base east hub |
| 30 | Rapid Otters | 7 | 301 | base west hub |
| 30 | Rapid Otters | 0 | 302 | base east hub |
| 31 | Stray Lanterns | 7 | 311 | base west hub |
| 31 | Stray Lanterns | 0 | 312 | base east hub |
| 32 | Lossless Pilots | 7 | 321 | base west hub |
| 32 | Lossless Pilots | 0 | 322 | base east hub |

Missing: the complete other-team agreement graph, actual port IDs, route announcements, unlisted installation placements, and some ledger transit contracts’ payer roles. These files do not reconstruct the earlier Round 1 cutoff.
