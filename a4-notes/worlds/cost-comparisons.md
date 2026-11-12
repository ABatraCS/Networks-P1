# Link cost comparison reference

**Snapshot timing — America/Chicago**

| Source world | Local HTML file modified at |
| --- | --- |
| W1 | 2026-11-11T23:37:47-06:00 |
| W2 | 2026-11-11T23:37:52-06:00 |
| W3 | 2026-11-11T23:37:57-06:00 |
| W4 | 2026-11-11T23:38:05-06:00 |

These are local saved-file modification times, used as capture-time proxies; the HTML does not supply an authoritative map capture timestamp. Hardware and agreements may have changed after these snapshots. “Since round 2” is an effective round, not the time an item was installed.

Markdown generated at: `2026-11-11T23:48:13-06:00`. Regenerating Markdown does not refresh the source observation.

Sources: [full ledger transcription](../round-1-ledger-links.md), [seat index](seat-index.md), saved world-map JSON, and the locally supplied W4 meter file when present. All sample charges are calculations, not observed payments.

## Signed Round 2 transit terms

M is metered megabits in both directions combined. The payer/customer is unresolved for these six PDF rows. Normal columns assume no refund; the final column assumes the stated minimum delivery fraction is missed. Apply the refund before the symmetric signed cap. Prices are dollars, not hardware credits.

| World | Parties | $/Mb | Cap/round | 100 Mb | 500 Mb | 1000 Mb | 500 Mb + refund triggered | PDF page |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 3 | 123455 ↔ Rapid Otters | $0.50 | $300 | $50.00 | $250.00 | $300.00 | $230.00 | 1 |
| 4 | RedBull ↔ Rapid Otters | $0.90 | $400 | $90.00 | $400.00 | $400.00 | No refund | 1 |
| 2 | Rapid Otters ↔ RedBull | $0.90 | $400 | $90.00 | $400.00 | $400.00 | No refund | 1 |
| 2 | Packet Lanterns ↔ 123455 | $0.85 | $800 | $85.00 | $425.00 | $800.00 | $375.00 | 2 |
| 1 | jknetwork ↔ RedBull | $0.80 | $400 | $80.00 | $400.00 | $400.00 | No refund | 3 |
| 1 | bevo_baddies ↔ Rapid Otters | $0.50 | $300 | $50.00 | $250.00 | $300.00 | No refund | 3 |

The W3 123455/Rapid Otters refund triggers below q=0.70; the W2 Packet Lanterns/123455 refund triggers below q=0.60. Equality does not trigger a refund, and M=0 does not trigger the supplied template refund. Every listed peering row has cap $0. Do not assign those zero-price terms to an older, different agreement.

## Hardware acquisition costs

Credits cannot be pooled across worlds or converted into score dollars. Award prices are sunk acquisition costs; compare simulated changes in delivery/utility separately.

| Item | W1 winning unit prices | W2 | W3 | W4 |
| --- | --- | --- | --- | --- |
| private_interconnect | 5, 5, 6, 6 cr | 4, 4, 4, 5 cr | 3, 4, 4, 4 cr | 3, 4, 4, 4 cr |
| repair_crew | 74, 75, 76, 76 cr | 89, 92, 94, 97 cr | 89, 92, 94, 96 cr | 89, 92, 92, 94 cr |
| second_cable | 17, 17, 18, 19 cr | 12, 13, 13, 13 cr | 12, 12, 12, 12 cr | 11, 11, 12, 12 cr |
| upgrades.buffer | 13, 13, 13, 13 cr | 6, 6, 7, 7 cr | 7, 7, 7, 7 cr | 5, 6, 6, 6 cr |
| upgrades.program_memory | 4, 5, 6, 13 cr | 3, 3, 3, 3 cr | 3, 3, 3, 3 cr | 3, 3, 3, 3 cr |

The PDF contains no cross-ring award prices. The maps do show five installed cross-ring links. An award is not an installation; see the ledger transcription for the owner-by-owner join.

## Observed W4 Round 1 border costs

From `runs/a4-r1/readings-w4-r1.csv` and `statement-w4-r1.json`. Meter bytes are real-rate bytes (no additional ×10 scaling); totals below sum both directions and both five-second epochs. The on-time percentage covers all metered classes together, not one class or home revenue.

| Neighbor AS | Team | Metered Mb | On-time bytes | Net settlement received $ |
| --- | --- | --- | --- | --- |
| 10 | Bmobile | 106.24 | 98.72% | 0.00 |
| 11 | Network Champions | 100.16 | 97.84% | 0.00 |
| 12 | Stray Otters | 100.80 | 93.81% | 0.00 |
| 14 | Lucky Comets | 151.52 | 100.00% | 0.00 |
| 15 | Anycast Owls | 149.12 | 98.34% | 0.00 |
| 16 | boneless | 150.40 | 95.85% | 0.00 |
| 18 | Rapid Otters | 75.84 | 100.00% | 0.00 |
| 19 | 123455 | 158.24 | 94.39% | 79.12 |
| 20 | dinnyrob19 | 71.36 | 95.40% | 0.00 |
| 100 | Tier-1 | 1008.08 | 93.27% | Tier-1 billed separately |

AS19 (123455) is our confirmed transit customer: **158.24 metered Mb**, **$79.12 received**, hence **$0.50/Mb observed effective rate**. This is consistent with a plain $0.50/Mb contract, but does not recover its cap, refunds, or other terms. Use `--transit-price 0.5` only as that explicitly stated scenario assumption.

The statement bills **1014.37176 Tier-1 Mb** and **$1521.55764**. The customer meter totals **1008.08 Mb**. These differ; the customer meter must not replace the statement’s bill. Control traffic and measurement timing/semantics need separate reconciliation.

Meter SHA-256: `6c151c40df0724061f9dd1dbfc5fdef88aafe15d5b5690cbb4aa56b63034aab2`.
