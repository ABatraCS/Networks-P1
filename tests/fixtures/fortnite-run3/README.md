# Fortnite truth run 3 regression fixture

`bins.csv` is an unchanged copy of
[`runs/submit/run3/fortnite-analysis/bins.csv`](../../../runs/submit/run3/fortnite-analysis/bins.csv).
On November 8, 2026 it was re-extracted from the raw truth log with the matching
`3dfcac1` decoder and compared byte-for-byte. Full decode: 47,295 bytes, 2,189 records.

| Input | SHA-256 |
|---|---|
| `runs/submit/run3/team.log` | `caec5e7558b5fe7f7f90d7feb14ee4aa3233a556f1a1140effcfc368b0d922f9` |
| `bins.csv` | `d73ab6a1640f7910ba56157b7345da6ca97e4285d39c41c11a0c424a01573161` |

There are 200 covered UDP host-ingress bins for S2 physical port 103, nominally
[0,20) s. The last chunk's flag 1 means FINAL, not a coverage hole. The player
mapping is best effort: these are port aggregates, not proof of exclusive source
ownership. The four peak codes each bound an integer count to 64–69; neither
endpoint is an observed exact count. No sub-bin packet timestamps are recovered.
See the source [findings](../../../runs/submit/run3/fortnite-analysis/FINDINGS.md).

The tested hypothesis is recurring silence followed immediately by concentrated
recovery of deferred volume, then ordinary traffic. The current detector also
requires five non-startup events. That recurrence requirement is a design choice;
the 20-second truth sample cannot satisfy it.

## Run

```sh
make check-fortnite-run3
# Generate reviewable inputs and manifest without executing WASMs:
python3 scripts/check-fortnite-run3.py --generate-only
# Fast fixture and classification regressions only:
cargo test --offline --manifest-path examples/udp_catchup_100ms/Cargo.toml --test run3_truth
```

The native integration tests preserve the real ordinary-bin ordering and check:

- Coverage, four cycles of eleven empty bins, 9 then 64–69 packets, exact 5/6
  ordinary counts, and bounded cycle volume of 281–286 packets.
- All 1,296 allowed assignments of four peak values, with the unobserved tail
  left unknown. Each is insufficient for this detector.
- Synthetic repetition of each observed cycle at all six peak values, 50
  whole-bin phases, and three rate scales: 3,600 positive variants. Each also
  exercises the version 3 record parser under two source addresses.
- Startup exclusion, four versus five qualifying events, missing evidence,
  pauses without catch-up, excessive or late recovery, and zero recovery bins.
- A negative with unchanged five-second totals but recovery spread over a second.

The Python runner writes `MANIFEST.json`, compatible version 3 profile inputs,
and TOML worlds under ignored `runs/fortnite-run3-tests/`. It runs the actual
WASMs at loads 1.0 and 1.5, records artifact hashes and classification separately,
and audits emitted bins against a separate raw-packet ledger. At phase zero and
load 1, it additionally compares all 390 raw candidate bins to the fixture-derived
schedule, including negative worlds that emit no profile. `RESULTS.json` and
per-world audit text preserve the results. Full traces are temporary.

Validation on November 8, 2026: **7/7 native integration tests** passed in both
debug/default and release/detector-only builds; **27/27 actual-WASM profile
checks**, **42/42 simulator classifications**, and **42/42 raw-ingress audits**
passed. All 19 phase-zero, load-1 worlds also matched every intended candidate
bin, including negatives. The initial fixture scheduling bug and failed audit
results are preserved under `runs/fortnite-run3-tests/fixture-v1/`; nanosecond
rounding put an extra packet in some bins. The corrected generator places each
plant's stop between sends. Expected labels and detector logic were unchanged.

Every positive is explicitly a synthetic extension. The simulator model assumes
one candidate source, spreads each bin's packets over 80 ms with a 10 ms margin,
and adds an unrelated steady source on S2 plus competing link anomalies. Seeds,
IP, phase, expected answer, rationale, and exact modeled counts are in the manifest.
The 25/75 ms shifts are models of packet timing, not recovered truth timing.
Unknown telemetry is tested only as profile input, never converted into zero
traffic in a world. Measured-only cases keep [20,39) unknown.

These are same-author hypothesis controls. They test the current detector's rule
and measurement path, not the hidden egg definition. Converting these bounds to
a version 3 profile is not an end-to-end replay of the incompatible truth log.
No claim is submitted and claim ledgers are unchanged.
