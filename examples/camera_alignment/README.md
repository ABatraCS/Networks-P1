# Aligned camera bursts exceeding 10 Mbit/s

**Status: not running; no submission planned.** Camera drops already won **Egg 9 · Traffic · The microburst** in claim 25 on Nov 8, 2026. See the [winning claim](../../runs/submit/claim-camera-drops/README.md). This alignment candidate was prepared locally but never submitted; its implementation and validation are retained for reference.

**Rule:** The same two sources repeatedly burst together onto S6 → S7, with their combined offered rate above 10 Mbit/s.

## Requirements versus truth observations

| Requirement | Run1 | Run2 | Run3 | New detector |
|---|---|---|---|---|
| Shared path | Cameras use S6 → S7; Cam-A attribution partly inferred | Both source cameras at S6, peers at S7 | Same; source ports 103 and 101 | Two distinct exact source IPs on distinct S6 host ports, both forwarded toward S7. Discover S7's port from keepalives; no fixed IPs. |
| Aligned bursts | No complete per-source 100 ms histories | Simultaneous peak bins; 103 occupied bins out of 390 per camera | **Identical 100 ms histories in [15,25)**; 11 complete paired bursts | Each burst is a maximal run of positive byte bins bounded by zero bins. Paired starts differ by **at most one bin** and share an active bin. |
| Joint rate exceeds 10 Mbit/s | Coarse counters cannot establish this test | Peak bound **19.23–20.97 Mbit/s** | Every one of the 11 bursts has a shared-bin peak whose conservative lower bound is **15.84 or 18.88 Mbit/s** | In at least one shared bin per matched burst, **`8 × (bytes_A + bytes_B) / elapsed_seconds > 10,000,000`** (8 bits per byte). At exactly 100 ms this means **more than 125,000 combined bytes**. |
| Repetition | Persistent loss, not a direct aligned-burst count | Repeated simultaneous peaks | **11 qualifying bursts in 10 s** | At least **8 distinct matched complete bursts** for the same pair during approximately **[1,39) s**. Each burst used at most once. |
| Coverage | Older format | Older format | Fine camera coverage only [15,25) | **Only the bursts used as evidence need complete coverage**, including a measured zero bin on each side. Missing samples invalidate nearby bursts, not the whole run. Eight usable matches anywhere in the capture suffice. |
| Delivery symmetry | Cam-B disadvantaged; Cam-A inferred | Cam-A disadvantaged | Both endpoint deficits **37.8%** | **No unequal-delivery requirement.** No delivery, ACK, drop, or retransmission predicate. |

Eight bursts and one-bin start tolerance are chosen hypothesis parameters, not published hidden-egg requirements. There is no exact recurrence period, burst-width limit, packet-size filter, per-source minimum rate, average-load ceiling, or prescribed quiet duration beyond a zero bin separating complete bursts. TCP and UDP positive-size Data both count. Retransmission attempts count because they consume offered bandwidth.

Ignore entire bursts touching either capture boundary; they do not contribute toward eight. Quiet intervals are measured zeros, not missing telemetry. Smooth overload, one burst, a single source, and clearly staggered bursts do not qualify. A third source's bytes cannot inflate the selected pair's rate.

## Measurement and limits

The S6 data plane counts every eligible positive-size Data packet's `size` before output queue admission. It records source IP, host ingress port, and harness-selected egress. Source host ports 100–163 are supported. Each must retain one source IP and one onward inter-switch egress; a mixed-identity or mixed-egress slot is excluded rather than merged. Host ports outside this supported range invalidate capture. S7 itself does not report, and no report packets are generated.

**Frequency: 10 Hz, one snapshot every 100 ms.** Scheduling follows absolute boundaries, so controller delay does not accumulate. The actual callback times, rounded down to microseconds, determine each rate's denominator. There is no 20 ms lateness cutoff: a stable 50 ms delay is acceptable. A missing snapshot leaves both adjacent intervals unknown; no bytes are spread across the gap. Snapshots start at 1 s to allow neighbor discovery and finish at 39 s. The logger drains at most two records per callback, finishing by about 39.4 s with eight sources.

