# Insights

Facts about the game worked out from the docs, the kit source and our data.
Each entry gives where it comes from. Strategy decisions belong in the
harness pads and `harness/common/team.md`, not here.

## Multi-party agreement files (2026-11-16)

### What 3–4 party files are for

- **Joint bid.** A file with no links is a bid for an auction lot.
  - The shared cache is sold only to joint bids.
  - A winning file runs to the end of the season and cannot be declined.
  - Sources: `examples/agreements/joint_bid`, `docs/a4-auction-2-items.md`
    §Joint bids, `Round-3-update-agent-pickup.md` §4.
- **Club.** Every pair of members peers.
  - Each member pays into a pot per Mb it sent to the others, and the pot is
    split equally.
  - Members who send more than the average pay; the others are paid.
  - Source: `examples/agreements/club`.
- **One rule over several borders.** A file's payment rule sees every border
  between its parties. A 2-party file sees only its own border.

### A 3-party transit chain is allowed

- `links` may hold any pairs of the file's parties, for example
  `[("A","B","transit"), ("B","C","transit")]`: A buys from B, B buys from C.
- The deal parser checks only two things: that each link is between two of
  the file's parties, and that the link kind is known
  (`src/a4/deal.rs:132-136`).

### What the rules make a chain do

- **Interconnect.** Each link needs a real IXP interconnect (R3): A–B and B–C
  must each meet at an IXP. A and C need not.
- **Routing under the usual rule (R22).**
  - B announces routes from its provider C to its customer A.
  - B announces its customer A to C.
  - B's own routing policy can differ. The file opens links; it does not set
    anyone's policy.
- **Payment.** The rule can tie payments across both borders, for example A
  paying for the Mb that B passes on to C. Two separate 2-party files cannot.
- **Signing.**
  - All parties must sign before the cutoff.
  - One decline closes the whole file, both links included.
  - Each party has one cap for the whole file.
- **Sham deals (R33).** Payments far from the value of the metered traffic
  are flagged.

### Still open

What a third party adds over two 2-party transit files, in our seating. Test
it in the kit before choosing.

Kit run 2026-11-17 (practice world, starter switches, chain 1→5→9 with 9
peering 13): routes settle (4 passes), and AS1's home on-time share rose
73.8% → 80.5% against plain transit from AS5. A chain file can bill only the
traffic passed on, but readings carry no destination. The per-epoch
`min` bound overcounted ≈127 Mb (AS1 overpaid ≈$51) because the middle AS's
own traffic to the far AS was larger. Draft, numbers and options:
[chain_transit](../examples/agreements/chain_transit/README.md).

Real worlds (2026-11-17 snapshot): the Microwave map tab ranks every chain
through an installed link, before it, after it, or both. In each world the
best options reach 5-9 more ASes in the model and gain $60-230 a round
from Trading alone. Trading is worth about $20/Mb to us, against $1.50 for
bulk traffic, so chain files price it separately (`trading_price`).

## Backup transit value (2026-11-17)

> **Superseded by [backup-transit.md](backup-transit.md)** for values,
> prices and files. Kept as the record of these runs. Two corrections:
> - The seller in these runs ran our current switch, which sends much of the
>   buyer's traffic back to the town it came from (backup-transit.md §4).
>   The +$53 and −$21.5 figures, and the prices built on them, are for that
>   switch, not a fixed one.
> - Mutual backup does not work in the current kit: only one backup
>   direction per pair is used (backup-transit.md §3). Staff call this a sim
>   bug, fixed live from Round 3; see "Reciprocal backup" below.

### Setup

- Kit run: `competitive_net_sim run-a4 worlds/practice/full.toml` with
  `--failures worlds/practice/failures/storm.toml`.
- `submission/switch.wasm` (our switch) runs in both the buyer's and the
  seller's seat unless a row says otherwise.
- Backup agreement block: `parties [buyer, seller]`,
  `links [[buyer, seller, "backup"]]`, every term 0, built from
  `examples/agreements/backup`.
