# Pass, drop or dump: per-Mb decision table (R9)

[claude, 2026-12-09 ~21:50 CT] Analysis only. Our switch cannot act on this per traffic source tonight (it picks one
route per destination; drop/dump by source needs new switch code plus a dry run). Rules basis: a4-strategy-notes.pdf
(dumping, blackholing and throttling allowed from R6; sham deals and made-up traffic never allowed); R20 (only customer
traffic is metered); settlement programs see only Mb, on-time, late and lost on a border, never what was announced.

## Per-Mb value of each action

For one Mb we hold, let D be the chance it arrives on time via the chosen path.

What we earn depends on where the Mb came from:

| Source | Earn |
|---|---|
| Our homes (Web, Video) | $1 × D |
| Our homes (Calls) | $35 × D |
| Our companies | raises our q share; losing it lowers our pot share |
| Buyer billed per Mb crossing (W1 #1531, #1614, #2047, #2048; W2 #1616; W4 #509; open #2141, #2142, #2165, #2176, #2177, #2179, #2180) | p, paid whatever happens (#509 also: $50 back if under 90% on time) |
| Buyer billed on time only (W1 #1815, #1825, #1826, #1848, #2008; W2 #1542) | p × D |

What it costs depends on where we send it:

| Out | Cost |
|---|---|
| Peer | 0 |
| Seller, per Mb crossing (W1 #1139 NCH $0.80; W2 #434, #498 $0.85; 123455's direction of W3 #2021) | c, whatever happens |
| Seller, on time only (W2 #2014, W4 #2105, W3 #1805, W4 #1438, the new R9 files) | c × D, minus refund f × (1 − D) on the new files |
| Tier-1 | $1.50 (Trading is always late this way) |
| Drop | 0, D = 0 |
| Dump onto peer N | 0, D = N's chance of carrying it (0 if N filters) |
| Dump onto an on-time seller | as for that seller: the settlement can't tell dumped Mb from others, so a filtered dump earns the refund |
| Dump onto a buyer billed per Mb crossing | the buyer pays us p for it too (both directions count) |

## Decisions

1. **Our own Calls and Trading: always pass, fastest path, whatever it costs.** A Calls Mb is worth $35. Trading is
   worth only on peer/transit routes (Tier-1 misses 30 ms).
2. **Our own Web and Video:** peer > on-time seller ($0.50 × D) > per-crossing seller ($0.80–0.85, still +$0.15 if
   delivered) > **dump onto a peer** > **drop** > Tier-1. Via the Tier-1, a Web or Video Mb earns $1 and costs $1.50:
   −$0.50. Dumping onto a peer is 0 cost with some chance of +$1; dropping is 0. Both beat the Tier-1.
3. **Transit for a buyer billed per Mb crossing:** p is ours either way, so the cheapest exit wins: dump onto a peer
   (free, may still deliver) ≥ drop (free) > any paid route. Exception: W4 #509 (123455) pays $50 back if under 90% is
   on time, so keep it at 90% on time; past that, the rest is free to drop.
4. **Transit for a buyer billed on time only (p = $0.50–0.70):** pass via a peer (pure profit p × D) or an on-time
   seller with p > c (W1: $0.70 against $0.50). Never via the Tier-1 or a per-crossing seller at $0.80+: p − c < 0, so
   drop or dump onto a peer instead.
5. **Dumping onto a seller with the new on-time and refund terms:** if it delivers, we pay $0.50 and the buyer pays
   us; if it filters, it pays us $0.50 (spatulameow $0.25). Positive either way for any traffic whose income doesn't
   need delivery (row 3), and for row-4 traffic with p > $0.50. Only for sellers that haven't signed: once signed the
   label is transit and they announce their full table, so this is ordinary transit.
6. **Dumping onto a buyer billed per Mb crossing** makes the buyer pay us for traffic we hand it. Allowed by the
   strategy notes as dumping, but it is the move most likely to be flagged under R33 ("payments far from the value of
   the traffic"), and the buyer can filter it. Not recommended.

## Limits

- Every dump and drop shows on the other team's border report under our name. R9 is the last round, so there is no
  later round to retaliate in, but R33 review and the appeal still apply.
- Drop and dump by traffic source need switch code; the routing policy only ranks per destination. Nothing here is in
  the R9 switch.
