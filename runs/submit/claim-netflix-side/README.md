# Netflix side-stream claim v2 — won egg 1 (claim 14)

Claim 14 won **Egg 1 · Customer · Netflix side channel** on Nov 5, 2026,
3:04pm. Score 88 -> 92; easy (4 points). See RESULT.txt.
The old exact-size v1 pair was superseded before submission.

Rule: persistent smaller TCP component at S3 to the ordinary bulk peer;
ACKs track the learned dominant component, leaving a positive shortfall;
the measured smaller component averages strictly below 500 bytes.
No exact 200/1000-byte tests remain. See examples/netflix_side/README.md for
remaining thresholds, the learned-largest-size classifier, and limitations.

Validation: 120/120 simulations, 10/10 Rust tests, 17/17 WASM log tests,
and six trace audits matching six counters across 468 port-seconds.
Maximum observed log 9,048 bytes, cap 24,576. Packaged replay 120/120.
Run `make check-netflix-side` to reproduce. These are local results only.

SOURCE.tar.gz plus BASE_COMMIT identifies the uncommitted build sources.
SOURCE_SHA256SUMS and SHA256SUMS identify source and the exact WASM pair.
Original truth logs lack exact size groups and reject as incompatible;
TRUTH-CHECK files are conditional aggregate evidence, not detector passes.
RESULT.txt transcribes the user-supplied reply. Both submission ledgers are
updated. Preserve the submitted binaries, checksums and original source snapshot.

Destination allowance now <10 total, with no separate per-second zero rule.
11 unit tests and replay of all 120 simulation logs pass after this change.

REALISTIC-RESULTS.json records the additional unchanged realistic-baseline
check: 4,524-byte logs at loads 1/1.25/1.5, complete capture, detector false.
That baseline models Netflix as uniform 988-byte packets, so it omits the
suspected side component and is a negative control, not a faithful positive.

The source snapshot retains the pre-submission documentation. Current README
files additionally record the accepted destination interpretation and server
win; these later documentation edits do not alter submitted build provenance.
