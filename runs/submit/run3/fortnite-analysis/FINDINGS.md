# Fortnite in truth run 3: silence followed by a concentrated catch-up spike

Analyzed November 7, 2026. Raw log retrieved from commit `3dfcac1` and decoded
using that revision's Rust decoder. No detector changed or claim submitted.

The new observation is the distribution **inside** the old double-count second:
eleven covered zero-packet 100 ms bins, nine packets in the next bin, 64–69 in
the following bin, then an immediate return to five or six packets per bin.
This same shape occurs at cycle starts 0, 5, 10 and 15 seconds. The first is a
startup interval; the other three have measured activity preceding the pause.

![Measured timing at two resolutions](fortnite-pattern.png)

## Direct evidence

| Property | Observation |
|---|---|
| Observation point | UDP Data entering S2 from physical app port 103, before onward network forwarding |
| Attribution | Source mapping at 1.202031552 s associates `10.42.152.200` with p103; `customers.txt` names the exact /32 Fortnite player |
| Scope | Physical-port aggregate; no other source is mapped to p103 in the log, but mappings are best effort and do not prove exclusive ownership |
| History | Exactly 200 unique, covered bins, nominal [0,20) s; no duplicate or missing bins |
| Ordinary activity | 148 post-recovery bins: 56 bins contain five packets and 92 contain six; 832 packets / 14.8 s = 56.216 packets/s |
| Silence | Eleven consecutive covered zero bins at [0,1.1), [5,6.1), [10,11.1), [15,16.1) s |
| First active bin | Exactly nine packets, starting at 1.1, 6.1, 11.1 and 16.1 s |
| Peak bin | 64–69 packets, starting at 1.2, 6.2, 11.2 and 16.2 s; about 11.4–12.3 times the mean ordinary bin |
| Following bins | Immediately return to exact five/six packet counts |
| Cycle volume | Each five-second cycle bounds to 281–286 packets, versus about 281.08 at the measured ordinary rate |
| Sampling timing | S2 reports offsets from nominal 100 ms boundaries between 0 and 2,094,912 ns; nominal labels are not exact packet timestamps |

The count codec preserves small numbers here exactly, including 0, 5, 6 and 9.
The peak code denotes an interval, so neither its midpoint nor its upper bound
is an observed exact count. CSV and plots retain the bounds.

For example, the second cycle is:

| Nominal interval | UDP packets |
|---|---:|
| 5.0–6.1 s | 0 across all eleven bins |
| 6.1–6.2 s | 9 |
| 6.2–6.3 s | 64–69 |
| 6.3–10.0 s | 5–6 per 100 ms |

The two recovery bins contain 73–78 packets rather than the ordinary ~11.24.
Their excess is 61.76–66.76 packets; eleven missing ordinary bins would contain
~61.84. Thus the measured volume is consistent with traffic deferred through
the pause and released in a short burst. Ordinary on/off sending that simply
discards demand during the quiet interval does not explain this conserved volume.

An additional coarse check: the basic p103 counter at 20.002001984 s records
1,126 ingress packets and 225,000 bytes. At 200 bytes per data packet this is
consistent with 1,125 data packets plus one zero-byte control, and a 56.25/s
long-run rate. Basic counters include controls and all protocols, so this is a
consistency check, not an independent exact per-bin UDP reconstruction.

## What the earlier captures hid

Both legacy logs were re-decoded completely from raw bytes for this analysis.
All 39 S2 traffic seconds are present. `analyze.py` uses the existing chronological
held-counter reconstruction; repeated held values are not newly observed packets.

| Capture | First five one-second packet counts | Attribution |
|---|---|---|
| Run1 | 309, 383, 344, 346, 343 | All S2 ingress UDP; player not separately identified |
| Run2 | 0, 94, 47, 47, 47 | Player /32, held-counter reconstruction |
| Run3 | 0, 112–117, 56, 57, 56 | p103 UDP history, summed from measured 100 ms bounds |

Run1's five-second dip/rebound repeats in aggregate; it cannot independently
identify the player or recover its timing. Run2 isolates the player and clearly
shows approximately twice the normal volume in the rebound second. Run3 reveals
that this second contains another quiet bin, two burst-affected bins, and seven
ordinary bins. It is **not a whole second of steady double-rate sending**.

The earlier `runs/fortnite-phase-shifts/plot.py` explicitly assumed uniform
traffic within each one-second bin. That was a model, not a recovered trace.
Run3 supplies direct evidence against using that uniform model for this capture's
rebound. It does not retroactively establish run2's subsecond timing.

## Mechanism and remaining limits

- **Supported hypothesis:** a repeated pause at or before S2 host ingress,
  followed by deferred-volume catch-up. A sender deliberately scheduling the
  same burst remains an alternative. Logs do not expose packet creation times.
- **Location:** this pattern is counted at the source attachment, so a later
  network queue alone cannot create these source-ingress counts. It does not
  establish whether the application, host-side buffering, or another upstream
  mechanism caused the pause.
- **Not a reporting hole:** all 200 UDP-history bins are explicitly valid.
  These are cumulative data-plane counters, independent of pair-inventory
  logging omissions or learned destination-counter installation.
- **Duration:** eleven empty bins establish approximately 1.1 s of measured
  silence. They do not establish the exact packet-to-packet gap or gate-open
  time. The two active recovery bins could contain one short burst crossing
  their boundary; they do not prove two releases or a 200 ms drain duration.
- **Duplicates/delivery:** zero equal-highest and below-highest observations
  are recorded for p103 at the final cutoff, but these coarse sequence counters
  do not establish uniqueness or continuity. Host ingress is not peer delivery.
- **Coverage:** the detailed sample stops at 20 s by design. Four displayed
  cycles do not provide the five non-startup cycles required by the existing
  `udp_catchup` rule. No actual detector pass or hidden-egg identity is claimed.

## Provenance and reproduction

- `team.log`: 47,295 / 47,295 bytes decoded; 2,189 records.
- SHA-256: `caec5e7558b5fe7f7f90d7feb14ee4aa3233a556f1a1140effcfc368b0d922f9`.
- Submitted WASM source is documented as `bc1c79a` in `../BUILD.md`.
- Decoder source: `3dfcac1`, extracted at `/tmp/networks-run3-read-3dfcac1`.
- `extract.rs` extracts the decoded `Record::Fine(Report::Fortnite)` rows;
  it asserts full raw-log decoding and rejects unbounded overflow codes.
- `analyze.py` checks coverage and duplicate identities, reconstructs legacy
  traces directly from their raw logs, and writes `summary.json`, `seconds.csv`,
  `fortnite-pattern.png`, and `fortnite-pattern.svg`.
- `bins.csv` preserves every original count code, count interval and chunk flag.

From the repository root, with the matching decoder tree available:

```sh
cp runs/submit/run3/fortnite-analysis/extract.rs /tmp/networks-run3-read-3dfcac1/examples/our_logger/src/bin/fortnite_extract.rs
cargo build --offline --release --bin fortnite_extract --manifest-path /tmp/networks-run3-read-3dfcac1/examples/our_logger/Cargo.toml
/tmp/networks-run3-read-3dfcac1/examples/our_logger/target/release/fortnite_extract runs/submit/run3/team.log > runs/submit/run3/fortnite-analysis/bins.csv
MPLCONFIGDIR=/tmp/mpl-cache python3 runs/submit/run3/fortnite-analysis/analyze.py
```
