# UDP catch-up: exact 100 ms logging and whole-second dip/catch-up pairs

This is the updated Fortnite candidate, kept separately from the original
`examples/udp_catchup` one-second logger and its historical claim artifacts.
Build both files together; version 3 logs are incompatible with the old detector.

```sh
make logger-udp-catchup-100ms detector-udp-catchup-100ms
make check-udp-catchup-100ms
make check-fortnite-run3
```

The [run 3 regression suite](../../tests/fixtures/fortnite-run3/README.md) uses
the actual 200-bin truth CSV, preserving peak-count bounds and ordinary-bin
ordering. It checks the measured history on its own and synthetic longer
histories, and tests generated worlds through both WASMs with raw-ingress audits.

## Measurement and rule

The existing five-way source-IP hashmap counts UDP **Data** packets at S2 host
ingress. The logger samples exact cumulative counters every 100 ms and retains
390 bins over [0,39) s. Bins are per source IP, not shared customer totals. The
IP, host port, packet size, and observed 56-packet/s rate are not hardcoded.

The detector sums each source's bins into aligned seconds [s, s+1). A second
with any unknown bin is unknown. For each candidate source:

1. `m` is the median of the known seconds 1–38, the mean of the middle pair
   when their count is even. Second 0 is partial and skipped. Require
   `m >= 20` packets/s.
2. A **pair** is a dip second `s` in 1–37 carrying at most `m/5` packets,
   followed by a catch-up second `s+1` carrying at least `1.6m`. With
   `M = 2m`, the comparisons are exact integers: `10*dip <= M` and
   `5*catchup >= 4*M`.
3. **Four or more pairs**, at any spacing, match.

This is the rule in [FORTNITE_EGG.md](../../FORTNITE_EGG.md), which the winning
team used for this egg. Their switches reported per-customer one-second counts
and the detector took the maximum over switches. Here only S2 logs, per source
IP, counting only UDP. It replaces the aligned 5 s cycle rule, which also
required three ordinary seconds after each catch-up and four back-to-back
cycles.

Run3 provides the motivating observation: eleven zero bins, then nine packets,
then 64–69, then five/six per bin, every 5 s. In whole seconds that reads 0,
about 2m, m, m, m with `m≈56`. A full 39 s history holds seven counted pairs,
from the holds at 5–35 s. The 20 seconds of measured history hold only three,
because the hold at 0 s falls in skipped second 0. They fail on their own; five
measured cycles would pass.

**Phases.** Only aligned seconds are tested. The run3 cycles pass when the
1.1 s hold starts 0–2 bins after a second boundary or 1–2 bins before one, and
fail when it starts 3–7 bins in; holds starting mid-second are missed. An
aligned hold must silence a whole second with its catch-up in the next. In
unit tests, holds of 1.0–2.5 s with a 5 s period pass and 0.7 or 0.9 s fail.
A 2 s hold pairs its second silent second with the catch-up, and longer holds
pull the median below the normal rate. Seconds outside the pairs and
sub-second shape inside the catch-up second (split, late, or oversized bursts)
are ignored.

## Missing samples, collisions, and bounds

- Skipped callbacks or missing arrays produce unknown bins. The first snapshot
  after a gap only reestablishes a baseline; its multi-interval delta is unknown.
  Only complete snapshots permit retroactive zeros before a new key first appears.
- An unknown second is neither a dip nor a catch-up and is left out of the
  median, so it removes only the pairs it falls in.
- The hashmap retains 320 exact keys in 64 buckets with five ways each. A sixth
  colliding key is not counted; the five resident keys keep exact counts and
  are still classified. Keys never evict, so a candidate that first sends after
  its bucket is full is never logged. Another flow from the same source IP can
  mask a pause.
- Counter decreases, changed keys, nonmonotonic sample ticks, impossible keys,
  packet-count overflow, unencodable qualifying counts, or more than 16
  qualifying sources produce an explicit invalid marker instead of profiles.
- Logging remains local to S2; there are no sample punts or report packets.
  This observes source ingress, not host generation times or receiver delivery.

## Format and callback budgets

Each record is **789 bytes**:

```
magic 0xc5:u8 | version 3:u8 | kind:u8 | cutoff_tick 390:u16 LE |
source_IP:u32 LE | packet_counts:[u16 LE;390]
```

