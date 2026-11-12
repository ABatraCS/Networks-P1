# Round 1 links and subsequent ledger evidence

**Snapshot timing (America/Chicago):** the local ledger PDF was last modified **2026-11-11 23:34:48 CST (UTC−06:00)**. The world HTML files were last modified **2026-11-11 23:37:47–23:38:05 CST**; see [per-world timestamps](worlds/seat-index.md). These file times are capture-time proxies, not authoritative server timestamps. Hardware placements and agreements may have changed afterward; this document is a saved observation, not current inventory.

The 34-page local ledger PDF does **not** contain Round 1 agreement history. Its visible entries span November 11, 2026, 20:00–23:01 Central, after the published November 10 Round 1 cutoff. Every signed row starts Round 2. This evidence must not be added to the Round 1 simulation as if it existed then.

All 34 pages were rendered and visually inspected: the body is rasterized, so `pdftotext -layout` extracts only navigation/footer text. This transcription retains all **38 signed rows (32 peering, 6 transit)** and **80 auction awards**. Intermediate bids/outbids were inspected but omitted from the tables. No offer, installation, sale, cancellation or payment rows appear in this PDF. Its ending is not the beginning of the game: older rows are missing.

Sources: [ledger PDF](../runs/a4-r1/NetworkArena%20Grid%20%C2%B7%20Ledger.pdf), [machine-readable evidence](../tools/a4_round1/ledger_links.json), Round 1 statements/log-derived `ports.csv` and `routes_offered.csv`, and the four locally saved `Worlds1.html`–`Worlds4.html` files (`script#mapdata`). The saved world pages describe Round 2: all 128 seat/name mappings are recovered there, along with our agreement statuses and installed hardware. They do not expose every other team’s preexisting agreements. Hashes and exact source paths are in the JSON.

Companion references: [all team seats and four world Markdown conversions](worlds/seat-index.md),
[known physical endpoints](worlds/round2-links.md), and
[numerical cost comparisons](worlds/cost-comparisons.md), including the newly
supplied W4 meters' observed $0.50/Mb effective transit rate. That observed rate
does not recover the signed contract's full terms.

## Round 1 observed links

These are deduplicated neighboring-AS relationships from the complete decoded border inventories, not a reconstruction of all agreements in the world. Multiple physical border ports can serve one relationship. A `peer` relationship does not establish free peering; a missing payment does not establish a zero price. Prices, signed caps and term lengths are unavailable from these records. Names below are joined from the later saved world maps; seats are fixed by the rules.

| World | Our AS | Neighbor | Relationship to us | Border switch:port | Offered prefixes |
|---|---:|---|---|---|---:|
| W1 | 5 | AS3 123455 | peer | 51:3 | 2 |
| W1 | 5 | AS4 boneless | peer | 51:4 | 2 |
| W1 | 5 | AS6 Bmobile | peer | 51:5, 52:3 | 2 |
| W1 | 5 | AS7 Stray Lanterns | peer | 51:6, 52:4 | 2 |
| W1 | 5 | AS8 network | peer | 51:7, 52:5 | 2 |
| W1 | 5 | AS10 LAN Lords | peer | 52:6 | 2 |
| W1 | 5 | AS100 Tier-1 | tier1 | 51:2, 52:2 | 1 |
| W2 | 29 | AS3 spatulameow | peer | 292:3 | 2 |
| W2 | 29 | AS4 Stray Otters | peer | 292:4 | 2 |
| W2 | 29 | AS26 Rapid Otters | peer | 291:3 | 2 |
| W2 | 29 | AS28 network | peer | 291:4 | 2 |
| W2 | 29 | AS30 Anycast Badgers | peer | 291:5, 292:5 | 2 |
| W2 | 29 | AS31 Burst Lanterns | peer | 291:6, 292:6 | 2 |
| W2 | 29 | AS32 bevo_baddies | peer | 291:7, 292:7 | 2 |
| W2 | 29 | AS100 Tier-1 | tier1 | 291:2, 292:2 | 1 |
| W3 | 13 | AS10 Anycast Badgers | peer | 131:3 | 2 |
| W3 | 13 | AS11 Network Champions | peer | 131:4 | 2 |
| W3 | 13 | AS12 fastnetworkteam | peer | 131:5 | 2 |
| W3 | 13 | AS15 jknetwork | peer | 131:6, 132:3 | 2 |
| W3 | 13 | AS16 Stray Otters | peer | 131:7, 132:4 | 2 |
| W3 | 13 | AS18 Lucky Comets | peer | 132:5 | 2 |
| W3 | 13 | AS19 spatulameow | peer | 132:6 | 2 |
| W3 | 13 | AS100 Tier-1 | tier1 | 131:2, 132:2 | 1 |
| W4 | 13 | AS10 Bmobile | peer | 131:3 | 2 |
| W4 | 13 | AS11 Network Champions | peer | 131:4 | 2 |
| W4 | 13 | AS12 Stray Otters | peer | 131:5 | 2 |
| W4 | 13 | AS14 Lucky Comets | peer | 131:6, 132:3 | 2 |
| W4 | 13 | AS15 Anycast Owls | peer | 131:7, 132:4 | 2 |
| W4 | 13 | AS16 boneless | peer | 131:8, 132:5 | 2 |
| W4 | 13 | AS18 Rapid Otters | peer | 132:6 | 2 |
| W4 | 13 | AS19 123455 | customer | 132:7 | 2 |
| W4 | 13 | AS20 dinnyrob19 | peer | 132:8 | 2 |
| W4 | 13 | AS100 Tier-1 | tier1 | 131:2, 132:2 | 1 |

