# World 4 — network links

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W4 | 2026-11-12T02:21:28-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.

[Seat map](world-4.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds4.html>), plus the [ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. There are **22 known AS pairs** in 22 agreement evidence rows. Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. Other teams’ unobserved agreements remain unknown.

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
| 13 ↔ 17 | JalebiStreet ↔ GPT 1 | peer | peer | 1 | starts | from R2 | IXP 4: 132–171 |
| 13 ↔ 9 | JalebiStreet ↔ GPT 2 | peer | peer | 1 | starts | from R2 | IXP 3: 131–92 |

The HTML does not include prices, caps, or refunds for these rows. Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.

## Additional signed-link evidence from the ledger

Ledger party order does not identify the customer/provider. Known buyer → seller roles are shown only when independently evidenced by our saved map agreement; others remain unresolved.

Signed rows are historical evidence, not a complete active-agreement list. An unidentified cancellation may concern one shown or an older unlisted agreement. It is flagged on every potentially affected parallel contract; it does not prove all were cancelled.

| AS pair | Teams | Template | Transit buyer → seller | Rounds | Terms | Cap $/round | Status caveat | PDF page / row | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 3 ↔ 6 | spatulameow ↔ RedBull | transit | Unresolved | 2–2 | {"price": 1.0} | 600 | Signed evidence | 1 / 1 (35-pg copy) | IXP 1: 32–61 |
| 31 ↔ 30 | Burst Lanterns ↔ LAN Lords | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 1 (35-pg copy) | IXP 7: 311–301; IXP 0: 312–302 |
| 6 ↔ 18 | RedBull ↔ Rapid Otters | transit | Unresolved | 2–2 | {"price": 0.9} | 400 | Signed evidence | 1 / 2 (34-pg copy) | IXP 5: 65–182 |
| 31 ↔ 26 | Burst Lanterns ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 1 (34-pg copy) | IXP 7: 311–262 |
| 24 ↔ 26 | networkarena ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 4 (34-pg copy) | IXP 6: 242–261 |
| 30 ↔ 26 | LAN Lords ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 6 (34-pg copy) | IXP 7: 301–262 |
| 23 ↔ 26 | jknetwork ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 10 (34-pg copy) | IXP 6: 232–261 |
| 28 ↔ 26 | Lossless Pilots ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 11 (34-pg copy) | IXP 6: 281–261; IXP 7: 282–262 |
| 23 ↔ 28 | jknetwork ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 9 (34-pg copy) | IXP 6: 232–281 |
| 31 ↔ 28 | Burst Lanterns ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 10 (34-pg copy) | IXP 7: 311–282 |
| 24 ↔ 28 | networkarena ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 11 (34-pg copy) | IXP 6: 242–281 |

## Pending offer links — not signed connections

| Offer ID | AS pair | Other team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 1125 | 13 ↔ 15 | Anycast Owls | backup | out | YOU BUY | True |
| 1126 | 13 ↔ 15 | Anycast Owls | backup | out | YOU SELL | True |
| 1136 | 13 ↔ 18 | Rapid Otters | transit | out | YOU BUY | True |

## Installed cross-ring links

These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. The faint background diameters in the saved map drawing are not evidence of installed links.

| Owner AS | Team | Hardware | Since round | Endpoints |
| --- | --- | --- | --- | --- |
| 6 | RedBull | Link across the ring, microwave | 2 | IXP 1 → 5; internal 61–65; far-switch IXP attachments require agreements |
| 21 | Toyotathon | Link across the ring, ordinary | 2 | IXP 5 → 1; internal 211–215; far-switch IXP attachments require agreements |

## Physical IXP attachments

Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; those links are not peer agreements.

| AS | Team | IXP | Switch | Attachment |
| --- | --- | --- | --- | --- |
| 1 | Claude 2 | 0 | 11 | base west hub |
| 1 | Claude 2 | 1 | 12 | base east hub |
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
| 9 | GPT 2 | 2 | 91 | base west hub |
| 9 | GPT 2 | 3 | 92 | base east hub |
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
| 17 | GPT 1 | 4 | 171 | base west hub |
| 17 | GPT 1 | 5 | 172 | base east hub |
| 18 | Rapid Otters | 4 | 181 | base west hub |
| 18 | Rapid Otters | 5 | 182 | base east hub |
| 19 | 123455 | 4 | 191 | base west hub |
| 19 | 123455 | 5 | 192 | base east hub |
| 20 | dinnyrob19 | 4 | 201 | base west hub |
| 20 | dinnyrob19 | 5 | 202 | base east hub |
| 21 | Toyotathon | 5 | 211 | base west hub |
| 21 | Toyotathon | 6 | 212 | base east hub |
| 21 | Toyotathon | 1 | 215 | cross_ring.ordinary |
| 22 | Anycast Badgers | 5 | 221 | base west hub |
| 22 | Anycast Badgers | 6 | 222 | base east hub |
| 23 | jknetwork | 5 | 231 | base west hub |
| 23 | jknetwork | 6 | 232 | base east hub |
| 24 | networkarena | 5 | 241 | base west hub |
| 24 | networkarena | 6 | 242 | base east hub |
| 25 | Claude 1 | 6 | 251 | base west hub |
| 25 | Claude 1 | 7 | 252 | base east hub |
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

Missing: the complete other-team agreement graph, actual port IDs, route announcements, unlisted installation placements, and some ledger transit contracts’ payer roles. These files do not reconstruct the earlier Round 1 cutoff.
