# World 1 — network links

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W1 | 2026-11-12T02:21:03-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.

[Seat map](world-1.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds1.html>), plus the [ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. There are **18 known AS pairs** in 19 agreement evidence rows. Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. Other teams’ unobserved agreements remain unknown.

## Our agreement links from the HTML

| AS pair | Teams | Kind | Our side | Count n | State | Rounds | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 5 ↔ 3 | JalebiStreet ↔ 123455 | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–32 |
| 5 ↔ 10 | JalebiStreet ↔ LAN Lords | peer | peer | 1 | renews | R2 · renews | IXP 2: 52–101 |
| 5 ↔ 6 | JalebiStreet ↔ Bmobile | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–61; IXP 2: 52–62 |
| 5 ↔ 7 | JalebiStreet ↔ Stray Lanterns | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–71; IXP 2: 52–72 |
| 5 ↔ 8 | JalebiStreet ↔ network | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–81; IXP 2: 52–82 |
| 5 ↔ 4 | JalebiStreet ↔ boneless | peer | peer | 1 | renews | R2 · renews | IXP 1: 51–42 |
| 5 ↔ 12 | JalebiStreet ↔ networkarena | peer | peer | 1 | starts | from R2 | IXP 2: 52–121 |
| 5 ↔ 9 | JalebiStreet ↔ Claude 2 | peer | peer | 1 | starts | from R2 | IXP 2: 52–91 |
| 5 ↔ 1 | JalebiStreet ↔ Claude 1 | peer | peer | 1 | starts | from R2 | IXP 1: 51–12 |

The HTML does not include prices, caps, or refunds for these rows. Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.

## Additional signed-link evidence from the ledger

Ledger party order does not identify the customer/provider. Known buyer → seller roles are shown only when independently evidenced by our saved map agreement; others remain unresolved.

Signed rows are historical evidence, not a complete active-agreement list. An unidentified cancellation may concern one shown or an older unlisted agreement. It is flagged on every potentially affected parallel contract; it does not prove all were cancelled.

| AS pair | Teams | Template | Transit buyer → seller | Rounds | Terms | Cap $/round | Status caveat | PDF page / row | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 28 ↔ 22 | bevo_baddies ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 1 / 6 (34-pg copy) | IXP 6: 281–222 |
| 23 ↔ 22 | jknetwork ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 2 (34-pg copy) | IXP 5: 231–221; IXP 6: 232–222 |
| 24 ↔ 22 | dinnyrob19 ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 5 (34-pg copy) | IXP 5: 241–221; IXP 6: 242–222 |
| 19 ↔ 22 | spatulameow ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 7 (34-pg copy) | IXP 5: 192–221 |
| 23 ↔ 18 | jknetwork ↔ RedBull | transit | Unresolved | 2–2 | {"price": 0.8} | 400 | Signed evidence | 3 / 2 (34-pg copy) | IXP 5: 231–182 |
| 14 ↔ 27 | Rapid Otters ↔ Network Champions | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 4 (34-pg copy) | IXP 7: 145–272 |
| 28 ↔ 14 | bevo_baddies ↔ Rapid Otters | transit | Unresolved | 2–2 | {"price": 0.5} | 300 | Cancellation ambiguous; see ledger | 3 / 6 (34-pg copy) | IXP 7: 282–145 |
| 14 ↔ 32 | Rapid Otters ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 7 (34-pg copy) | IXP 7: 145–321 |
| 14 ↔ 31 | Rapid Otters ↔ Burst Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 8 (34-pg copy) | IXP 7: 145–311 |
| 14 ↔ 28 | Rapid Otters ↔ bevo_baddies | peering | — | 2–2 | {} | 0 | Cancellation ambiguous; see ledger | 4 / 3 (34-pg copy) | IXP 7: 145–282 |

## Pending offer links — not signed connections

| Offer ID | AS pair | Other team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 876 | 5 ↔ 2 | Anycast Badgers | peer | out | peer | False |
| 879 | 5 ↔ 11 | Silent Falcons | peer | out | peer | False |
| 919 | 5 ↔ 7 | Stray Lanterns | backup | out | YOU BUY | True |
| 923 | 5 ↔ 7 | Stray Lanterns | backup | out | YOU SELL | True |
| 1122 | 5 ↔ 1 | Claude 1 | transit | out | YOU BUY | True |
| 1124 | 5 ↔ 1 | Claude 1 | backup | out | YOU SELL | True |

## Installed cross-ring links

These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. The faint background diameters in the saved map drawing are not evidence of installed links.

| Owner AS | Team | Hardware | Since round | Endpoints |
| --- | --- | --- | --- | --- |
| 14 | Rapid Otters | Link across the ring, microwave | 2 | IXP 3 → 7; internal 141–145; far-switch IXP attachments require agreements |
| 3 | 123455 | Link across the ring, ordinary | 2 | IXP 0 → 4; internal 31–35; far-switch IXP attachments require agreements |

## Physical IXP attachments

Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; those links are not peer agreements.

| AS | Team | IXP | Switch | Attachment |
| --- | --- | --- | --- | --- |
| 1 | Claude 1 | 0 | 11 | base west hub |
| 1 | Claude 1 | 1 | 12 | base east hub |
| 2 | Anycast Badgers | 0 | 21 | base west hub |
| 2 | Anycast Badgers | 1 | 22 | base east hub |
| 3 | 123455 | 0 | 31 | base west hub |
| 3 | 123455 | 1 | 32 | base east hub |
| 3 | 123455 | 4 | 35 | cross_ring.ordinary |
| 4 | boneless | 0 | 41 | base west hub |
| 4 | boneless | 1 | 42 | base east hub |
| 5 | JalebiStreet | 1 | 51 | base west hub |
| 5 | JalebiStreet | 2 | 52 | base east hub |
| 6 | Bmobile | 1 | 61 | base west hub |
| 6 | Bmobile | 2 | 62 | base east hub |
| 7 | Stray Lanterns | 1 | 71 | base west hub |
| 7 | Stray Lanterns | 2 | 72 | base east hub |
| 8 | network | 1 | 81 | base west hub |
| 8 | network | 2 | 82 | base east hub |
| 9 | Claude 2 | 2 | 91 | base west hub |
| 9 | Claude 2 | 3 | 92 | base east hub |
| 10 | LAN Lords | 2 | 101 | base west hub |
| 10 | LAN Lords | 3 | 102 | base east hub |
| 11 | Silent Falcons | 2 | 111 | base west hub |
| 11 | Silent Falcons | 3 | 112 | base east hub |
| 12 | networkarena | 2 | 121 | base west hub |
| 12 | networkarena | 3 | 122 | base east hub |
| 13 | Toyotathon | 3 | 131 | base west hub |
| 13 | Toyotathon | 4 | 132 | base east hub |
| 14 | Rapid Otters | 3 | 141 | base west hub |
| 14 | Rapid Otters | 4 | 142 | base east hub |
| 14 | Rapid Otters | 7 | 145 | cross_ring.microwave |
| 15 | Anycast Owls | 3 | 151 | base west hub |
| 15 | Anycast Owls | 4 | 152 | base east hub |
| 16 | Stray Otters | 3 | 161 | base west hub |
| 16 | Stray Otters | 4 | 162 | base east hub |
| 17 | GPT 2 | 4 | 171 | base west hub |
| 17 | GPT 2 | 5 | 172 | base east hub |
| 18 | RedBull | 4 | 181 | base west hub |
| 18 | RedBull | 5 | 182 | base east hub |
| 19 | spatulameow | 4 | 191 | base west hub |
| 19 | spatulameow | 5 | 192 | base east hub |
| 20 | fastnetworkteam | 4 | 201 | base west hub |
| 20 | fastnetworkteam | 5 | 202 | base east hub |
| 21 | Jumbo Comets | 5 | 211 | base west hub |
| 21 | Jumbo Comets | 6 | 212 | base east hub |
| 22 | Packet Lanterns | 5 | 221 | base west hub |
| 22 | Packet Lanterns | 6 | 222 | base east hub |
| 23 | jknetwork | 5 | 231 | base west hub |
| 23 | jknetwork | 6 | 232 | base east hub |
| 24 | dinnyrob19 | 5 | 241 | base west hub |
| 24 | dinnyrob19 | 6 | 242 | base east hub |
| 25 | GPT 1 | 6 | 251 | base west hub |
| 25 | GPT 1 | 7 | 252 | base east hub |
| 26 | Lucky Comets | 6 | 261 | base west hub |
| 26 | Lucky Comets | 7 | 262 | base east hub |
| 27 | Network Champions | 6 | 271 | base west hub |
| 27 | Network Champions | 7 | 272 | base east hub |
| 28 | bevo_baddies | 6 | 281 | base west hub |
| 28 | bevo_baddies | 7 | 282 | base east hub |
| 29 | Lucky Herons | 7 | 291 | base west hub |
| 29 | Lucky Herons | 0 | 292 | base east hub |
| 30 | Net_doesnt_work | 7 | 301 | base west hub |
| 30 | Net_doesnt_work | 0 | 302 | base east hub |
| 31 | Burst Lanterns | 7 | 311 | base west hub |
| 31 | Burst Lanterns | 0 | 312 | base east hub |
| 32 | Lossless Pilots | 7 | 321 | base west hub |
| 32 | Lossless Pilots | 0 | 322 | base east hub |

Missing: the complete other-team agreement graph, actual port IDs, route announcements, unlisted installation placements, and some ledger transit contracts’ payer roles. These files do not reconstruct the earlier Round 1 cutoff.