W4 AS19 (123455) is our transit customer in Round 1; the saved W4 page independently labels the renewing deal `YOU SELL`. Its price is still unknown. Tier-1 is a physical/default route, not a negotiated agreement; the local provisional rules specify $1.50/Mb in both directions. The original statements establish the actual Round 1 Tier-1 fees.

## Signed ledger agreements for Round 2

Each row is a signed agreement, not an offer. `a ↔ b` preserves the displayed order: the PDF does not identify which party buys transit. AS identities are resolved from the saved maps, but that does not resolve transit direction. R2–R2 terms normally renew under R19 unless declined; later changes are outside this snapshot. The W1 Rapid Otters/bevo_baddies peering and transit rows are distinct and both retained.

Peering has terms `{}` and cap $0 in every listed row. For transit, let M be total metered Mb crossing in both directions and q the on-time byte fraction. The supplied transit template charges the customer `price × M`, subtracts the stated refund when M > 0 and q is strictly below `min_on_time`, then the platform clamps the result to the signed symmetric cap. Refunds are off when omitted. These are contractual dollar amounts, separate from hardware credits. Actual payments require meter readings and payer direction.

### World 1

| Signed Nov 11 CT | Parties (AS) | Template | Terms | Cap $/round | Rounds | PDF page:row |
|---|---|---|---|---:|---|---|
| 22:55 | bevo_baddies (28) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 1:6 |
| 22:55 | jknetwork (23) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 2:2 |
| 22:55 | dinnyrob19 (24) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 2:5 |
| 22:55 | spatulameow (19) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 2:7 |
| 22:52 | jknetwork (23) ↔ RedBull (18) | transit | `{"price": 0.8}` | 400 | 2–2 | 3:2 |
| 22:15 | Rapid Otters (14) ↔ Network Champions (27) | peering | `{}` | 0 | 2–2 | 3:4 |
| 22:14 | bevo_baddies (28) ↔ Rapid Otters (14) | transit | `{"price": 0.5}` | 300 | 2–2 | 3:6 |
| 21:14 | Rapid Otters (14) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 3:7 |
| 21:11 | Rapid Otters (14) ↔ Burst Lanterns (31) | peering | `{}` | 0 | 2–2 | 3:8 |
| 20:42 | Rapid Otters (14) ↔ bevo_baddies (28) | peering | `{}` | 0 | 2–2 | 4:3 |

### World 2

