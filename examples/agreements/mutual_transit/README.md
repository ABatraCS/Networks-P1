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

## Build and check

```sh
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/mutual_transit/Cargo.toml
cargo test --locked --release --test a4_mutual_transit
python3 examples/agreements/mutual_transit/bench.py   # kit runs, per run
```