- Buyer and seller also peer (`examples/agreements/peering`), both with and
  without the backup.
  - Without that peering, the backup link becomes a free direct path between
    the two ASes and inflates the gain to about $400.
  - That traffic is not failover, so it carries R23/R33 risk.

### Measured (one storm run per case)

| Case | Buyer $ (no backup → backup) | Seller $ | Returned Mb |
|---|---|---|---|
| Pass down 2.7 s (AS 3 buys from AS 1) | 1100 → 1154 (+54) | 1192 → 1171 (−21) | ~18 |
| Crossing alone down 3 s (AS 6 buys from AS 5) | 1066 → 1118 (+52) | 1198 → 1176 (−22) | ~19 |
| No failures | no change | no change | 0 |
| Pass down, seller runs the starter | 1040 → 1051 (+11) | 755 → 752 (−3) | 18 |

### Break-even prices

- Chance our crossing is hit in a world-round under Round 3 failures: ≈0.44.
  - Passes: 6–7 of 16, so ≈0.41.
  - Crossing alone: 1 of 32 ASes, so ≈0.03.
  - Source: `Round-3-update-agent-pickup.md`, `rules.json` `world`.
- Buy ceiling (seller with a switch like ours):
  - flat fee: 0.44 × $53 ≈ $23 per round;
  - price alone: $53 / 18 Mb ≈ $2.90 per returned Mb;
  - combined: fee + 8 × price ≤ $23.
- Buy ceiling (seller on the starter): ≈$5 per round, or $0.60/Mb.
- Sell floor: 0.44 × $21.5 ≈ $10 per round, or $21.5 / 18 ≈ $1.20/Mb.
  Selling costs nothing in rounds when the buyer is not hit.
- A backup from a pass-mate is worth $0, because it fails with us.
  Only the 2 ASes in the other pass of our sector can sell us one.

### Market context (API state as_of 2026-11-17T04:05:49Z)

- Our R2 transit buys: $0.25, $0.70, $0.80, $0.85 per Mb.
- Our W4 transit sale: $0.50/Mb.
- Open W4 transit offers: $1.20 and $1.25 per Mb.
- No backup was ever signed, so there is no backup price yet.
- Tier-1: $1.50/Mb per link, so $3/Mb for a detour between our towns.
- At these transit prices, selling a backup at market price is below the
  sell floor, and buying one is below the buy ceiling.

### Limits

- One practice map, one storm, one seat pair per case.
- IXP-port outages are not tested.
- The buyer's gain depends on the seller's switch: +$53 with ours, +$11 with
  the starter.

## Reciprocal backup (2026-11-17)

### Source

- Ed thread "Reciprocal backup links", answered by Ritul Satish (staff) on
  2026-11-17: "yes this is a sim bug, im fixing it. And the fix will be in
  effect from round 3 itself. I'll drop a kit update as an in-game
  announcement."

### What it means

- From Round 3, two teams can each buy backup from the other.
- The current kit cannot show this. `backup(x, y)` (`src/a4/mod.rs:351`)
  returns the first backup link for a pair, so the second direction is
  ignored. Retest once the kit update is out.
- Mutual transit cannot stand in for backup.
  - Routes are computed per AS, not per town.
  - A neighbour never offers an AS a route to itself: it skips `d == x` and
    any path containing x (`src/a4/mod.rs:442`, `:459`).
  - Only a backup link adds a route back into the buyer's own blocks
    (`src/a4/mod.rs:588-603`, R25).

### Effect on our offers

- With each team on the other pass, we can buy and sell.
  - Selling to both teams adds income, if each sale is above our floor
    (backup-transit.md §7).
  - Buying from both is a weak hedge. They share one pass, so a pass failure
    takes both out. A second buy costs nothing unless used, since the buy
    files have no standby fee.
- Keep the one-way buy files. Add sells to the same teams; do not replace a
  buy with a sell.
- Do not send `examples/agreements/backup_ordered`.
  - Their clauses say the partner gets no backup, which is no longer true.
  - Their #671 price ($0.10/Mb both ways) is far below our selling floor.

### Still open

- No kit run with both directions yet; the kit update has not been seen.
- How the live game picks routes when both directions are signed.