| Signed Nov 11 CT | Parties (AS) | Template | Terms | Cap $/round | Rounds | PDF page:row |
|---|---|---|---|---:|---|---|
| 23:01 | Rapid Otters (26) ↔ RedBull (14) | transit | `{"price": 0.9}` | 400 | 2–2 | 1:3 |
| 22:55 | bevo_baddies (32) ↔ Packet Lanterns (2) | peering | `{}` | 0 | 2–2 | 1:5 |
| 22:55 | spatulameow (3) ↔ Packet Lanterns (2) | peering | `{}` | 0 | 2–2 | 2:8 |
| 22:55 | Packet Lanterns (2) ↔ 123455 (19) | transit | `{"min_on_time": 0.6, "price": 0.85, "refund": 50}` | 800 | 2–4 | 2:12 |
| 22:55 | JalebiStreet (29) ↔ Packet Lanterns (2) | peering | `{}` | 0 | 2–2 | 3:1 |
| 22:41 | 123455 (19) ↔ RedBull (14) | peering | `{}` | 0 | 2–2 | 3:3 |
| 22:14 | Lossless Pilots (20) ↔ 123455 (19) | peering | `{}` | 0 | 2–2 | 3:5 |
| 20:01 | networkarena (16) ↔ Lossless Pilots (20) | peering | `{}` | 0 | 2–2 | 30:7 |
| 20:01 | Lucky Herons (21) ↔ Lossless Pilots (20) | peering | `{}` | 0 | 2–2 | 31:1 |
| 20:00 | Bmobile (18) ↔ Lossless Pilots (20) | peering | `{}` | 0 | 2–2 | 34:9 |

### World 3

| Signed Nov 11 CT | Parties (AS) | Template | Terms | Cap $/round | Rounds | PDF page:row |
|---|---|---|---|---:|---|---|
| 23:01 | 123455 (3) ↔ Rapid Otters (30) | transit | `{"min_on_time": 0.7, "price": 0.5, "refund": 20}` | 300 | 2–2 | 1:1 |
| 22:56 | Lucky Herons (21) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 1:4 |
| 22:55 | networkarena (20) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 2:3 |
| 22:55 | spatulameow (19) ↔ Packet Lanterns (22) | peering | `{}` | 0 | 2–2 | 2:9 |
| 21:10 | bevo_baddies (4) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 3:12 |
| 21:10 | LAN Lords (2) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 4:1 |
| 21:07 | Rapid Otters (30) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 4:2 |
| 20:06 | Stray Lanterns (31) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 22:2 |
| 20:06 | 123455 (3) ↔ Lossless Pilots (32) | peering | `{}` | 0 | 2–2 | 22:9 |

### World 4

| Signed Nov 11 CT | Parties (AS) | Template | Terms | Cap $/round | Rounds | PDF page:row |
|---|---|---|---|---:|---|---|
| 23:01 | RedBull (6) ↔ Rapid Otters (18) | transit | `{"price": 0.9}` | 400 | 2–2 | 1:2 |
| 22:55 | Burst Lanterns (31) ↔ Packet Lanterns (26) | peering | `{}` | 0 | 2–2 | 2:1 |
| 22:55 | networkarena (24) ↔ Packet Lanterns (26) | peering | `{}` | 0 | 2–2 | 2:4 |
| 22:55 | LAN Lords (30) ↔ Packet Lanterns (26) | peering | `{}` | 0 | 2–2 | 2:6 |
| 22:55 | jknetwork (23) ↔ Packet Lanterns (26) | peering | `{}` | 0 | 2–2 | 2:10 |
| 22:55 | Lossless Pilots (28) ↔ Packet Lanterns (26) | peering | `{}` | 0 | 2–2 | 2:11 |
| 21:11 | jknetwork (23) ↔ Lossless Pilots (28) | peering | `{}` | 0 | 2–2 | 3:9 |
| 21:11 | Burst Lanterns (31) ↔ Lossless Pilots (28) | peering | `{}` | 0 | 2–2 | 3:10 |
| 21:11 | networkarena (24) ↔ Lossless Pilots (28) | peering | `{}` | 0 | 2–2 | 3:11 |

## Hardware cost comparisons: Auction 1 awards

All awards are after Round 1. Each row is one unit; credits are paid to acquire it. “Shown installed” joins the matching owner/item to the later saved map, where every installation has `since: 2`; it is not a claim that it was installed at the award time. “Not shown” means no matching installation in that map snapshot. There are 20 awards per world in this PDF: four each of second cable, repair crew, private interconnect, buffer and program memory. Cross-ring award prices are absent even where the maps show installed links.

JalebiStreet’s visible purchases total W1 **41 cr**, W2 **16 cr**, W3 **16 cr**, W4 **15 cr**. These are world-specific totals; credits cannot be pooled across worlds. Its second cable is shown installed in all four maps and its program-memory upgrade in W1. Its private interconnects and W1 buffer are not shown installed.