Kind 1 is a candidate profile. Kind 2 invalidates the whole log. Count 65535
means unknown; exact counts 0–65534 are supported without logarithmic encoding.
The controller keeps u32 histories and rejects an unrepresentable qualifying
profile rather than clamping it. Empty negative logs return false. Malformed
headers, truncation, old versions, and conflicting duplicate profiles reject;
identical duplicate profiles are allowed. The detector independently reruns
the rule, with at most 16 distinct source profiles and a 24,576-byte input cap.

Measurements freeze at 39 s. At most 64 sources are classified per callback,
and no positive profile is written until all sources have been checked. At
most four profiles are then written per callback. With 320 sources and 16
qualifying profiles, the normal schedule finishes by the 39.7 s callback,
leaving time before the 40 s simulation end.

Second sums use plain loops because the switch classifies 64 sources per
callback under the 4,000,000-instruction ceiling. Measured in wasmtime for the
earlier rules, aligned seconds cost 14–18k fuel per source and the phase search
35–40k, and a 320-source world at 30 packets/s per source passed under a 3M
ceiling. The pair rule is one sort of 38 seconds and one pass over 37 pairs.
It was not separately measured; the 320-source simulations pass at the default
ceiling. Separately, 320 keys first
appearing in the same 100 ms tick need 3–4M fuel to allocate their histories;
this is unchanged from earlier versions.

| Resource | Budget |
|---|---:|
| Exact history payload per source in controller | 390 × 4 = 1,560 B |
| Histories for 320 sources, excluding maps/metadata | 499,200 B |
| Profile on wire | 789 B |
| Four profile payloads per callback | 3,156 B plus serialized action envelopes |
| Maximum positive log | 16 × 789 = **12,624 B** |
| Invalid marker | 789 B |

Native validation serializes the actual callback action vector and checks the
4,096-byte ceiling. Actual-WASM simulations also exercise the 320-key table,
sixteen simultaneous candidates, and rejected seventeen-candidate overflow.
If callbacks are severely delayed during final draining, a profile may never
be written. There is no claim that this bounded logger survives arbitrary delays.

## Validation and artifacts

`scripts/check-udp-catchup-100ms.py` creates same-author hypothesis controls,
including 10/100/200 ms bursts; 50/250/500/975 ms phase offsets; changed rates
and addresses; steady/on-off/excess/delayed bursts; shorter/longer quiet
intervals and 4/6 s periods; three/four/five events, four events from 0 s, and
lags starting at 20/25 s; wrong
protocol/switch; colliders before and after the candidate; and resource
pressure. Both 1.0 and 1.5 loads run through the simulator and actual WASMs.

The separate native audit reconstructs UDP host-ingress bins from raw simulator
packet events, using config-pipe timing rather than the logger's counters. It
compares every known emitted bin and rejects refused writes or unexpected write
times. This measurement check is distinct from the detector's classification.
Negative empty logs provide no emitted-bin comparison. These controls are not
independently authored and do not establish a hidden-egg win.

The checked-in [validation report](VALIDATION.json) preserves the tested hashes and outcomes.
Results and generated worlds: `runs/udp-catchup-100ms-spec-pairs-validation/RESULTS.json`.
Validated November 8, 2026 with the FORTNITE_EGG.md pair rule:
**74/74 simulator cases, 56/56 actual-WASM log checks, 4/4 raw-ingress audits,
14/14 native unit tests, and 12/12 release detector-only unit tests passed**.
The seven run3 fixture tests also passed in both configurations. The four raw
trace audits compared 7,410 emitted 100 ms bins to simulator ingress. All 30
practice egg runs and the three practice truth runs, at their answer-key loads,
read false with empty logs (`practice/PRACTICE.txt` in the same directory).
Earlier packages (`runs/udp-catchup-100ms-validation/`,
`runs/udp-catchup-100ms-three-bin-validation/`,
`runs/udp-catchup-100ms-dip-rebound-validation/`,
`runs/udp-catchup-100ms-any-phase-validation/`,
`runs/udp-catchup-100ms-aligned-cycles-validation/`) are separate directories
and are not overwritten.
The matching binaries are:

- `target/switch/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`
- `target/detect/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`

Prepared copies, build inputs, hashes, and validation evidence go in
`runs/udp-catchup-100ms-spec-pairs-validation/prepared/`. No upload or claim is performed
by these commands.
