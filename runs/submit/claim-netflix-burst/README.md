# Netflix burst claim (repeated ~2 s TCP bursts)

Sent as claim 19: no new egg won. The reply was not saved; the claim 21
reply shows the score unchanged at 124. Claim 20 sent the 1-4 s widening
(`../claim-netflix-burst-wide/`), which also lost.

Switch and detector pair for a customer that sends TCP in repeated ~2 s
bursts. A team that claimed it says "the host repeatedly sends TCP packets
to a peer with burst timing". In the truth runs, Netflix live
(10.17.72.200, at S3) sends 1000 B TCP 2 s on / 2 s off from 0 s. Local egg
number 37; the test-world labels are ours, not the hidden grader's.

## Rule

- S3 counts TCP data coming in from its host ports, per source IP, in
  exact 100 ms bins over [0, 39) s.
- A bin is on at a quarter or more of the source's level (its median
  nonzero bin, which must be at least 5 packets).
- A burst is 1.5-2.5 s of on bins with a known off bin on each side. A
  gap is 1.5-2.5 s of off bins.
- YES when one source shows 3 bursts in a row, joined by gaps.
- Not tied to Netflix live's address. Tied to S3, since placement is
  fixed across runs.

## Limits

- Another S3 customer bursting about 2 s on / 2 s off would also read YES.
- The egg moved to another switch, or to timing outside 1.5-2.5 s on and
  off, reads NO.
- Bursts that start after about 29 s, or stop before 3 whole bursts, read
  NO.
- Truth logs do not hold these records, so the detector could not be run
  on a truth team.log. Truth-like worlds stand in for it.

Results are in `RESULTS.txt`, worlds in `worlds/netflix-burst/README.md`,
source in `examples/netflix_burst/`. Reproduce with
`make check-netflix-burst`.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