### World 1 awards

| Owner (AS) | Item | Credits | Award CT | Shown installed from R2 | PDF page:row |
|---|---|---:|---|---|---|
| dinnyrob19 (24) | second_cable | 17 | 20:18 | Yes | 4:12 |
| Toyotathon (13) | second_cable | 17 | 20:18 | Not shown | 5:1 |
| Anycast Badgers (2) | second_cable | 18 | 20:18 | Not shown | 5:2 |
| JalebiStreet (5) | second_cable | 19 | 20:18 | Yes | 5:3 |
| LAN Lords (10) | upgrades.buffer | 13 | 20:17 | Not shown | 6:4 |
| JalebiStreet (5) | upgrades.buffer | 13 | 20:17 | Not shown | 6:5 |
| Anycast Badgers (2) | upgrades.buffer | 13 | 20:17 | Not shown | 6:6 |
| Toyotathon (13) | upgrades.buffer | 13 | 20:17 | Not shown | 6:7 |
| Anycast Badgers (2) | private_interconnect | 5 | 20:15 | Not shown | 10:2 |
| JalebiStreet (5) | private_interconnect | 5 | 20:15 | Not shown | 10:3 |
| LAN Lords (10) | private_interconnect | 6 | 20:15 | Not shown | 10:4 |
| 123455 (3) | private_interconnect | 6 | 20:15 | Not shown | 10:5 |
| dinnyrob19 (24) | repair_crew | 74 | 20:15 | Yes | 10:6 |
| Bmobile (6) | repair_crew | 75 | 20:15 | Yes | 10:7 |
| bevo_baddies (28) | repair_crew | 76 | 20:15 | Yes | 10:8 |
| networkarena (12) | repair_crew | 76 | 20:15 | Yes | 10:9 |
| JalebiStreet (5) | upgrades.program_memory | 4 | 20:10 | Yes | 17:1 |
| LAN Lords (10) | upgrades.program_memory | 5 | 20:10 | Yes | 17:2 |
| Anycast Badgers (2) | upgrades.program_memory | 6 | 20:10 | Not shown | 17:3 |
| Network Champions (27) | upgrades.program_memory | 13 | 20:10 | Yes | 17:4 |

### World 2 awards

| Owner (AS) | Item | Credits | Award CT | Shown installed from R2 | PDF page:row |
|---|---|---:|---|---|---|
| Bmobile (18) | repair_crew | 89 | 20:17 | Yes | 6:8 |
| Rapid Otters (26) | repair_crew | 92 | 20:17 | Yes | 6:9 |
| bevo_baddies (32) | repair_crew | 94 | 20:17 | Yes | 6:10 |
| networkarena (16) | repair_crew | 97 | 20:17 | Yes | 6:11 |
| JalebiStreet (29) | private_interconnect | 4 | 20:15 | Not shown | 9:10 |
| 123455 (19) | private_interconnect | 4 | 20:15 | Not shown | 9:11 |
| Anycast Badgers (30) | private_interconnect | 4 | 20:15 | Not shown | 9:12 |
| LAN Lords (6) | private_interconnect | 5 | 20:15 | Not shown | 10:1 |
| JalebiStreet (29) | second_cable | 12 | 20:15 | Yes | 11:2 |
| dinnyrob19 (12) | second_cable | 13 | 20:15 | Yes | 11:3 |
| Stray Lanterns (7) | second_cable | 13 | 20:15 | Not shown | 11:4 |
| Toyotathon (5) | second_cable | 13 | 20:15 | Not shown | 11:5 |
| Anycast Badgers (30) | upgrades.program_memory | 3 | 20:10 | Not shown | 16:8 |
| 123455 (19) | upgrades.program_memory | 3 | 20:10 | Not shown | 16:9 |
| boneless (8) | upgrades.program_memory | 3 | 20:10 | Not shown | 16:10 |
| LAN Lords (6) | upgrades.program_memory | 3 | 20:10 | Yes | 16:11 |
| boneless (8) | upgrades.buffer | 6 | 20:10 | Not shown | 18:2 |
| Network Champions (11) | upgrades.buffer | 6 | 20:10 | Yes | 18:3 |
| LAN Lords (6) | upgrades.buffer | 7 | 20:10 | Not shown | 18:4 |
| Toyotathon (5) | upgrades.buffer | 7 | 20:10 | Not shown | 18:5 |

