# UDP catch-up: exact 100 ms logging and whole-second dip/rebound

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

The detector sums each source's bins into 39 aligned whole seconds [s, s+1).
A second with any unknown bin is unknown. For each candidate source:

1. `N` is the median of the known seconds. Require `N >= 20` packets/s.
2. A **pair** is a known second carrying at most `N/5` packets (`5*dip <= N`)
   immediately followed by a known second carrying at least `1.5N`
   (`2*rebound >= 3*N`).
3. Require **at least four pairs**, anywhere in [0,39) s, at any spacing.

This is the rule another team described after winning this egg (median rate at
least 20 packets/s, a second at about a fifth of it, the next at 1.5x or more,
at least four cycles), applied to our exact 100 ms log. It replaces the
five-event three-bin rule, whose claim failed; that rule needed the lag to
start by about 14 s, where four pairs only need a start by about 22 s.

Run3 provides the motivating observation: eleven zero bins, then nine packets,
then 64–69, then five/six per bin, every 5 s. In whole seconds that reads 0,
about 2N, N, N, N with `N≈56`. The 20 seconds of measured history hold four
such pairs and pass on their own.

**Accepted blind spot.** Whole seconds only see a 1.1 s hold that starts within
about 0.2 s after a second boundary, or about 0.1 s before one (the hold then
covers the next whole second). A hold starting about 0.3–0.8 s into a second
spreads its silence over two seconds and matches nothing. The winning rule
shares this, so its win suggests hidden holds are second-aligned. Sub-second
shape inside the rebound second (split, late, or oversized bursts) is ignored.

## Missing samples, collisions, and bounds

- Skipped callbacks or missing arrays produce unknown bins. The first snapshot
  after a gap only reestablishes a baseline; its multi-interval delta is unknown.
  Only complete snapshots permit retroactive zeros before a new key first appears.
- An unknown second is neither a dip nor a rebound and is left out of the
  median. Missing seconds elsewhere do not reject a source.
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
Results and generated worlds: `runs/udp-catchup-100ms-dip-rebound-validation/RESULTS.json`.
Validated November 8, 2026 with the whole-second dip/rebound rule:
**70/70 simulator cases, 51/51 actual-WASM log checks, 4/4 raw-ingress audits,
12/12 native unit tests, and 10/10 release detector-only unit tests passed**.
The seven run3 fixture tests also passed in both configurations. The four raw
trace audits compared 7,410 emitted 100 ms bins to simulator ingress.
Earlier packages (`runs/udp-catchup-100ms-validation/`,
`runs/udp-catchup-100ms-three-bin-validation/`) are separate directories and
are not overwritten.
The matching binaries are:

- `target/switch/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`
- `target/detect/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`

Prepared copies, build inputs, hashes, and validation evidence go in
`runs/udp-catchup-100ms-dip-rebound-validation/prepared/`. No upload or claim is performed
by these commands.
