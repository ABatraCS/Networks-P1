# In-step claim (two cameras bursting together on S6 -> S7)

Switch and detector pair for two sources that send line-rate bursts in
the same 100 ms bins about once a second, overflowing S6's port toward
S7. In truth run 3 these are Cam-A (10.31.27.x) and Cam-B (10.19.251.x)
at S6, each sending ~160 packets per burst. Local egg number 38; the
test-world labels are ours, not the hidden grader's.

Sent as claim 21: no new egg won (`RESULT.txt`).

## Rule

- Logged at S6: each source's data packets offered to the port toward
  S7 (learned from S7's keepalive) and the port's drops, in 100 ms bins.
- A shared burst is a maximal run of bins where either source sends at
  least 10 packets, with each source sending 105-195 packets in the run
  and the port refusing at least a tenth of them (run's bins plus the
  next bin).
- YES when some pair, over at least 20 valid seconds, has 0.75-1.25
  shared bursts a second, with at least 4/5 of each source's packets and
  of the port's drops in shared bursts.
- Not tied to either camera's address. Invalid seconds split bursts; a
  malformed log is NO.

## Limits

- The 105-195 window hugs truth. Truth per-burst sizes (Cam-A/Cam-B)
  are 152/120 (run 1, load 1.0), 160/150 (run 2, 1.25) and 160/160
  (run 3, 1.5), at most 169 by 100 ms bins. A camera re-dealt more than
  about 12% smaller or 15% larger than truth reads NO.
- The span needs 20 valid seconds from the pair's first packet. If a
  hidden run starts the bursts after about 20 s and the cameras are
  silent before, it reads NO.
- If in-step bursting is base behaviour in every hidden run rather than
  the egg, this pair reads YES on egg-off runs too.
- Truth logs do not hold the 0x1e records, so the detector could not be
  run on them. Truth-like worlds (run01, run02) stand in.

Results are in `RESULTS.txt`, worlds in `worlds/instep/README.md`,
source in `examples/instep/`. Reproduce with `make check-instep`.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
