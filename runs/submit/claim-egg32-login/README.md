# Local egg 32: Login application stop

Claim 9 won **egg 17 · Failure · The hung server**, Nov 4, 2026 at 1:23pm.
See RESULT.txt for the exact reply and artifact provenance.
Original submitted pair: `switch.wasm` and `detect.wasm`.
`SHA256SUMS` checks those two files from this directory.

Rule: a small bidirectional TCP endpoint at S8 has five consecutive active
seconds, followed by at least six consecutive reported seconds with zero
outgoing TCP data, incoming TCP, and locally generated ACKs through capture
end. No fixed address, exact rate, stop timestamp, or sequence numbering.
See `examples/our_detectors/egg32_login_stop/README.md` for assumptions.

Validation:
- Truth run 2: true. Run 1's older identity format is intentionally unsupported.
- 60/60 Login scenarios at loads 1, 1.25 and 1.5.
- 9/9 grid practice truth runs: no crash, false, valid full logs.
- Maximum log: 2,082 bytes, below the 24,576-byte claim cap.
- Every simulation log has S8 records covering seconds 0..38, only the
  intended record types, valid dictionary references, and no cap overflow.
- 11 detector unit tests pass; 3 focused logger/assembly tests pass.
- `make test` passed; after fixing the login-only dictionary initialization,
  focused logger tests and the complete 69-simulation suite passed again.
- `git diff --check` passed.

`VALIDATION.txt` contains every simulation result. `BASE_COMMIT` identifies
the starting commit. `SOURCE.tar.gz` overlays the changed/new source files
onto that commit; `SOURCE.patch` is the tracked-file diff for review.
This is an uncommitted build, not a claim built from a new commit.

The user-supplied server reply confirms the egg name and win.
A different small TCP sender at S8 with the same profile, and a normal
terminal off phase of sufficient length, remain observational lookalikes.
