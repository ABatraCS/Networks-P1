# Claim 25: The microburst — won

The Nov 8, 2026 11:24pm reply confirms **Egg 9 · Traffic · The microburst**,
adding **8 points (medium)**: 156 → 164. See [RESULT.txt](RESULT.txt).

The user identified this as camera drops. The preceding Downloads pair,
`switch-cam-traffic-based-simple.wasm` and `detect-cam-traffic-based-simple.wasm`,
was verified byte-for-byte against `runs/camera-drops-validation/prepared-relaxed/`
and copied here without rebuilding. The screenshot does not display hashes.

Rule: S6→S7 has **≥10 non-report queue refusals and 0 < offered load ≤70%**
in **at least 20 observed adjacent-second intervals**, using snapshots at
seconds 2–32. Missing snapshots and late callbacks are allowed; load uses
actual elapsed time. See [requirements](REQUIREMENTS.md).

Local validation preserved here: 6/6 simulator cases, 5 native tests,
3 detector-WASM missing/late/insufficient-data cases, and 62 trace-counter checks.
The server confirms this pair matched the egg; it does not establish that
every threshold is necessary or that a shallow queue is the hidden cause.

`PREPARATION_README.md` and `PREPARATION_SHA256SUMS` retain the original
preparation status and manifest (the latter uses the original preparation
filenames). `BASE_COMMIT`, `SOURCE_SHA256.json` and `SOURCE.tar.gz` preserve
the dirty-source build inputs. The source archive's contents were hash-verified.
WASMs and the source archive remain local and ignored. `SHA256SUMS` covers
this claim archive's files.
