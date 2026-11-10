# Backup throughput adaptation

Prepared locally, not submitted. Measures continuous single-pair TCP across
S12 -> S13. Addresses and host ports are learned; link ports come from keepalives.
S13 logs locally; S12 sends profiles directly across the link. Based on the
Steam logger, with separate BAC1 framing and a new classification rule.

## Exact rule

Eight disjoint four-second windows [1,5), [5,9), ..., [29,33), using actual
snapshot durations. Compare source data bytes at S12 with offered-to-host data
bytes at S13 for the identical source/destination pair.

- Every send window is at least 20% of the highest send rate.
- Highest four-second send rate is at least 70% of the minimum advertised
  capacity of the two host ports and connecting link.
- At least six windows have send rate between 80% and 140% of receiver rate.
- At least two adjacent-window rises and two falls occur at both endpoints:
  rises >=20%, falls >=20%.
- Aggregate receiver rate sum is between 70% and 105% of sender rate sum.
  No required loss floor: rate matching can adapt without losing packets.

These are hypothesis thresholds, not recovered hidden requirements. This
establishes correlated throughput variation, not causal feedback or an exact
congestion-control law. Changing demand on an otherwise lossless path can
match. Receiver counters measure offered traffic, not application delivery.

Run3's roughly 2,300-4,050 packets per four seconds supports variation, but
its [0,4) alignment differs from this logger: no compatible truth-log pass
is asserted. Fixed S12/S13 placement is an explicit assumption.

## Coverage and limits

36 snapshots at seconds 1-36; callback lateness up to 250ms is allowed, but
missing seconds invalidate that endpoint. Paired timestamps differ by <=100ms.
Only immutable single-IP pairs per host port qualify. At most four profiles
per endpoint; overflow invalidates the endpoint. Remote chunks are repeated
once and deduplicated. Reports can still be lost on the congested link.

One pair logs 2,400 bytes, maximum 9,600 bytes for four pairs. Native checks
cover the 4,096-byte serialized callback input/output limits. No addresses,
exact packet sizes, exact packet counts, or fixed oscillation period are used
as classifier predicates.

## Validation

Four native tests pass (behavioral alternatives, identity/integrity, assembly,
callback budgets). Four actual-WASM simulations pass: AIMD and rate-matching
senders across a breathing link qualify; fixed-rate and steady controls reject.
The fixed-rate simulation loses its remote source profile during congestion,
so its negative result is a coverage rejection; a complete native fixed-rate
fixture separately checks classification. One raw-trace audit checks 216
cumulative counters on the rate-matching positive. Same-author models, not
independently labeled hidden tests. No broad stress suite was run.

An initial rule required >=1% source/receiver deficit and incorrectly rejected
the lossless rate-matching positive. That requirement was removed; native
coverage explicitly retains lossless changing-demand traffic as a matching
alternative rather than claiming it is distinguishable.

Build from repository root:

```sh
cargo test --offline --lib --manifest-path examples/backup_adaptation/Cargo.toml
cargo build --offline --release --lib --target wasm32-unknown-unknown --target-dir target/switch --manifest-path examples/backup_adaptation/Cargo.toml
cargo build --offline --release --lib --no-default-features --target wasm32-unknown-unknown --target-dir target/detect --manifest-path examples/backup_adaptation/Cargo.toml
python3 scripts/check-backup-adaptation.py
```

Results and ready-to-upload files: `runs/backup-adaptation-validation/`.
