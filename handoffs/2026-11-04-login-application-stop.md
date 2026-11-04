# Update: claim 9 won egg 17, The hung server

Nov 4, 2026 at 1:23pm: user supplied the server result and requested merge
and logging. Seven eggs, 68/200 points, 9/30 claims used, 21 remaining.
`runs/submit/claim-egg32-login/RESULT.txt` preserves the reply. The saved
winning binaries still match Downloads; keep their original hashes and
uncommitted-build provenance. The old PR #21 is superseded. Integration
includes the newer local-endpoint logger dependency and retains delay1314.

The following is the historical pre-submission handoff; its unsent status
was accurate then and is superseded by this update.

# Handoff: Login application stop (local egg 32)

Built locally on `abatra/many-customers`, base 3994ac8. No commit, push,
PR, or server submission. Existing unrelated files were left alone.

Read `examples/our_detectors/egg32_login_stop/README.md` and the module doc.
The stronger run-2 finding is implemented: outgoing TCP data stops, while
inbound TCP and outgoing ACKs continue for the same local identity at S8.
No fixed IP, stop time, 31-pps threshold, or unnumbered-flow requirement.
The rule uses a five-second baseline and six-second terminal silence;
these are provisional inferred thresholds. Resumed traffic resets the
candidate. Unknown identities and missing seconds cannot supply evidence.

`make logger-login` builds the minimal local S8 logger. `make check-32`
builds both artifacts and runs `scripts/check-login.py`: 60 scenarios plus
nine grid practice truth crash/negative controls. All 69 pass. Maximum log
2,082 bytes. All logs cover 0..38 seconds with valid dictionaries. Logs and
measurements are retained in `runs/login-validation/`; RESULTS.txt has the
full table. Truth run 2 returns true. Run 1 lacks the required local ACK
ownership evidence and is intentionally rejected.

The logger reuses `routes`' local-endpoint counters but sends only S8
traffic, written locally. It records active cells every second and explicit
stop zeros, without PAIRS. Its address dictionary starts empty: without the
CUSTOMERS header, prefilled contract IDs would have missing mappings. This
was caught and fixed by end-to-end validation and has a regression test.

Package: `runs/submit/claim-egg32-login/` contains switch.wasm, detect.wasm,
SHA256SUMS, BASE_COMMIT, source overlay, tracked-file diff, and validation.
The build is uncommitted; do not label BASE_COMMIT as the exact build commit.
No RESULT.txt exists because nothing was sent. Do not infer a hidden egg win.

Remaining ambiguity: a different small bidirectional TCP app at S8 or a
normal long off phase ending at capture end can look identical. The local
worlds test steady activity, changed prefix, early/late stops, resumption,
bulk-other-customer stop, trickle, late start, both directions stopping,
and a too-short terminal gap, alongside other observed network failures.
