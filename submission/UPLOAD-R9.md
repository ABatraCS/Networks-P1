# Round 9 upload list (as of 21:01 CT, Wed Dec 9; cutoff 22:00 CT)

A person does every click. For each file, upload the `.wasm` with the `.rs` of the same name attached as its source. Every file runs for 1 round. Full hashes: `submission/buy-r9/README.md`, `submission/buy-r9/SHA256SUMS`, `submission/ontime/SHA256SUMS`.

## New buys

Terms: $0.50 per on-time Mb in either direction; the first 140 on-time Mb a round free (adjacent sector) or 30 (non-adjacent); caps $150 for Jumbo Comets, RedBull, Bmobile and the held-back W3 files, $300 otherwise. The seller pays back $0.50 for every Mb of ours that is late or lost. Cap $300. Files are in `submission/buy-r9/`.

| # | World | Seller | File | sha256 starts | Only after it is signed by both sides, end |
|---|---|---|---|---|---|
| 1 | W3 | spatulameow (active 20:31) | `w3_jal_buys_from_spatulameow` | `deabbcd0` | peering #632 and cache access #1480 (loses up to ~$90 of cache income) |
| 2 | W4 | Bmobile (active 20:31) | `w4_jal_buys_from_bmobile` | `e9f08590` | peering #594 and cache access #1653 |
| 3 | W1 | Claude 2 (AI) | `w1_jal_buys_from_claude_2` | `f48770b8` | the renewal of peering #5 |
| 4 | W1 | LAN Lords | `w1_jal_buys_from_lan_lords` | `0c319813` | peering #1428 |
| 5 | W1 | Jumbo Comets | `w1_jal_buys_from_jumbo_comets` | `0066a0f0` | our offer #2142 (withdraw it) |

## W2 replacements: offer only one file per seller

RedBull and 123455 already sell us transit at $0.85 under #498 and #434. Each row below offers two possible replacements; offer one of them, not both.

| World | Seller | A: new buy, $0.50 plus a per-Mb refund (`buy-r9/`) | B: $0.85 per on-time Mb only (`ontime/`) | Only after it is signed by both sides, end |
|---|---|---|---|---|
| W2 | RedBull (active 18:25) | `w2_jal_buys_from_redbull` ($0.85 kept from #498), `3b836ae3` | `w2_jal_buys_from_redbull_ontime`, `3fb1b13e` | the renewal of #498 |
| W2 | 123455 (not seen today) | `w2_jal_buys_from_123455` ($0.85 kept from #434), `dfce3d9b` | `w2_jal_buys_from_123455_ontime`, `f3f74d04` | the renewal of #434 |

- **Option A is better for us:** it is cheaper and adds the refund.
- **Option B is easier for the seller to accept.** In the sim it was worth +$8 with RedBull and +$25 with 123455, and +$58 if 123455 drops half of our traffic.
- **Suggestion:** offer RedBull option A and 123455 option B. If neither is signed by 22:00, #498 and #434 keep running.

## Held back until the W3 sim reports

- `buy-r9/dropped/w3_jal_buys_from_claude_2` (`c74b5450`): would replace peering #166 and #625.
- `buy-r9/dropped/w3_jal_buys_from_anycast_badgers` (`781e0b97`): would replace #622.

## Other clicks

- Decline Burst Lanterns' #2174 in W2.
- W1 #2165 still needs 123455's signature.

## Rules for every row

- Never end an old file before its replacement shows as signed by both sides.
- After 21:55, end nothing.

## Switch

No switch update has been built for the new prices. Until one is, the switch still ranks these sellers by the old prices: free peering, or $0.85 for the W2 sellers. It still routes, and what it resells stays profitable. If the prices are to show in routing, the switch must be rebuilt and resubmitted before 22:00, with the W3 rows limited to W3 so they don't also act in W4.
