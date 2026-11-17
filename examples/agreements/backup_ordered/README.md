# Ordered backup agreements

Requested design: declare JalebiStreet buying backup first, then the partner
buying backup second. These are eight separate alternatives, one per south-pass
partner named in the existing one-way sources. No ordinary peer link is added
or changed. Existing peering can coexist with the backup links.

Payment terms selected by the user: Burst Lanterns' $1 standby fee plus $0.10
per on-time Mb of the buyer's own returned traffic, applied symmetrically.
The equal fees cancel; late/lost traffic is free. Charges are netted before
the $40 cap. Three rounds follows the existing three-round offer, within
`rules.json`'s `agreements.max_term_rounds`. There are no refunds.

## Build and check

From the repository root:

```sh
python3 examples/agreements/backup_ordered/build.py
cargo test --offline --locked --release --test a4_backup_ordered -- --nocapture
```

The build copies eight WASMs and a `SHA256SUMS` manifest into
[`submission/backup_ordered/`](../../../submission/backup_ordered/).
Their names are `backup_ordered_w<N>_<partner>.wasm`:

| World | Partners |
|---|---|
| W1 | network, Stray Lanterns |
| W2 | bevo_baddies, Burst Lanterns |
| W3 | jknetwork, Stray Otters |
| W4 | Anycast Owls, boneless |

Each directory here holds the source and lockfile for the corresponding WASM.
The tests parse the actual shipped WASMs, verify ordered links and terms,
check settlement arithmetic and caps in both directions, and exercise the
simulator with crossing outages and actual switch WASMs.

## What the order does

`src/a4/mod.rs`'s `backup(x, y)` uses the **first** backup link for the pair,
across all agreements in order. `offer` then gives only that buyer routes to
its own blocks through the seller. The second entry is ignored; it does not
mean lower queue priority, second-choice peering, or reciprocal backup.
The embedded `reads` clauses describe this limitation.

An earlier active backup agreement with the reverse direction overrides this
file's intended direction. The test includes that case as well as reversing
the two entries within the file.

The failover experiment maps party 0 to practice AS1 and party 1 to AS3,
with ordinary peering between them. It fails AS1's crossing at 2–4 seconds,
then AS3's at 5–7 seconds. Both run our current switch as a local fixture,
so the result tests link ordering with a capable seller. It does not establish
what an opponent's switch does. No switch program is included for sharing.

Validation on 2026-11-17: all three tests passed and all eight artifact hashes
matched. With our link first, meters recorded 84,000 on-time returned bytes
for party 0 and zero for party 1. Reversing the links, or prepending an earlier
reverse agreement, produced zero for party 0 and 85,000 for party 1. These
are simulated byte counts in the practice world, not live measurements.

These files create route availability; they cannot guarantee the partner
forwards it, that the live server uses the same ordering, or that it accepts
both entries. No live API state was read and nothing was uploaded or signed.
Local `rules.json` says `provisional: false`; it does not establish current
live terms or cutoff times.

For manual use, check the parties, world, existing backup agreements and
rendered terms on the website, attach the matching agreement `src/lib.rs`,
then upload/sign by hand. The sources and WASMs here are alternative offers,
not a recommendation to sign all eight.
