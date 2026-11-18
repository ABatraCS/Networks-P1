# Ordered-chain transit (World 1 and World 2 drafts)

A transit chain of 3 or 4 parties in one file. The parties are in order:
P0, the buyer at the head (us), then P1, P2 and optionally P3, and each buys
transit from the next. Under the usual rule each party passes its
provider's routes to its customer, so a chain reaches what its last party
reaches. Both World 2 drafts come from the ranked options on the Microwave
map tab (chain view, World 2, other ASes peering with sector-mates only):

- **`w2_redbull_123455_burst_lanterns`, top ranked (≈$673 a round in the
  model): JalebiStreet → RedBull → 123455 → Burst Lanterns.** It sits before
  123455's ordinary link (X4 → X0) and after RedBull's microwave (X3 → X7).
  We meet RedBull at its remote switch (X7), RedBull meets 123455 at X4, and
  123455's remote switch meets Burst Lanterns at X0.
- **`w2_after_redbull_claude1` (≈$570): JalebiStreet → RedBull → Claude 1**,
  after the microwave. Claude 1 (S2A, AI) meets RedBull at X3 and adds
  sector 1.

World 1 drafts, through **Rapid Otters' microwave (X3 → X7)**. We are S1A
(X1, X2) and do not meet Rapid Otters, so each chain needs a party before
the link that meets us at X2 and Rapid Otters at X3:

- **`w1_silent_falcons_rapid_otters_claude2`, top in W1 under sector-mate
  peering (≈$515 a round): JalebiStreet → Silent Falcons → Rapid Otters →
  Claude 2 (AI).** Also top if nobody else peers ($280). LAN Lords or
  networkarena tie with Claude 2 as the last party.
- **`w1_silent_falcons_rapid_otters` (≈$423):** the same without a fourth
  party. It has the most Trading value ($208), one signer fewer and no AI seat.
- **`w1_123455_rapid_otters`:** best only if every AS peers with all its
  neighbours ($1,356 with Claude 2 after it). 123455 is already our W1 peer
  and meets Rapid Otters at X4 over its own ordinary link.

The model's numbers are estimates with stated assumptions (see the tab).

These are drafts for the team to choose from. The partners, prices, cap and
term are defaults, not decisions. Nothing was uploaded, offered or signed.

## Payment rule (`chain.rs`)

Only on-time Mb are billed; late and lost Mb are free. Leg k is the border
between P(k-1) and Pk. Classes: 1 Web, 2 Video, 3 Calls, 4 Trading.

| Who pays | Whom | For |
|---|---|---|
| P0 | P1 | `price` ($0.60) per Web, Video or Calls Mb crossing between them, either way |
| P0 | P1 | `trading_price` ($3.00) per Trading Mb crossing between them, either way |
| P(k-1) | Pk, k ≥ 2 | `far_price` ($0.40) per Mb crossing between them, either way, every class, its own traffic included |
| P0 | P(k-1), k ≥ 2 | `far_price` per Mb of ours P(k-1) passed on over leg k (estimate below), Trading included |

So for our traffic, P1 keeps `price` (or `trading_price`); every later
middle party keeps `far_price` on the leg before it and passes `far_price`
on for the leg after it (we repay it); the last party keeps `far_price`.
For Web, Video and Calls, traffic beyond RedBull costs us $1.00/Mb, and
$1.40/Mb beyond 123455 in the 4-party file, against the $1.50/Mb Tier-1
fee. Passed-on Trading costs $3.00 plus $0.40 per
further leg ($3.40 or $3.80).

**Why Trading is priced separately.** Trading is low volume and worth far
more per Mb to the buyer than bulk traffic, so P1 is paid more for carrying
it on time; `trading_price` is set below what it is worth to us. Beyond P1,
Trading is billed at `far_price` like everything else.

**Cap.** Payments are summed per ordered pair of parties, and each pair's
total is clamped to [0, $300] a round. In the 4-party file we pay two
parties (RedBull, and Claude 1 for leg 3), so our net can reach $600; the
host then scales every payment by one factor so that no party's net is over
the $300 it signed (`each_payment_is_clamped_to_the_cap` shows
[300, 0, −150, −150]). Any number of parties other than 3 or 4: nobody pays.

**"Passed on" is an estimate, an upper bound.** A meter reading has no
destination. Per 5 s epoch, class and direction, the file counts the
smallest border on the way: outbound over leg k, `min(P0→P1, P1→P2, …,
P(k-1)→Pk)`; inbound, `min(Pk→P(k-1), …, P1→P0)`. When a middle party's own
traffic on the far border is larger than ours, all of our traffic with it
counts as passed on, including traffic for that party itself. Example (a
test): we send RedBull 10 Mb, RedBull sends Claude 1 50 Mb of its own; we
pay $10 where $6 would be fair if none of ours went on. **The team has not
chosen a fix.** Options: keep the bound; cap the counted share with a term
(e.g. at most a fraction of our traffic with P1); an agreed flat share.

