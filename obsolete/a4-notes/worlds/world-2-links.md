# World 2 — network links

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W2 | 2026-11-12T02:21:11-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-12T02:30:43-06:00`. Regenerating Markdown does not refresh the source observation.

[Seat map](world-2.md) · [All worlds](round2-links.md) · [Cost comparisons](cost-comparisons.md)

Source: [saved HTML](<../../../runs/a4-r1/NetworkArena Grid · Worlds2.html>), plus the [ledger transcription](../round-1-ledger-links.md). This is a Round 2 preparation snapshot. There are **22 known AS pairs** in 26 agreement evidence rows. Duplicate evidence and parallel contracts are retained; these are not counts of physical cables. Other teams’ unobserved agreements remain unknown.

## Our agreement links from the HTML

| AS pair | Teams | Kind | Our side | Count n | State | Rounds | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 29 ↔ 32 | JalebiStreet ↔ bevo_baddies | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–321; IXP 0: 292–322 |
| 29 ↔ 26 | JalebiStreet ↔ Rapid Otters | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–262 |
| 29 ↔ 31 | JalebiStreet ↔ Burst Lanterns | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–311; IXP 0: 292–312 |
| 29 ↔ 3 | JalebiStreet ↔ spatulameow | peer | peer | 1 | renews | R2 · renews | IXP 0: 292–31 |
| 29 ↔ 4 | JalebiStreet ↔ Stray Otters | peer | peer | 1 | renews | R2 · renews | IXP 0: 292–41 |
| 29 ↔ 28 | JalebiStreet ↔ network | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–282 |
| 29 ↔ 30 | JalebiStreet ↔ Anycast Badgers | peer | peer | 1 | renews | R2 · renews | IXP 7: 291–301; IXP 0: 292–302 |
| 29 ↔ 31 | JalebiStreet ↔ Burst Lanterns | peer | peer | 1 | starts | from R2 | IXP 7: 291–311; IXP 0: 292–312 |
| 29 ↔ 32 | JalebiStreet ↔ bevo_baddies | peer | peer | 1 | starts | from R2 | IXP 7: 291–321; IXP 0: 292–322 |
| 29 ↔ 2 | JalebiStreet ↔ Packet Lanterns | peer | peer | 1 | starts | from R2 | IXP 0: 292–21 |
| 29 ↔ 19 | JalebiStreet ↔ 123455 | transit | YOU BUY | 1 | starts | from R2 | IXP 0: 292–195 |
| 29 ↔ 14 | JalebiStreet ↔ RedBull | transit | YOU BUY | 1 | starts | from R2 | IXP 7: 291–145 |
| 29 ↔ 1 | JalebiStreet ↔ GPT 1 | peer | peer | 1 | starts | from R2 | IXP 0: 292–11 |
| 29 ↔ 25 | JalebiStreet ↔ GPT 2 | peer | peer | 1 | starts | from R2 | IXP 7: 291–252 |

The HTML does not include prices, caps, or refunds for these rows. Same-sector agreements can have endpoints at both IXPs; an endpoint pair is not a verified port number.

## Additional signed-link evidence from the ledger

Ledger party order does not identify the customer/provider. Known buyer → seller roles are shown only when independently evidenced by our saved map agreement; others remain unresolved.

Signed rows are historical evidence, not a complete active-agreement list. An unidentified cancellation may concern one shown or an older unlisted agreement. It is flagged on every potentially affected parallel contract; it does not prove all were cancelled.

| AS pair | Teams | Template | Transit buyer → seller | Rounds | Terms | Cap $/round | Status caveat | PDF page / row | Inferred IXP endpoints |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 32 ↔ 14 | bevo_baddies ↔ RedBull | transit | Unresolved | 2–2 | {"price": 0.8} | 300 | Signed evidence | 1 / 2 (35-pg copy) | IXP 7: 321–145 |
| 29 ↔ 19 | JalebiStreet ↔ 123455 | transit | JalebiStreet → 123455 | 2–2 | {"min_on_time": 0.7, "price": 0.85, "refund": 10} | 800 | Signed evidence | 1 / 4 (35-pg copy) | IXP 0: 292–195 |
| 26 ↔ 14 | Rapid Otters ↔ RedBull | transit | Unresolved | 2–2 | {"price": 0.9} | 400 | Signed evidence | 1 / 3 (34-pg copy) | IXP 7: 262–145 |
| 32 ↔ 2 | bevo_baddies ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 1 / 5 (34-pg copy) | IXP 0: 322–21 |
| 3 ↔ 2 | spatulameow ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 2 / 8 (34-pg copy) | IXP 0: 31–21; IXP 1: 32–22 |
| 2 ↔ 19 | Packet Lanterns ↔ 123455 | transit | Unresolved | 2–4 | {"min_on_time": 0.6, "price": 0.85, "refund": 50} | 800 | Signed evidence | 2 / 12 (34-pg copy) | IXP 0: 21–195 |
| 29 ↔ 2 | JalebiStreet ↔ Packet Lanterns | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 1 (34-pg copy) | IXP 0: 292–21 |
| 19 ↔ 14 | 123455 ↔ RedBull | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 3 (34-pg copy) | IXP 4: 191–142 |
| 20 ↔ 19 | Lossless Pilots ↔ 123455 | peering | — | 2–2 | {} | 0 | Signed evidence | 3 / 5 (34-pg copy) | IXP 4: 201–191; IXP 5: 202–192 |
| 16 ↔ 20 | networkarena ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 30 / 7 (34-pg copy) | IXP 4: 162–201 |
| 21 ↔ 20 | Lucky Herons ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 31 / 1 (34-pg copy) | IXP 5: 211–202 |
| 18 ↔ 20 | Bmobile ↔ Lossless Pilots | peering | — | 2–2 | {} | 0 | Signed evidence | 34 / 9 (34-pg copy) | IXP 4: 181–201; IXP 5: 182–202 |

## Pending offer links — not signed connections

| Offer ID | AS pair | Other team | Kind | Direction | Our side | Held |
| --- | --- | --- | --- | --- | --- | --- |
| 883 | 29 ↔ 27 | Silent Falcons | peer | out | peer | False |
| 1048 | 29 ↔ 31 | Burst Lanterns | backup | out | YOU BUY | True |

## Installed cross-ring links

These are owned physical extensions to a far IXP. They require agreements to exchange traffic with teams there. The faint background diameters in the saved map drawing are not evidence of installed links.

| Owner AS | Team | Hardware | Since round | Endpoints |
| --- | --- | --- | --- | --- |
| 14 | RedBull | Link across the ring, microwave | 2 | IXP 3 → 7; internal 141–145; far-switch IXP attachments require agreements |
| 19 | 123455 | Link across the ring, ordinary | 2 | IXP 4 → 0; internal 191–195; far-switch IXP attachments require agreements |

## Physical IXP attachments

Base attachments and switch IDs are inferred from the kit topology; cross-ring IXP placements come from the HTML. Sharing an IXP indicates a possible connection, not an active agreement. Every AS also has a Tier-1 link at each base hub under R4; those links are not peer agreements.

| AS | Team | IXP | Switch | Attachment |
| --- | --- | --- | --- | --- |
| 1 | GPT 1 | 0 | 11 | base west hub |
| 1 | GPT 1 | 1 | 12 | base east hub |
| 2 | Packet Lanterns | 0 | 21 | base west hub |
| 2 | Packet Lanterns | 1 | 22 | base east hub |
| 3 | spatulameow | 0 | 31 | base west hub |
| 3 | spatulameow | 1 | 32 | base east hub |
| 4 | Stray Otters | 0 | 41 | base west hub |
| 4 | Stray Otters | 1 | 42 | base east hub |
| 5 | Toyotathon | 1 | 51 | base west hub |
| 5 | Toyotathon | 2 | 52 | base east hub |
| 6 | LAN Lords | 1 | 61 | base west hub |
| 6 | LAN Lords | 2 | 62 | base east hub |
| 7 | Stray Lanterns | 1 | 71 | base west hub |
| 7 | Stray Lanterns | 2 | 72 | base east hub |
| 8 | boneless | 1 | 81 | base west hub |
| 8 | boneless | 2 | 82 | base east hub |
| 9 | Claude 1 | 2 | 91 | base west hub |
| 9 | Claude 1 | 3 | 92 | base east hub |
| 10 | Net_doesnt_work | 2 | 101 | base west hub |
| 10 | Net_doesnt_work | 3 | 102 | base east hub |
| 11 | Network Champions | 2 | 111 | base west hub |
| 11 | Network Champions | 3 | 112 | base east hub |
| 12 | dinnyrob19 | 2 | 121 | base west hub |
| 12 | dinnyrob19 | 3 | 122 | base east hub |
| 13 | Jumbo Comets | 3 | 131 | base west hub |
| 13 | Jumbo Comets | 4 | 132 | base east hub |
| 14 | RedBull | 3 | 141 | base west hub |
| 14 | RedBull | 4 | 142 | base east hub |
| 14 | RedBull | 7 | 145 | cross_ring.microwave |
| 15 | Anycast Owls | 3 | 151 | base west hub |
| 15 | Anycast Owls | 4 | 152 | base east hub |
| 16 | networkarena | 3 | 161 | base west hub |
| 16 | networkarena | 4 | 162 | base east hub |
| 17 | Claude 2 | 4 | 171 | base west hub |
| 17 | Claude 2 | 5 | 172 | base east hub |
| 18 | Bmobile | 4 | 181 | base west hub |
| 18 | Bmobile | 5 | 182 | base east hub |
| 19 | 123455 | 4 | 191 | base west hub |
| 19 | 123455 | 5 | 192 | base east hub |
| 19 | 123455 | 0 | 195 | cross_ring.ordinary |
| 20 | Lossless Pilots | 4 | 201 | base west hub |
| 20 | Lossless Pilots | 5 | 202 | base east hub |
| 21 | Lucky Herons | 5 | 211 | base west hub |
| 21 | Lucky Herons | 6 | 212 | base east hub |
| 22 | Lucky Comets | 5 | 221 | base west hub |
| 22 | Lucky Comets | 6 | 222 | base east hub |
| 23 | jknetwork | 5 | 231 | base west hub |
| 23 | jknetwork | 6 | 232 | base east hub |
| 24 | fastnetworkteam | 5 | 241 | base west hub |
| 24 | fastnetworkteam | 6 | 242 | base east hub |
| 25 | GPT 2 | 6 | 251 | base west hub |
| 25 | GPT 2 | 7 | 252 | base east hub |
| 26 | Rapid Otters | 6 | 261 | base west hub |
| 26 | Rapid Otters | 7 | 262 | base east hub |
| 27 | Silent Falcons | 6 | 271 | base west hub |
| 27 | Silent Falcons | 7 | 272 | base east hub |
| 28 | network | 6 | 281 | base west hub |
| 28 | network | 7 | 282 | base east hub |
| 29 | JalebiStreet | 7 | 291 | base west hub |
| 29 | JalebiStreet | 0 | 292 | base east hub |
| 30 | Anycast Badgers | 7 | 301 | base west hub |
| 30 | Anycast Badgers | 0 | 302 | base east hub |
| 31 | Burst Lanterns | 7 | 311 | base west hub |
| 31 | Burst Lanterns | 0 | 312 | base east hub |
| 32 | bevo_baddies | 7 | 321 | base west hub |
| 32 | bevo_baddies | 0 | 322 | base east hub |

Missing: the complete other-team agreement graph, actual port IDs, route announcements, unlisted installation placements, and some ledger transit contracts’ payer roles. These files do not reconstruct the earlier Round 1 cutoff.