### World 3 awards

| Owner (AS) | Item | Credits | Award CT | Shown installed from R2 | PDF page:row |
|---|---|---:|---|---|---|
| networkarena (20) | repair_crew | 89 | 20:18 | Yes | 4:8 |
| bevo_baddies (4) | repair_crew | 92 | 20:18 | Yes | 4:9 |
| Bmobile (6) | repair_crew | 94 | 20:18 | Yes | 4:10 |
| Rapid Otters (30) | repair_crew | 96 | 20:18 | Yes | 4:11 |
| JalebiStreet (13) | second_cable | 12 | 20:17 | Yes | 6:12 |
| Stray Lanterns (31) | second_cable | 12 | 20:17 | Not shown | 7:1 |
| LAN Lords (2) | second_cable | 12 | 20:17 | Yes | 7:2 |
| dinnyrob19 (8) | second_cable | 12 | 20:17 | Yes | 7:3 |
| networkarena (20) | upgrades.program_memory | 3 | 20:10 | Yes | 16:4 |
| Anycast Badgers (10) | upgrades.program_memory | 3 | 20:10 | Not shown | 16:5 |
| boneless (28) | upgrades.program_memory | 3 | 20:10 | Not shown | 16:6 |
| LAN Lords (2) | upgrades.program_memory | 3 | 20:10 | Yes | 16:7 |
| Burst Lanterns (7) | upgrades.buffer | 7 | 20:10 | Not shown | 17:9 |
| LAN Lords (2) | upgrades.buffer | 7 | 20:10 | Not shown | 17:10 |
| Anycast Badgers (10) | upgrades.buffer | 7 | 20:10 | Not shown | 17:11 |
| Toyotathon (5) | upgrades.buffer | 7 | 20:10 | Not shown | 18:1 |
| LAN Lords (2) | private_interconnect | 3 | 20:10 | Not shown | 18:10 |
| JalebiStreet (13) | private_interconnect | 4 | 20:10 | Not shown | 18:11 |
| 123455 (3) | private_interconnect | 4 | 20:10 | Not shown | 18:12 |
| Anycast Badgers (10) | private_interconnect | 4 | 20:10 | Not shown | 19:1 |

### World 4 awards

| Owner (AS) | Item | Credits | Award CT | Shown installed from R2 | PDF page:row |
|---|---|---:|---|---|---|
| networkarena (24) | repair_crew | 89 | 20:18 | Yes | 4:4 |
| bevo_baddies (8) | repair_crew | 92 | 20:18 | Yes | 4:5 |
| Rapid Otters (18) | repair_crew | 92 | 20:18 | Yes | 4:6 |
| Bmobile (10) | repair_crew | 94 | 20:18 | Yes | 4:7 |
| networkarena (24) | upgrades.program_memory | 3 | 20:15 | Yes | 9:6 |
| jknetwork (23) | upgrades.program_memory | 3 | 20:15 | Yes | 9:7 |
| Anycast Badgers (22) | upgrades.program_memory | 3 | 20:15 | Not shown | 9:8 |
| LAN Lords (30) | upgrades.program_memory | 3 | 20:15 | Yes | 9:9 |
| Anycast Badgers (22) | second_cable | 11 | 20:15 | Not shown | 10:10 |
| JalebiStreet (13) | second_cable | 11 | 20:15 | Yes | 10:11 |
| Stray Lanterns (7) | second_cable | 12 | 20:15 | Not shown | 10:12 |
| dinnyrob19 (20) | second_cable | 12 | 20:15 | Yes | 11:1 |
| Toyotathon (21) | upgrades.buffer | 5 | 20:10 | Not shown | 17:5 |
| LAN Lords (30) | upgrades.buffer | 6 | 20:10 | Not shown | 17:6 |
| Anycast Badgers (22) | upgrades.buffer | 6 | 20:10 | Not shown | 17:7 |
| Network Champions (11) | upgrades.buffer | 6 | 20:10 | Yes | 17:8 |
| LAN Lords (30) | private_interconnect | 3 | 20:10 | Not shown | 18:6 |
| JalebiStreet (13) | private_interconnect | 4 | 20:10 | Not shown | 18:7 |
| 123455 (19) | private_interconnect | 4 | 20:10 | Not shown | 18:8 |
| Anycast Badgers (22) | private_interconnect | 4 | 20:10 | Not shown | 18:9 |