## Generator (`build.py`)

`chain.rs` is the one source of the rule. `build.py` holds a table of drafts
(`DRAFTS`, with `DEFAULT_TERMS`, `DEFAULT_CAP`, `DEFAULT_ROUNDS`) and, for
each, writes the crate `<name>/` (`Cargo.toml`, `Cargo.lock` from
`Cargo.lock.template`, and `src/lib.rs`, which only includes `chain.rs` and
fills in the deal and its `reads` clauses), builds it offline, and copies the
wasm to `submission/chain_transit/<name>.wasm` with `SHA256SUMS`. Edit the
table, not the generated crates.

| Draft | World | Parties, in order |
|---|---|---|
| `w2_after_redbull_claude1` | 2 | JalebiStreet, RedBull, Claude 1 |
| `w2_redbull_123455_burst_lanterns` | 2 | JalebiStreet, RedBull, 123455, Burst Lanterns |
| `w1_silent_falcons_rapid_otters_claude2` | 1 | JalebiStreet, Silent Falcons, Rapid Otters, Claude 2 |
| `w1_silent_falcons_rapid_otters` | 1 | JalebiStreet, Silent Falcons, Rapid Otters |
| `w1_123455_rapid_otters` | 1 | JalebiStreet, 123455, Rapid Otters |

All: `price` 0.60, `far_price` 0.40, `trading_price` 3.00 $/Mb; cap $300;
3 rounds, then renews.

## Checks

```sh
python3 examples/agreements/chain_transit/build.py
cargo test --offline --locked --release --features wasm --test a4_chain_transit -- --nocapture
```

The tests (9, all passing on 2026-11-17) check all five embedded deals
(parties, consecutive transit links, terms, cap, rounds, ABI 2, no imports,
size), the arithmetic (near leg only, Trading at `trading_price`, late Mb
free, 3-party and 4-party reimbursement, epoch/class pairing, the known
overstatement, rows between non-parties, party counts other than 3 or 4),
and the cap, including readings of `u64::MAX`. The kit's `wire::per_mb`
wraps on such readings, so the file uses its own saturating version.

On our real W2 round-2 readings (`api-snapshot/readings-w2-r2.csv`, only
the JalebiStreet↔RedBull border; we have no RedBull↔Claude 1 rows, so the
reimbursement is 0), the 3-party file bills 186.80 Mb × $0.60 = $112.08 plus
6.56 Mb of Trading × $3.00 = $19.68: **$131.76**, which we pay RedBull.

## Kit run (practice world, 2026-11-17, previous rule)

These numbers are for the previous 3-party file, which had two prices
(`price` $0.60 near, `far_price` $0.40 passed on and beyond) and no
Trading price. They have not been rerun for the current rule.

Run on `worlds/practice/practice.toml`, all ASes on the starter switch, one
10 s round. Mapping: AS1 = us, AS5 = owner, AS9 = P, and AS9 peers AS13 so
the chain has something beyond P. The practice world has no cross-ring link,
so this tests the file and routing, not the microwave.

| AS1 | Plain transit 1→5 at $0.60 | Chain file |
|---|---|---|
| Home traffic on time | 73.8% | 80.5% |
| Value | $2,943 | $3,090 |
| Tier-1 fee | $2,206 | $2,139 |
| Paid in agreements | $77 | $300 (at the cap; $305 uncapped) |
| Utility | $661 | $651 |

The routes settled in 4 passes. The bound counted all 305 Mb of AS1↔AS5
traffic as passed on, because AS5's own traffic to AS9 (≈179 Mb) was larger
in every epoch. Taking the plain run's 127 Mb of AS1↔AS5 traffic as direct,
about 178 Mb was really passed on, so the bound overbilled AS1 by about $51.
With that $51, the chain would have beaten plain transit for AS1 by ≈$40.
AS5 gained $293 and AS9 $302.

## Before anyone clicks (R34: a person does all of this)

- Choose the draft and partners on the dashboard (Microwave map tab →
  *Chain transit through the link*, World 2), then edit `DRAFTS` in
  `build.py`. Several partners tie in the model. Claude 1 is an AI seat: it
  acts after results and 8:00–9:00 CT, and may not sign before a cutoff that
  evening.
- Choose the passed-on fix (above) and the prices, including whether
  Trading at $3.00 suits RedBull and us; rerun `build.py` and the tests.
- Every party (3 or 4) must sign before the cutoff, or the file lapses.
- Open file #498 (plain transit from RedBull, $0.85) also bills the
  JAL–RED border. If both are signed, that traffic is paid twice. Withdraw
  or decline one.
- Upload the `.wasm` from `submission/chain_transit/` (check it against
  `SHA256SUMS`) with the source attached: the draft's `src/lib.rs` and
  `chain.rs`, which holds the rule. Check the website's rendered terms and
  `would_have_paid` against our statements.
