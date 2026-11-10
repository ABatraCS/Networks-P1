# Netflix burst claim (repeated 1-4 s TCP bursts)

Sent as claim 20, after claim 19's 2 s rule (`../claim-netflix-burst/`)
lost: no new egg won. The reply was not saved; the claim 21 reply shows the
score unchanged at 124. Packaged at 381d61a, which dae6da3 reverted, and
restored here from it.

Switch and detector pair for a customer that sends TCP in repeated 1-4 s
bursts. A team that claimed it says "the host repeatedly sends TCP packets
to a peer with burst timing". In the truth runs, Netflix live
(10.17.72.200, at S3) sends 1000 B TCP 2 s on / 2 s off from 0 s. Local egg
number 37; the test-world labels are ours, not the hidden grader's.

## Rule

- S3 counts TCP data coming in from its host ports, per source IP, in
  exact 100 ms bins over [0, 39) s.
- A bin is on at a quarter or more of the source's level (its median
  nonzero bin, which must be at least 5 packets).
- A burst is 9-41 on bins with a known off bin on each side. A gap is 9-41
  off bins. Off the bin grid a burst reads one bin long and a gap one bin
  short, so every 1-4 s burst and gap counts at any phase.
- YES when one source shows 3 bursts in a row, joined by gaps.
- Not tied to Netflix live's address. Tied to S3, since placement is
  fixed across runs.
- Widened from 1.5-2.5 s: all three truth runs share one deal, so their
  2 s timing is one sample of what a hidden run may deal.

## Limits

- Another S3 customer bursting 1-4 s on and off would also read YES.
- The egg moved to another switch, or to timing outside 1-4 s on and off,
  reads NO.
- Fewer than 3 whole bursts before 39 s reads NO: 2/2 bursts must start by
  about 29 s, 4/4 bursts by about 19 s.
- Truth logs do not hold these records, so the detector could not be run
  on a truth team.log. Truth-like worlds stand in for it.

Results are in `RESULTS.txt`. The 1-4 s source and worlds exist only at
984787a: reproduce with `make check-netflix-burst` from a checkout of it.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