## Installed physical changes in the saved Round 2 maps

These 41 installations are independent map evidence, including five cross-ring links whose winning prices are outside the PDF. For a cross-ring link, IXP endpoints are explicit; it still needs a far-side agreement to carry customer traffic. Base provisional hardware values are ordinary 100 Mb/s, 22 ms and microwave 50 Mb/s, 12 ms, with a 200 Mb/s far port. A second cable adds 100 Mb/s to the existing crossing and shares its failure risk. Neither hardware ownership nor a bid proves a usable agreement link.

| World | Owner (AS) | Item | IXP endpoints if present | Since round |
|---|---|---|---|---:|
| W1 | Rapid Otters (14) | cross_ring.microwave | 3 → 7 | 2 |
| W1 | 123455 (3) | cross_ring.ordinary | 0 → 4 | 2 |
| W1 | Network Champions (27) | upgrades.program_memory | Not specified / not applicable | 2 |
| W1 | LAN Lords (10) | upgrades.program_memory | Not specified / not applicable | 2 |
| W1 | JalebiStreet (5) | upgrades.program_memory | Not specified / not applicable | 2 |
| W1 | networkarena (12) | repair_crew | Not specified / not applicable | 2 |
| W1 | bevo_baddies (28) | repair_crew | Not specified / not applicable | 2 |
| W1 | Bmobile (6) | repair_crew | Not specified / not applicable | 2 |
| W1 | dinnyrob19 (24) | repair_crew | Not specified / not applicable | 2 |
| W1 | JalebiStreet (5) | second_cable | Not specified / not applicable | 2 |
| W1 | dinnyrob19 (24) | second_cable | Not specified / not applicable | 2 |
| W2 | RedBull (14) | cross_ring.microwave | 3 → 7 | 2 |
| W2 | 123455 (19) | cross_ring.ordinary | 4 → 0 | 2 |
| W2 | Network Champions (11) | upgrades.buffer | Not specified / not applicable | 2 |
| W2 | LAN Lords (6) | upgrades.program_memory | Not specified / not applicable | 2 |
| W2 | dinnyrob19 (12) | second_cable | Not specified / not applicable | 2 |
| W2 | JalebiStreet (29) | second_cable | Not specified / not applicable | 2 |
| W2 | networkarena (16) | repair_crew | Not specified / not applicable | 2 |
| W2 | bevo_baddies (32) | repair_crew | Not specified / not applicable | 2 |
| W2 | Rapid Otters (26) | repair_crew | Not specified / not applicable | 2 |
| W2 | Bmobile (18) | repair_crew | Not specified / not applicable | 2 |
| W3 | LAN Lords (2) | upgrades.program_memory | Not specified / not applicable | 2 |
| W3 | networkarena (20) | upgrades.program_memory | Not specified / not applicable | 2 |
| W3 | dinnyrob19 (8) | second_cable | Not specified / not applicable | 2 |
| W3 | LAN Lords (2) | second_cable | Not specified / not applicable | 2 |
| W3 | JalebiStreet (13) | second_cable | Not specified / not applicable | 2 |
| W3 | Rapid Otters (30) | repair_crew | Not specified / not applicable | 2 |
| W3 | Bmobile (6) | repair_crew | Not specified / not applicable | 2 |
| W3 | bevo_baddies (4) | repair_crew | Not specified / not applicable | 2 |
| W3 | networkarena (20) | repair_crew | Not specified / not applicable | 2 |
| W4 | RedBull (6) | cross_ring.microwave | 1 → 5 | 2 |
| W4 | Network Champions (11) | upgrades.buffer | Not specified / not applicable | 2 |
| W4 | dinnyrob19 (20) | second_cable | Not specified / not applicable | 2 |
| W4 | JalebiStreet (13) | second_cable | Not specified / not applicable | 2 |
| W4 | LAN Lords (30) | upgrades.program_memory | Not specified / not applicable | 2 |
| W4 | jknetwork (23) | upgrades.program_memory | Not specified / not applicable | 2 |
| W4 | networkarena (24) | upgrades.program_memory | Not specified / not applicable | 2 |
| W4 | Bmobile (10) | repair_crew | Not specified / not applicable | 2 |
| W4 | Rapid Otters (18) | repair_crew | Not specified / not applicable | 2 |
| W4 | bevo_baddies (8) | repair_crew | Not specified / not applicable | 2 |
| W4 | networkarena (24) | repair_crew | Not specified / not applicable | 2 |

