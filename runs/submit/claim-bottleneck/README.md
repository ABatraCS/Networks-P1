# Unequal delivery across S6 → S7

Build and validate with `make check-bottleneck`. This produces:

- Logger: `examples/bottleneck/target/switch/wasm32-unknown-unknown/release/bottleneck.wasm`
- Detector: `examples/bottleneck/target/detect/wasm32-unknown-unknown/release/bottleneck.wasm`
- Generated worlds, logs, simulator output and results: `runs/bottleneck-validation/`

This is a separate logger/detector pair with a versioned format. Existing run2
telemetry cannot supply these measurements. No claim is submitted by these targets.

## Measurement

Keepalives discover the connecting ports. At S6 the data plane counts Data
packets whose `harness_egress` points to S7, before output queue admission. At
S7 it counts Data packets arriving on the port learned from S6. Both use the
actual source IPv4 address. ACKs and control packets are excluded. No packets
are punted for accounting: controller counters see every matching packet.

The SDK exposes `TimerEventW.port_drops`, including queue totals, but no
individual dropped-packet event. S6 accumulates that port's total refusals.
It includes control traffic, whereas the sender ledger counts Data packets.

The controller samples cumulative packet counters every 100 ms, aligned to
absolute clock boundaries to avoid accumulating the control-pipe delay. A
sender activity bit is set when at least four packets arrived in that sample.
Each second it publishes cumulative per-source counts and ten activity bits.
These bits identify coarse contemporaneous activity; they do not establish
packet-level overlap or queue occupancy. Sub-bin staggering remains ambiguous.
The first partial interval and missing sample intervals are marked invalid.

S7 reports directly back to S6, which logs both snapshots. Exact source keys
use four slots per low-six-bit bucket (256 slots total). A fifth colliding
source permanently invalidates observations; collisions never merge sources.
More than 32 sources also invalidates a snapshot. Reports are at most 465 bytes;
exports can be refused on worlds whose allowed report packet size is smaller.
Missing reports reject affected windows. Log writes stop at 24,576 bytes.
The counter arrays fit the controller input buffer, including populated keys.

## Decision and drain allowance

Require the same ordered pair of senders to qualify in two adjacent ten-second
windows, with complete snapshots across each window and its one-second guards:

- Each source offers at least 200 packets per window.
- Both are active in at least four of the same 100 ms bins.
- The worse sender's conservative loss bound is at least 30%.
- Its loss bound exceeds the better sender's upper loss bound by 20 percentage points.
- Combined deficit bounds agree with port drops: lower deficits do not exceed
  outer-window drops (eight-packet slack), and inner-window drops do not exceed
  upper deficits plus 100 packets of control/boundary allowance.

For offers in `[start, stop]`, arrivals in `[start−1, stop+1]` give an upper
bound on that cohort's delivery, while arrivals in `[start+1, stop−1]` give a
lower bound. This deliberately sacrifices sensitivity instead of treating
packets near boundaries as lost. **These bounds assume all delivered packets
cross the hop within one second.** The API does not expose queue occupancy;
this is a documented operating assumption, not a measured guarantee. Longer
queues/delays require a larger guard. Counter resets, conflicting duplicates,
malformed/truncated records and incomplete windows cannot establish detection.
There is no 25 ms burst rule. Thresholds are provisional hypothesis parameters.

## Controls and interpretation

`scripts/check-bottleneck.py` constructs and runs eight actual simulator/WASM
controls: overlapping bursts, swapped source identities, reversed first-arrival
order with overlap, staggered bursts, each sender alone, similar fractional
loss, and smooth traffic at the same average offered rates. Unit tests also
cover draining traffic, missing telemetry, absent/unexplained drops, identities,
persistence and malformed logs.

The overlap fixture is intentionally an observational positive: about 6% loss
for one source and 86% for the other. The bursty sender also loses about 85%
alone. Therefore the suite exposes the limit of this hypothesis: **a positive
means persistent unequal delivery during coarse overlap, supported by port
drops; it does not prove competition caused the imbalance.** The solo and
staggered controls are essential when making a causal claim. The smooth fixture
has 12 Mbps average input into 10 Mbps, so it still has general congestion;
its guarded delivery fractions do not meet the unequal-loss rule.

## Binary format (little endian)

Each snapshot is `[0xb7, version=2, side:u8, invalid:u8, count:u8,
second:u32, cumulative_port_drops:u64]`, followed by `count` rows of
`[source_ipv4:u32, cumulative_packets:u64, activity_mask:u16]`.
The mask describes the preceding second; bit zero is its first 100 ms sample.
Only sides 6 and 7, at most 32 rows, masks below 1024, and packet totals below
2^32 are accepted. Exact duplicate snapshots are harmless. The separate format
is not readable by `our_logger`'s print tool; the validation script decodes it.

### Exactly what is logged

