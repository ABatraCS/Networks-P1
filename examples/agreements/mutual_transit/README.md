# Mutual transit

Two teams each buy transit from the other: each announces every route it
uses to the other, and each pays for the traffic it hands the other.

This is a starter (`AAA` / `BBB`, World 1), like the other files in
`examples/agreements/`. No partner has agreed to one and nothing here was
uploaded, offered or signed. A person fills in the parties and numbers,
reads the result, and uploads it by hand.

## Is it allowed

Yes, as a file. The rule book's templates (R17) list transit, peering, paid
peering and backup; from the Round 2 cutoff a team's own program may replace
a template (R18), and an agreement file's `links` may hold any links between
its parties (`src/a4/deal.rs` checks only that each link joins two parties
and that its kind is `peer`, `transit` or `backup`). There is no new kind of
link: "mutual transit" is two `transit` links in opposite directions in one
file. Two teams may hold more than one agreement in a world (R19).

Limits that do apply:

- **One relationship per pair.** `rel()` in `src/a4/mod.rs` takes the first
  peer or transit link between a pair, across all agreements in order. With
  `[("AAA","BBB","transit"), ("BBB","AAA","transit")]`, AAA sees BBB as its
  provider and BBB sees AAA as its customer; the second link changes no
  route. The same limit makes two-way backup files one-way (see
  `a4-notes/backup-transit.md`). An earlier peering or transit agreement
  between the same pair takes precedence over this file.
- **So the second direction needs our switch.** BBB, on the usual rule,
  announces everything to its customer AAA. AAA's usual rule would announce
  only its own and its customers' routes to its "provider" BBB. Our switch
  closes that gap with an export rule: list the partner in
  `MUTUAL_TRANSIT` in `examples/a4_switch/src/policy_rules.rs` (or build with
  `A4_MUTUAL_TRANSIT=our_as:partner` to try it). Always list our team first,
  so the partner's side works on any switch that follows the usual rule.
- **R23.** Announcing more than the usual rule is a leak that you carry
  unpaid. Here it is paid: the file bills the partner for what it sends us.
- **R33.** Payments must match the value of the traffic metered. The price
  is per Mb actually carried on time, like the transit template.
- The website guide and API have no word on whether the live server orders
  links the same way. Check the rendered deal before signing.

## Payment rule

The meters say which way a byte crossed, not whose transit it was. So the
rule is sender pays:

- Each side pays `price` (default $0.30) per Mb it sends the other that
  arrives on time end to end. Late or lost Mb are free.
- Mb that come straight back into the AS they left (`returned`) are backup,
  not transit, and are not billed here.
- Refund: if a side was handed at least `min_mb` (5 Mb) in a round and less
  than `min_on_time` (90%) of it was on time, it pays the sender `refund`
  ($10) that round.
- The two directions are netted into one payment; equal traffic both ways
  pays nothing. Each side pays at most `cap` ($60) a round. 2 rounds, then
  renews unless declined.

With one price both ways, the money works out like paid peering at a ratio
of 1. What mutual transit adds is reach: each side gets the other's peers.

## Edge cases

- **Asymmetric traffic:** the heavier sender pays the difference, up to
  the cap.
- **A side fails to deliver:** what it lost or delayed is free, and below
  90% on time it refunds $10. A pass or port failure therefore costs the
  sender nothing for the Mb lost.
- **Partner resells our routes:** a partner on the usual rule treats us as a
  customer and announces our routes, including our peers', to its own peers.
  Their traffic then crosses us and our peering links; the partner pays us
  per Mb for it, but it uses our capacity.
- **Our side does not resell the partner's routes:** they stay provider
  routes, so we pass them only to our customers.

## Kit results (Nov 17, branch head before this section)

`bench.py`: AS 1 runs our switch, every other AS the starter. AS 1 peers
with AS 2 and AS 3 with AS 4 in every case. Columns: no deal; free peering
1-3; this file with our default switch (AS 3 gives us its full table, we
give AS 3 only our own routes: "one-way"); this file with our switch built
`A4_MUTUAL_TRANSIT=1:3` ("both ways"). Utility in dollars, per run, never
summed. "Uncapped" is what the rule pays with a cap that never binds.

