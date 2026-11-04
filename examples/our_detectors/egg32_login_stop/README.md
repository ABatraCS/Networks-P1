# Local egg 32: Login application stop with a live reverse path

Build and check: `make check-32`. This builds the `login` logger and the
`egg32_login_stop` detector, then runs 60 Login worlds and nine practice
truth worlds on the grid. The retained logs and results are in
`runs/login-validation/`. Regenerate worlds with
`python3 scripts/make-login-worlds.py`.

The rule identifies small bidirectional TCP traffic at S8 without fixed
addresses or timestamps. Five consecutive active seconds establish a
baseline. At least six consecutive reported seconds must then have no
outgoing TCP data, continuing incoming TCP and locally generated ACKs,
through the last observed second. Missing reports break the evidence.
Mean baseline data size must be 60..200 bytes in each direction. Numbered
and unnumbered data both count. Unresolved identities do not count.

Truth run 2 returns true. Truth run 1 cannot validate this stronger rule:
its old counters do not establish the same local endpoint/ACK ownership;
the detector deliberately rejects that legacy format.

The `login` feature reuses the local-endpoint instrumentation but sends only
S8 traffic, with S8 logging locally. It writes active counters every second
and zeros when they stop, introducing dictionary entries as needed. The
claim cap is 24 KB. Egress counters measure offered traffic; ACKs provide
independent evidence that the endpoint remains alive, not per-packet proof.

Controls include steady Login, early/late stops, a changed prefix, a resumed
pause, a different bulk sender stopping at S8, continued trickle, late start,
both directions stopping, and a two-second terminal gap. Existing flood and
link-failure background stays in the worlds. The simulator numbers its side
flows; the detector does not depend on that implementation detail.

Limitations: boundaries and customer classifier are inferred from the truth
logs and local controls, not the hidden grader. A different small TCP sender
at S8 with the same bidirectional profile, or a normal off phase lasting
through the end of the observation, remains indistinguishable. Resumption
after capture ends cannot be ruled out. This claims an observed persistent
application-data stop, not a host crash or a proven application root cause.

The local package is `runs/submit/claim-egg32-login/`. No claim is submitted
by the build/check commands. Its BASE_COMMIT plus source snapshot identifies
the uncommitted implementation; it is not represented as a committed build.

## Server result

Claim 9 won **egg 17 · Failure · The hung server** on Nov 4, 2026.
Seven eggs total, 68/200 points. Exact reply and submitted artifacts are
in `runs/submit/claim-egg32-login/`. The original binaries and source
snapshot remain unchanged; the integration commit is a later source merge.
