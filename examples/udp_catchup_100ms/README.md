# UDP catch-up: exact 100 ms logging and split-bin recovery

This is the updated Fortnite candidate, kept separately from the original
`examples/udp_catchup` one-second logger and its historical claim artifacts.
Build both files together; version 3 logs are incompatible with the old detector.

```sh
make logger-udp-catchup-100ms detector-udp-catchup-100ms
make check-udp-catchup-100ms
```

## Measurement and rule

The existing five-way source-IP hashmap counts UDP **Data** packets at S2 host
ingress. The logger samples exact cumulative counters every 100 ms and retains
390 bins over [0,39) s. Bins are per source IP, not shared customer totals. The
IP, host port, packet size, and observed 56-packet/s rate are not hardcoded.

For each candidate source:

1. Find a contiguous run of **9–15 covered zero-packet bins** (0.9–1.5 s).
   Require a covered one-second baseline before it, excluding startup silence.
2. Try the **first two**, then the **first three**, consecutive nonzero bins
   immediately after the zero run. Sum them; never demand that one bin contain
   the entire burst. Never skip an intervening zero or unknown bin to find a
   later burst. For two-bin recovery the third bin must be at most
   `ceil(1.25*N/10)` packets (and may be zero). A still-large third bin forces
   the three-bin check, preventing acceptance of a small prefix of an
   oversized burst.
3. Learn an ordinary packets/second baseline `N` from the median of fifteen
   one-second blocks: three after each of five events. These blocks start after
   the first three recovery bins. Require `N >= 10` and every before/after
   baseline block to be within 75–125% of `N`.
4. For `q` zero bins and `k` recovery bins, require recovered packet volume `R`
   to be within **75–125% of `N × (q+k)/10`**. This accounts for both the
   deferred traffic and ordinary traffic during recovery. Evaluate the integer
   inequality `3*N*(q+k) <= 40*R <= 5*N*(q+k)`; there is no rounding tolerance
   added and no separate five-second total limit.
5. Require **five consecutive qualifying events**, with successive zero-run
   starts 49–51 bins apart. Each event may qualify using a different `k`.

The five-event / roughly five-second requirement retains the earlier candidate's
recurrence assumption. The quiet-length range and ±25% bands are explicit design
choices for this hypothesis, not published grader requirements. The timing rule
allows a one-bin shift in successive starts, not arbitrary recurrence periods.

Run3 provides the motivating observation: eleven zero bins, then nine packets,
then 64–69, then five/six per bin. With `N≈56`, the first two recovery bins sum
to 73–78 versus an expected 72.8. It passes the recovery condition even though
the spike is split. Run3 only supplies 20 seconds of detailed history; it cannot
establish an end-to-end pass for this five-event detector. The native repeated
shape test is explicitly a synthetic extension of the observed shape.

## Missing samples, collisions, and bounds

- Skipped callbacks or missing arrays produce unknown bins. The first snapshot
  after a gap only reestablishes a baseline; its multi-interval delta is unknown.
  Only complete snapshots permit retroactive zeros before a new key first appears.
- Every bin in an event's before/quiet/recovery/after interval must be known.
  Missing bins outside a selected five-event window do not reject it.
- The hashmap retains 320 exact keys in 64 buckets with five ways each. A sixth
  colliding key invalidates all sources in its bucket. Keys never evict. Another
  flow from the same source IP can mask a pause.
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
intervals; four/five events; wrong protocol/switch; collisions; and resource
pressure. Both 1.0 and 1.5 loads run through the simulator and actual WASMs.

The separate native audit reconstructs UDP host-ingress bins from raw simulator
packet events, using config-pipe timing rather than the logger's counters. It
compares every known emitted bin and rejects refused writes or unexpected write
times. This measurement check is distinct from the detector's classification.
Negative empty logs provide no emitted-bin comparison. These controls are not
independently authored and do not establish a hidden-egg win.

The checked-in [validation report](VALIDATION.json) preserves the tested WASM hashes and outcomes.
Generated worlds and local results: `runs/udp-catchup-100ms-validation/RESULTS.json`.
Validated November 7, 2026: **58/58 simulator cases, 42/42 actual-WASM log
checks, 4/4 raw-ingress audits, 9/9 native tests, and 7/7 release detector-only
tests passed**. The four audits compared 7,410 emitted 100 ms bins to raw
ingress. An earlier resource fixture exceeded its shared host link's capacity;
the preserved `fixture-pressure-v1/NOTE.txt` explains the corrected input rate.
The matching binaries are:

- `target/switch/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`
- `target/detect/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm`

Prepared copies, build inputs, hashes, and validation evidence go in
`runs/udp-catchup-100ms-validation/prepared/`. No upload or claim is performed
by these commands.