This is alignment at **100 ms resolution**, not proof of simultaneous packet arrivals. Sub-bin offsets can be indistinguishable. Short bursts can be diluted below 10 Mbit/s by the averaging interval; low-volume traffic between bursts can merge them. The detector does not establish which source lost packets, that either source's standalone rate stays under capacity, or that an egg caused the pattern. Any two local sources satisfying this behavior can match. Fixed S6 → S7 placement and its advertised **10,000,000 bit/s** capacity are explicit scope assumptions.

Profiles explicitly distinguish unknown intervals from measured zero traffic. At most eight active valid sources toward S7 are logged; more invalidates the capture. Missing samples or unavailable counter snapshots leave local gaps. Bursts touching those gaps cannot count; other complete bursts remain eligible. Counter decreases, unstable metadata, absent neighbor discovery at freeze, or incorrect link capacity still invalidate capture. A four-byte `BAD1` log records invalid capture. A truncated final flush fails the detector's exact-length check.

The log contains one **1,540-byte header** and **1,528 bytes per source**: **4,596 bytes for two cameras**, maximum **13,764 bytes**. Four 64-slot counter arrays carry identity, bytes, egress, and invalidation counts. Two register arrays retain the first identity and egress. Worst-case serialized counter input fits 4,096 bytes; the largest pair of output records totals 3,068 bytes before action envelopes, also tested against the 4,096-byte limit.

## Validation and reproduction

```sh
make -C examples/camera_alignment check
python3 scripts/analyze-camera-alignment.py --decoder-root /tmp/networks-fortnite-review-5670e37
python3 scripts/package-camera-alignment.py
```

**81/81 simulations, 6/6 raw-trace audits, 8/8 native tests, and 6/6 detector-WASM gap tests passed.**

Version 2 removes the whole-capture coverage requirement and the 20 ms lateness cutoff. It uses `CAB2` records: zero timestamps mean missing snapshots, and `0xffffffff` byte counts mean unknown intervals. These markers must agree.

The checker uses 27 scenarios at loads 1.0, 1.25, and 1.5. Positives vary addresses, phase, 45 ms source offset, period, packet size, protocol, queue depth, ordinary TCP retransmissions, rate, and source count. Negatives cover staggered starts, overlapping bursts with late starts, insufficient combined rate, one sender, continuous overload, seven or fewer bursts, wrong path, split egress, one source feeding two peers, one steady source, source overflow. A stable 50 ms sampling delay is now positive. There are six full-trace audits, including eight sources and ordinary TCP at increased load. Native tests cover exact rate/count boundaries, start tolerance, partial bursts, malformed/truncated logs, unknown samples, and serialized budgets.

These are same-author hypothesis models, not independently authored or hidden claim worlds. The original first suite is preserved in `runs/camera-alignment-validation/INITIAL_RESULTS.json`: **26/27 passed**; the eight-burst fixture's first burst touched the capture boundary and only seven could count. That fixture (and its seven-burst counterpart) now starts at 2.05 s instead of 1.05 s, so its intended number of complete bursts is measurable. Expectations and detector thresholds were unchanged.

Run3's retrospective check fully decodes **47,295 bytes**, preserves the raw-log hash, and finds **11 aligned over-capacity bursts** using conservative quantized count bounds. This supports the premise; historical telemetry lacks the new full capture and cannot be passed to the new detector as a compatible truth test.

Results, generated worlds, trace audits, and binary hashes: `runs/camera-alignment-v2-validation/`. The local prepared package preserves the tested WASMs, source archive, validation, and this rule. No claim is submitted by these commands.

Source evidence: [Run2 cameras](../../runs/submit/run2/CAMERA_FINDINGS.md), [Run3 burst/sequence audit](../../runs/submit/run3/camera-sequence-analysis/FINDINGS.md), [Run3 drops](../../runs/submit/run3/drop-analysis/FINDINGS.md).
