# Slowing sector-mates' company traffic to win contract share

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Logged 2026-11-11 by Claude from the discussion with Karmanyaah Malhotra.

**Question.** Should we slightly degrade (drop or delay) our sector-mates' company traffic into our homes, so their q falls
and our share of each company contract rises?

**Answer: no.** The rules allow it (R10), but for every class it costs our homes more than the contract share it wins. At
small amounts it loses about $5 for every $1 gained on Zoom. Even with the most favourable starting q values it loses
about $3.40 per $1. This is arithmetic from `rules.json`; it has not been simulated.

## The rule

R10 (rule book, [handout](../../CS356-A4-Handout-2026-11-07.pdf) p. 10):

> Companies each pay `classes[].company_contract_per_sector` per round, split among the sector's four ASes. If qA is the
> fraction of the company's traffic through AS A that arrived within the target (both directions), A earns
> contract×qA²/(qA²+qB²+qC²+qD²) … You may slow other ASes' company traffic into your homes: it lowers their q, costs you
> what those Mb would have paid your homes, and shows on their meter readings.

R9: homes pay `classes[].home_price_per_mb` for each Mb, sent or received, that arrives within the class target; late or
lost traffic pays nothing.

## Inputs (`rules.json`)

| Class | Company | Contract per sector | Home price | Site traffic through each AS (`traffic.company`) |
|---|---|---:|---:|---|
| Web | Amazon | $200 | $1/Mb | 6 Mb/s to sector homes |
| Video | Netflix | $600 | $1/Mb | 21 Mb/s to sector homes |
| Calls | Zoom | $1,600 | $35/Mb | 1.5 Mb/s to sector homes, and as much back |
| Trading | Jane Street | $800 | $0/Mb | 1.4 Mb/s to Jane Street sites outside our sector, and as much back |

`traffic.company_note`: Web, Video and Calls go to every home in the sector, across all four ASes and both towns,
equally. q counts every packet to or from the site through that AS. The round is 10 s
(`duration_ms` in `worlds/practice/full.toml`, assumed for graded rounds; Round 1's offered Mb match it).

## How much of a sector-mate's q we can touch

A sector-mate's site sends to 8 home groups (4 ASes × 2 towns), and 2 of them are ours. So **25% of each mate's company
traffic touches our homes**. That is the most we can push its q down. Trading never enters our homes, so R10 gives no
lever on Jane Street.

Let *f* be the fraction of each of the three mates' traffic to and from our homes that we make late.

**Cost** (our homes stop paying for those Mb, R9): 3 mates × (per-mate Mb/s into our homes) × 10 s × home price × *f*.

**Gain:** if all four ASes start at the same q, our share goes from 1/4 to 1 / (1 + 3(1 − *f*/4)²). Near *f* = 0 that
rises by 0.094 × *f*, and at *f* = 1 it reaches 0.372.

| Class | Exposed Mb/s (3 mates) | Cost per unit *f* | Gain per unit *f*, small *f* | Gain at *f* = 1 | Best case at *f* = 1 (any starting q) |
|---|---:|---:|---:|---:|---:|
| Calls (Zoom) | 3 × 0.75 (both directions) | **$788** | $150 | $195 | $229 |
| Video (Netflix) | 3 × 5.25 | **$158** | $56 | $73 | $86 |
| Web (Amazon) | 3 × 1.5 | **$45** | $19 | $24 | $29 |
| Trading (Jane Street) | 0 (not into homes) | n/a | n/a | n/a | n/a |

The best-case column holds for any starting q values. Cutting every rival's q by a quarter changes our share by at most
1/(1 + 0.5625x) − 1/(1 + x), where x = Σq_rivals² / q_ours². That peaks at 0.143 when x = 4/3, so the gain is at most
14.3% of the contract. That is still under the cost in every class. For sabotage to pay on Calls, the home price would need
to be below about $10/Mb; it is $35.

If we slow only inbound traffic, as R10 literally says, cost and gain both halve. The ratio stays the same.

## Other costs

- **It's visible.** The slowdown appears on their meter readings (R10) and in the replays.
- **It invites the same in return.** If they slow their traffic into their homes, our q falls by the same amount.
- **We depend on them.** Three quarters of the company traffic into our homes arrives through sector-mates, and Calls
  need their peerings: in Round 1, W3 without AS 14 had Calls 72% on time against 100% in W4
  (`runs/a4-r1/statement-w3-r1.json`, `statement-w4-r1.json`).
- **A higher q doesn't guarantee more money.** Our Zoom q was 0.98 in W4 and 0.73 in W3, yet W3 paid $554 and W4 $536
  (same statements). Only q relative to the sector-mates counts.

## What wins contract share instead

Keep our q up when the others' falls: during failures. A pass failure cuts both crossings in that pass, and 3/4 of every
Zoom site's traffic, its own east-town homes included, needs a crossing. Backup transit from the other pass, the repair
crew and fast failover keep our Calls on time while a rival's crossing is down. See the backup-transit TODOs in
[findings.md](../../a4-notes/findings.md) and the measured landslide value in [hardware-strategy.md](hardware-strategy.md).

## Limits

- Back-of-envelope averages. Packets arrive at random, and a round has one traffic draw.
- Assumes the slowed packets would otherwise have been on time. Packets that already arrive late (over the Tier-1) pay
  nothing either way, and slowing them changes nothing.
- If `rules.json` prices change after a fix (R31), redo the table. The comparison that decides it is home price × exposed
  Mb against 14.3% of the contract.
