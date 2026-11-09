# UDP catch-up: exact 100 ms logging and aligned 5 s cycles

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

1. `N` is the median of the known aligned seconds. Require `N >= 20`
   packets/s.
2. A **cycle** is five consecutive seconds: a dip carrying at most `N/5`
   packets (`5*dip <= N`), a catch-up carrying at least `1.5N`
   (`2*catchup >= 3*N`), then three ordinary seconds each within 75–125% of
   `N` (`3*N <= 4*x <= 5*N`).
3. Require **four back-to-back cycles**, with dips at s, s+5, s+10 and s+15,
   so the first dip comes by second 19.

This is the rule another team described after winning this egg: in whole
seconds, a 5 s cycle of a dip, a peak, then seconds at the median rate, four
times. The 75–125% ordinary band and the back-to-back spacing are our reading
of it. It replaces the phase-searched pair rule, which accepted four
dip/catch-up pairs at any spacing and at any one of the ten 100 ms phases.

Run3 provides the motivating observation: eleven zero bins, then nine packets,
then 64–69, then five/six per bin, every 5 s. In whole seconds that reads 0,
about 2N, N, N, N with `N≈56`. The 20 seconds of measured history hold four
such cycles and pass on their own.

**Phases.** Only aligned seconds are tested. The run3 cycles pass when the
1.1 s hold starts 0–2 bins after a second boundary or 1–2 bins before one, and
fail when it starts 3–7 bins in; holds starting mid-second are missed. Holds
from about 0.8 s to under 2 s pass when they start on a boundary. A period
other than 5 s, or a fourth cycle that would end after second 38, is rejected.
Sub-second shape inside the catch-up second (split, late, or oversized bursts)
is ignored as long as the next three seconds stay near `N`.

## Missing samples, collisions, and bounds

- Skipped callbacks or missing arrays produce unknown bins. The first snapshot
  after a gap only reestablishes a baseline; its multi-interval delta is unknown.
  Only complete snapshots permit retroactive zeros before a new key first appears.
- An unknown second fails any cycle it falls in and is left out of the median.
  Missing seconds outside the four cycles do not reject a source, but every
  run of four cycles includes second 19.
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
ceiling. This rule drops the phase search and was not separately measured; the
320-source simulations pass at the default ceiling. Separately, 320 keys first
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
intervals; three/four/five events and a lag starting at 20 s; wrong
protocol/switch; colliders before and after the candidate; and resource
pressure. Both 1.0 and 1.5 loads run through the simulator and actual WASMs.

The separate native audit reconstructs UDP host-ingress bins from raw simulator
packet events, using config-pipe timing rather than the logger's counters. It
compares every known emitted bin and rejects refused writes or unexpected write
times. This measurement check is distinct from the detector's classification.
Negative empty logs provide no emitted-bin comparison. These controls are not
independently authored and do not establish a hidden-egg win.

The checked-in [validation report](VALIDATION.json) preserves the tested hashes and outcomes.
Results and generated worlds: `runs/udp-catchup-100ms-aligned-cycles-validation/RESULTS.json`.
Validated November 8, 2026 with the aligned 5 s cycle rule:
**70/70 simulator cases, 55/55 actual-WASM log checks, 4/4 raw-ingress audits,
13/13 native unit tests, and 11/11 release detector-only unit tests passed**.
The seven run3 fixture tests also passed in both configurations. The four raw
trace audits compared 7,410 emitted 100 ms bins to simulator ingress.
Earlier packages (`runs/udp-catchup-100ms-validation/`,
`runs/udp-catchup-100ms-three-bin-validation/`,
`runs/udp-catchup-100ms-dip-rebound-validation/`,
`runs/udp-catchup-100ms-any-phase-validation/`) are separate directories and
are not overwritten.
The matching binaries are:

- `target/switch/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`
- `target/detect/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`

Prepared copies, build inputs, hashes, and validation evidence go in
`runs/udp-catchup-100ms-aligned-cycles-validation/prepared/`. No upload or claim is performed
by these commands.
