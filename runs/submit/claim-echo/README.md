# Echo claim (every data packet sent twice)

**Won as claim 18 (Nov 8, 2026): Egg 8 · Traffic · The echo.** The reply is
in `RESULT.txt`.

Switch and detector pair for a customer that sends every data packet twice
(kit `echo` flag), as Vault does at S3 in truth runs 1-2. Local egg number 35;
the test-world labels are ours, not the hidden grader's.

## Rule

- Logged per host port: runs of repeated (seq, size) data packets, split by
  any ack going back out that port.
- An interval passes with at least 40 closed runs and at most a fifth odd.
- YES when one (switch, port) passes 3 intervals. Echo with impairment counts.
- Not tied to Vault's address or S3.

The ack split separates echo from retransmits. Without it, a spurious
retransmit band (RTT between 1x and 1.5x the pacing interval) sends
s, s, s+1, s+1 and reads as echo; three test worlds cover it.

## Limits

- An echo below 10 pairs a second falls under the 40-run floor and reads NO.
- Truth logs do not hold the 0xec records, so the detector could not be run
  on `submissions/run1/team.log`. Truth-like worlds stand in for it.

Results are in `RESULTS.txt`, worlds in `worlds/echo/README.md`, source in
`examples/echo/`. Reproduce with `make check-echo`.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