## Our saved Round 2 agreement statuses

The map statuses distinguish renewing agreements from new starts. Duplicate counterpart rows are retained; `n` is the map’s grouped count. Pending offers are excluded. These map records do not include prices or caps, so a newly signed PDF row can supply terms only when its counterpart/world match; one must not assign a new agreement’s terms to a different renewing agreement.

| World | Counterpart (AS) | Kind / our side | Status | Count |
|---|---|---|---|---:|
| W1 | 123455 (3) | peer / peer | R2 · renews | 1 |
| W1 | LAN Lords (10) | peer / peer | R2 · renews | 1 |
| W1 | Bmobile (6) | peer / peer | R2 · renews | 1 |
| W1 | Stray Lanterns (7) | peer / peer | R2 · renews | 1 |
| W1 | network (8) | peer / peer | R2 · renews | 1 |
| W1 | boneless (4) | peer / peer | R2 · renews | 1 |
| W1 | networkarena (12) | peer / peer | from R2 | 1 |
| W2 | bevo_baddies (32) | peer / peer | R2 · renews | 1 |
| W2 | Rapid Otters (26) | peer / peer | R2 · renews | 1 |
| W2 | Burst Lanterns (31) | peer / peer | R2 · renews | 1 |
| W2 | spatulameow (3) | peer / peer | R2 · renews | 1 |
| W2 | Stray Otters (4) | peer / peer | R2 · renews | 1 |
| W2 | network (28) | peer / peer | R2 · renews | 1 |
| W2 | Anycast Badgers (30) | peer / peer | R2 · renews | 1 |
| W2 | Burst Lanterns (31) | peer / peer | from R2 | 1 |
| W2 | bevo_baddies (32) | peer / peer | from R2 | 1 |
| W2 | Packet Lanterns (2) | peer / peer | from R2 | 1 |
| W3 | jknetwork (15) | peer / peer | R2 · renews | 1 |
| W3 | Network Champions (11) | peer / peer | R2 · renews | 1 |
| W3 | Lucky Comets (18) | peer / peer | R2 · renews | 1 |
| W3 | spatulameow (19) | peer / peer | R2 · renews | 1 |
| W3 | Stray Otters (16) | peer / peer | R2 · renews | 1 |
| W3 | fastnetworkteam (12) | peer / peer | R2 · renews | 1 |
| W3 | Anycast Badgers (10) | peer / peer | R2 · renews | 1 |
| W3 | networkarena (20) | peer / peer | from R2 | 1 |
| W3 | jknetwork (15) | peer / peer | from R2 | 1 |
| W4 | Rapid Otters (18) | peer / peer | R2 · renews | 1 |
| W4 | Anycast Owls (15) | peer / peer | R2 · renews | 1 |
| W4 | Network Champions (11) | peer / peer | R2 · renews | 1 |
| W4 | dinnyrob19 (20) | peer / peer | R2 · renews | 2 |
| W4 | Lucky Comets (14) | peer / peer | R2 · renews | 1 |
| W4 | Bmobile (10) | peer / peer | R2 · renews | 1 |
| W4 | Stray Otters (12) | peer / peer | R2 · renews | 1 |
| W4 | 123455 (19) | transit / YOU SELL | R2 · renews | 1 |
| W4 | boneless (16) | peer / peer | R2 · renews | 1 |

## Remaining limits

- The Round 1 remote agreement graph, exact transit prices and uploaded opponent programs remain unknown. The ledger supplies no R1 events; the maps supply later state.
- No cross-ring auction prices appear in the PDF; no private-interconnect endpoints/neighbor consents are supplied by these map rows.
- Ledger rows have no printed agreement hashes. Parallel agreements must remain separate, and future cancellation/renewal events cannot be inferred.
- Local `rules.json` is marked provisional. Published dates and default hardware values are context, not verification of later course changes.
