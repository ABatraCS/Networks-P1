# Run3 implementation test runs — 2026-11-07

**Testing in progress.** This checkpoint is integrated into `p3-main` at the
user's request before heavy replay validation is complete. These are controlled
public-simulator worlds modeled on runs1/2, not hidden truth3 or claim results.

## Tested artifact

- Implementation source: `4705b96`.
- WASM SHA256: `c92f356468ed7305654388529e0a4e74e9c54f082e0409697860ce72a7c5b859`.
- Build: `cargo build --manifest-path examples/our_logger/Cargo.toml --release --target wasm32-unknown-unknown --lib --features run3`.
- Final UDP selection uses nine covered quiet100ms bins between covered ten-bin
  activity windows, each containing at least20 exact packets. Quiet padding is allowed.

## Native checks completed

- Run3 library:140 passed.
- Printer:12 passed.
- Independent Python workload/oracle checks:34 passed.
- Legacy default library:146 passed.
- Measured stressed timer input:3,841/4,096B.
- Combined callback maxima:3,966B collector and3,937B four-port sender.
- Native final-drain fixture emits all350 destination rows plus End and LATENCY.
  Emission alone does not prove collector delivery; replay checks receipt.

## Replay checkpoints

| Case | Load | Log bytes | Numerical errors | Required coverage gaps | Status |
|---|---:|---:|---:|---|---|
| baseline |1×|48,514|0|none|audited|
| addresses-2 |1×|48,518|0|none|audited|
| wire-loss |1×|48,086|0|none|audited|
| late-stop |1×|48,514|0|none|audited; current selection-oracle refresh running|
| healthy-links |1×|47,054|0|none|audited; current selection-oracle refresh running|

All five logs decode completely, retain LATENCY, omit obsolete LINKS, and fit
the65,535B cap. Baseline, addresses-2 and wire-loss have been refreshed under
the final quiet9 selection oracle; the other refreshes are running.

Heavy-mixed, identity-pressure, selection-pressure, report-pressure, delayed-control,
pause-boundary3×, pause-qualified3× and short-pause3× are running. Their results
will be recorded here separately; missing coverage will not be described as a pass.

Local detailed audits and traces are under `runs/local-run3/run3-root-v10/`,
`run3-heavy-final/`, `run3-pause-final/` and `run3-degradation-final/` in the
implementation worktree. Generated WASMs and large traces are not committed.