S6 writes its own snapshots and the S7 snapshots it receives. Each record is
17 header bytes plus 14 bytes per source, with no padding:

| Byte offset | Field | Meaning |
| --- | --- | --- |
| 0 | `0xb7: u8` | Record marker. |
| 1 | `2: u8` | Format version. |
| 2 | `side: u8` | Observing switch, 6 or 7. |
| 3 | `invalid: u8` | 1 means this snapshot cannot support a decision; otherwise 0. |
| 4 | `count: u8` | Number of source rows, 0–32. |
| 5–8 | `second: u32` | Observation time label, not report arrival time at S6. |
| 9–16 | `cumulative_port_drops: u64` | Total drop deltas collected since discovering the other end's port. S6 records drops toward S7; S7 records drops toward S6. Only S6's drop totals enter the loss decision. |
| 17 + 14i | `source_ipv4: u32` | Exact source IP of row i, sorted numerically. |
| 21 + 14i | `cumulative_packets: u64` | At S6: Data packets offered toward S7. At S7: Data packets received from S6. Cumulative since accounting was enabled, not a per-second delta. |
| 29 + 14i | `activity_mask: u16` | Ten bits for the preceding second, each set for a sample with at least four additional packets from this source. Only S6's masks enter the overlap decision. |

Inactive sources remain in later valid snapshots with unchanged cumulative
counts and a zero activity mask. A source absent from a valid snapshot is
treated as having count zero; an absent snapshot is unknown, never zero.
Invalid snapshots contain zero source rows. They still carry side, time and
drop totals. No payloads, destination IPs, packet IDs, individual drop owners,
queue occupancy, byte counts, or per-queue drop breakdowns are serialized.

The time label is computed as `tick = (now_ns + 1_000_000) / 100_000_000`,
then `second = tick / 10`; snapshots are emitted when `tick % 10 == 0`.
Sampling includes controller scheduling delay, so the bits are coarse time
bins rather than exact packet timestamps. The current dictionary bucket is
`(source_ipv4 + 1) & 63`, with four slots per bucket.

### Exact Boolean decision

The detector returns only `true` or `false`; it does not output the winning
pair, a loss estimate, or a cause classification.

1. Decode the entire log. Return `false` for malformed or truncated records,
   duplicate source rows, unsupported headers, invalid mask bits, or packet
   totals above `2^32 − 1`. Index snapshots by `(side, second)`: identical
   duplicates are accepted, conflicting duplicates return `false`.
2. For each side, sort by time and check all valid snapshots. Decreasing
   cumulative drops or source counts return `false` for the whole log.
   A previously positive source disappearing from a valid snapshot also
   counts as a decrease. Invalid snapshots are skipped in this check.
3. Let `end = min(latest logged second, 3600)`. Examine starts
   `s = 2, 12, 22, …` while `s < end.saturating_sub(11)`, with `e = s + 10`.
   This is a fixed grid, not a sliding window at every second. Require both
   sides' valid snapshots at every integer second from `s−1` through `e+1`.
   Any missing or invalid snapshot clears all current persistence streaks.
4. For every source in S6's snapshot at `e+1`, calculate:

   ```text
   O = S6_count(e)   − S6_count(s)
   R_outer = S7_count(e+1) − S7_count(s−1)
   R_inner = S7_count(e−1) − S7_count(s+1)
   L = max(0, O − R_outer)   # lower bound on lost packets
   U = max(0, O − R_inner)   # upper bound on lost packets
   D_outer = S6_drops(e+1) − S6_drops(s−1)
   D_inner = S6_drops(e−1) − S6_drops(s+1)
   ```

   Require `D_outer > 0`, `sum(L) <= D_outer + 8`, and
   `D_inner <= sum(U) + 100`. Sums include every source in that snapshot,
   including sources below the candidate traffic threshold. Failure ends
   all streaks for this window. The bounds assume transit takes at most one
   second; the detector does not verify that assumption.
5. Test every distinct ordered pair `(A, B)` with `O_A >= 200` and
   `O_B >= 200`. A is the proposed worse-delivered source. Require all of:

   ```text
   sum(popcount(S6_mask_A(t) & S6_mask_B(t)), t=s+1..e) >= 4
   L_A / O_A >= 0.30
   L_A / O_A − U_B / O_B >= 0.20
   ```

   The implementation uses integer cross multiplication, not rounded
   percentages. The overlap requirement is four bins total across ten
   seconds, not four per second or four consecutive bins.
6. Retain streaks only for pairs satisfying every condition in this window.
   Return `true` immediately when the same ordered pair qualifies in two
   successive windows. Changing the losing source does not continue a streak.
   If no pair achieves that, return `false`.

A `false` result also covers insufficient or unusable evidence; it does not
certify fair delivery. A later missing window does not revoke a positive
already found. Whole-log decoding, conflict checks and monotonicity checks
still happen before any window can return `true`.
