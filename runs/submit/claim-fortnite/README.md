# Fortnite claim (held packets released as a burst)

**Won as claim 22 (Nov 8, 2026): Egg 13 · Traffic · Fortnite cheater.** The
reply is in `RESULT.txt`.

Switch and detector pair for a UDP source that goes silent for about a
second, then releases the held packets at once. In truth run 3 the Fortnite
player at S2 p103 did this every 5 s.

## Rule

- S2 logs each UDP source's host-ingress packets in exact 100 ms bins over
  [0, 39) s.
- N is the median of the known aligned seconds; N must be at least 20/s.
- A pair is a one-second window with at most N/5 packets, then the next
  window with at least 1.5N.
- YES when four pairs share one of the ten 100 ms phases.

Phase 0 is the aligned whole-second rule another team won egg 13 with.

## Limits

- The median counts the zero seconds before a source first sends, so a
  source that starts after about 15 s can read NO.
- All four pairs must share one phase, so a period that is not a whole
  number of seconds is missed.

Validation: 70/70 simulator worlds, 52/52 WASM log checks, 4/4 raw-ingress
audits, 13/13 native and 11/11 release detector tests, 7/7 run 3 tests, and
practice truth a/b/c at three loads without a crash. The full report is
`examples/udp_catchup_100ms/VALIDATION.json`; source in
`examples/udp_catchup_100ms/`. Reproduce with `make check-udp-catchup-100ms`.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
The earlier five-cycle pair in `runs/submit/claim-udp-catchup/` did not win
and is superseded.
