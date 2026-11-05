# S11–S12: cumulative packet counts

**Won egg 16 · Link · The leaky link, claim 13 (November 5, 2026).**
See `runs/submit/claim-wireloss/` for the exact binaries and reply.

`make check-wireloss` builds the logger and detector, runs unit tests and
controlled simulations at 1.0, 1.25 and 1.5 load, then checks the original
truth logs with the separate legacy detector. Nothing is submitted.

## Measurements

At both ends, the data plane counts every observable Data and ACK packet:

- Offered to the link, using `harness_egress` before queue admission.
- Received from the link, using `ingress_port`.

These are cumulative u64 counters, separately for Data and ACKs. Data includes
TCP and UDP. No packet-size conversion, customer identity, route reconstruction,
ACK-per-data assumption, or traffic sampling is used. Keepalives only discover
the neighboring port. The detector sums Data and ACK counts per direction;
it compares that direction's own offered and received counts.

Counters run from startup on switch ports 0–7, so different neighbor-discovery
times do not create different counting baselines. Host ports are excluded.
The harness must provide its normal forwarding metadata. Counts describe packets
visible to its data-plane callback; packets the harness discards before that
callback (for example exhausted TTL) cannot be accounted for as arrivals.

Each endpoint samples cumulative counters and cumulative port refusals once per
second. S11 logs locally; S12 sends its newest three snapshots directly to S11,
so one lost report need not lose a sample. Identical duplicates are deduplicated.
Control packets and protocol 95 (reserved for these reports) are not counted.
Logs stop at 24,576 bytes. Typical complete log: 78 records, **4,368 bytes**.

## Persistent loss decision

For each direction, independently, compare differences of cumulative counters
across three disjoint intervals: `[2,12]`, `[12,22]`, `[22,32]` seconds.

```
offered  = Δnear.offered_data + Δnear.offered_ack
received = Δfar.received_data + Δfar.received_ack
deficit  = offered - received
```

Require all three intervals in both directions to have:

- At least 400 offered packets.
- Zero recorded port refusals. The refusal counter includes controls, so the
  detector rejects queue drops rather than pretending to know their class.
- A deficit between 2% and 10% of offered packets.
- Loss fractions differing by no more than four percentage points between
  any two intervals in the same direction.

The parser consumes the whole log and rejects malformed frames, conflicting
snapshots, counter decreases, port changes and invalid captures. Paired
observations must be within 10 ms; individual snapshots must lie within 20 ms
of their labeled second. Missing interval boundaries mean insufficient evidence
(false). Missing intermediate reports do not matter: totals are cumulative.

A fixed in-flight backlog cancels when taking differences. A transient outage
cannot pass just because its deficit remains in the cumulative total. This
still assumes in-flight/queued packet changes are small over ten-second windows:
a persistently growing queue can resemble persistent loss until it drains or
drops. The logger does not measure queue occupancy or prove every packet has
finished transit. Thresholds describe the observed loss pattern, not hidden
grader criteria; false also means insufficient evidence.

## Original truth logs

The original logs do not contain these counters. The new detector deliberately
rejects their format; it cannot be honestly tested on measurements never saved.
`src/legacy.rs` retains the previous byte-based detector for comparison, available
only in native builds with `--features legacy` and `check --legacy FILE`.
Both original truth logs still return true through that **legacy** check.
The new claim WASMs contain no legacy code or packet-size assumptions.
The old `our_logger` wireloss feature and `runs/wireloss-validation/` artifacts
remain available for historical reproduction, but the Make targets use this
new standalone package.

## Build and validation artifacts

- Logger: `examples/wireloss/target/switch/wasm32-unknown-unknown/release/wireloss.wasm`
- Detector: `examples/wireloss/target/detect/wasm32-unknown-unknown/release/wireloss.wasm`
- Packaged pair and hashes: `runs/wireloss-packets-validation/`
- Results: `results.json`; per-interval counts: `*.counts.txt` in that directory.

Validation includes clean links, 5% loss at two seeds, 7% loss, wrong-link loss,
1%/30% loss, short loss, queue congestion, long delay, changed packet sizes,
steady traffic, an outage, late-onset loss, and unequal bidirectional UDP
traffic with zero ACKs. Synthetic unit tests additionally check changing loss
fractions, constant in-flight counts, one-way loss, clock skew, resets,
missing boundaries, malformed records and duplicate reports.
