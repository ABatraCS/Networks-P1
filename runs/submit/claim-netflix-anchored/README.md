# Netflix anchored burst claim (egg 37, third try)

Not yet sent. C19 (`../claim-netflix-burst/`) and C20
(`../claim-netflix-burst-wide/`) lost on the same target.

Switch and detector pair for Netflix live (10.17.72.200, inside Netflix's
10.17.72.0/24 at S3), which sends 1000 B TCP 2 s on / 2 s off from 0 s in
every truth run. The plan, with why C19 and C20 likely lost, is
[examples/netflix_burst/PLAN.md](../../../examples/netflix_burst/PLAN.md).

## Rule

- S3 counts TCP data coming in from its host ports, per source IP, in
  exact 100 ms bins over [0, 39) s.
- A bin is on at a quarter or more of the source's level (its median
  nonzero bin, which must be at least 5 packets).
- A burst is 1.5-2.5 s of on bins with a known off bin on each side. A
  gap is 1.5-2.5 s of off bins.
- YES when one source shows **7 bursts in a row** (about 26 s), joined by
  gaps, **and** its /24 holds a steady Netflix-like source: one that
  fails the rule, with at least 390 packets and a mean of at least
  750 B. Two bursters cannot anchor each other.

## What changed from C19

- 7 bursts instead of 3: closes Netflix live bursting for only part of
  the run (H1, run30-run33).
- The steady anchor: closes a burster outside Netflix's /24, such as a
  Vault /32 or Vault itself (H2, run34-run36).

## Limits

- No outside evidence says which near miss C19 lost on. If it was not a
  partial-run burst or a burster outside Netflix's /24, this loses too.
- An egg run that starts after about 13 s reads NO.
- Netflix bursting beside a steady Netflix live reads YES (H4).
- No check on the destination (H3).
- Truth logs do not hold these records, so the detector could not be run
  on a truth team.log. Truth-like worlds stand in for it.

Results are in `RESULTS.txt`, worlds in `worlds/netflix-burst/README.md`,
source in `examples/netflix_burst/`. Reproduce with
`make check-netflix-burst`.

`COMMIT` is the commit both were built from. `SHA256SUMS` identifies them.
