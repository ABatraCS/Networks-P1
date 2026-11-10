# Claim 23: Sync late start — no new egg

The November 8, 2026, 10:32pm reply reports **no new egg**, **140 points**,
and **23/30 claims used**. See [RESULT.txt](RESULT.txt) for the transcription
and the boundary between screenshot evidence and conversation-based artifact
attribution.

This archive preserves the version 4 pair copied to Downloads immediately
before the reply: [switch.wasm](switch.wasm) and [detect.wasm](detect.wasm).
Both match `runs/sync-late-start-v4-validation/prepared/` and the verified
Downloads copies. Nothing was rebuilt for this archive.

The rule observes individual TCP sources at S1. It requires an initial silent
interval with first activity at nominal 10–26 seconds, at least three complete
bursts of 5–15 active 100 ms bins and at least 31 packets each, burst starts
35–45 bins apart, at least 25 zero bins between complete bursts, and complete
burst volumes within 75–125% of their upper median. A cutoff-clipped final
burst is ignored. There is no end-of-run recency requirement. All 390 measured
bins must be known. Full requirements are in [REQUIREMENTS.md](REQUIREMENTS.md).

Local validation remains **126/126 simulator runs, 694/694 actual-WASM log
tests, 10/10 raw-ingress audits, 9/9 native tests and 7/7 detector-only tests**.
Those same-author controls did not establish hidden-test acceptance. The
server reply supplies no failure diagnosis; it does not prove that the
observed delayed-start behavior is background.

`SOURCE.tar.gz` and `SOURCE_SHA256.json` preserve the prepared build inputs.
`BASE_COMMIT` identifies the checkout base, not a commit containing all new
files. `PREPARATION_README.md` and `REQUIREMENTS.md` retain their original
pre-submission wording as historical snapshots. This README and RESULT.txt
state the current server outcome. `SHA256SUMS` verifies the archived files.