### Practice world

| Seed | Load | AS1 no deal | AS1 peering 1-3 | AS1 mutual, one-way | AS1 mutual, both ways | AS3 no deal | AS3 peering 1-3 | AS3 mutual, one-way | AS3 mutual, both ways | AS3 pays AS1 (cap $60) | Uncapped |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 1.5 | 1,252 | 1,984 | 2,679 | 2,560 | 675 | 1,414 | 1,188 | 1,323 | 60 | 68 |
| 0 | 2 | 1,570 | 2,472 | 3,344 | 3,191 | 1,075 | 1,995 | 1,760 | 2,090 | 60 | 90 |
| 17 | 1.5 | 1,296 | 2,060 | 2,772 | 2,656 | 663 | 1,384 | 1,165 | 1,310 | 60 | 67 |
| 17 | 2 | 1,628 | 2,567 | 3,444 | 3,292 | 995 | 1,884 | 1,649 | 1,965 | 60 | 89 |
| 42 | 1.5 | 1,270 | 2,037 | 2,744 | 2,600 | 683 | 1,426 | 1,180 | 1,364 | 60 | 72 |
| 42 | 2 | 1,620 | 2,579 | 3,443 | 3,296 | 967 | 1,867 | 1,628 | 1,947 | 60 | 93 |

### Full world

| Seed | Load | AS1 no deal | AS1 peering 1-3 | AS1 mutual, one-way | AS1 mutual, both ways | AS3 no deal | AS3 peering 1-3 | AS3 mutual, one-way | AS3 mutual, both ways | AS3 pays AS1 (cap $60) | Uncapped |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 1.5 | 1,253 | 1,982 | 2,682 | 2,558 | 645 | 1,397 | 1,158 | 1,304 | 60 | 68 |
| 0 | 2 | 1,566 | 2,466 | 3,335 | 3,187 | 1,039 | 1,957 | 1,721 | 2,044 | 60 | 90 |
| 17 | 1.5 | 1,297 | 2,068 | 2,781 | 2,655 | 644 | 1,367 | 1,135 | 1,277 | 60 | 67 |
| 17 | 2 | 1,617 | 2,552 | 3,428 | 3,287 | 1,035 | 1,925 | 1,689 | 2,005 | 60 | 89 |
| 42 | 1.5 | 1,259 | 2,032 | 2,741 | 2,601 | 703 | 1,427 | 1,187 | 1,416 | 60 | 72 |
| 42 | 2 | 1,613 | 2,568 | 3,431 | 3,291 | 1,064 | 1,973 | 1,740 | 2,063 | 60 | 93 |

What the runs say, all 12 runs agreeing:

- Both ways beats free peering for AS 1 by $575 to $725 a run. AS 3 does
  about as well as with peering (-$91 to +$95).
- For AS 1, one-way beats both ways by $116 to $153 a run. Selling AS 3
  transit to AS 2 lifts AS 2, 3 and 4's company q, so AS 1's share of the
  sector's company contracts falls by about $180 to $210 (R10). At $0.30/Mb
  AS 3 pays $60 (capped; $67 to $93 uncapped), which does not cover it.
  Home income is unchanged.
- One-way leaves AS 3 $225 to $245 worse than plain peering, and the file
  says we announce everything. Signing it without deploying the export rule
  would not be the deal the file describes.
- Payments are small because the traffic between the two is nearly
  balanced: one-way nets under $3 a run.

These are the kit's practice worlds with starter neighbours, AS 3 in our
own sector. A partner in another sector, or a smarter partner switch, may
change the company-share effect. Not tested with failures.

## Build and check

```sh
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/mutual_transit/Cargo.toml
cargo test --locked --release --test a4_mutual_transit
python3 examples/agreements/mutual_transit/bench.py   # kit runs, per run
```
