# Archived A4 runs

These local artifacts are committed at the user's explicit request:

- `a4-r1/`: original manually downloaded Round 1 statements and switch logs.
- `a4-starting-point/`: existing practice/full-ring starting-point comparisons.
- `../target/round1-reconstruction/`: 16 simulation scenarios, decoded logs,
  comparisons, initialization snapshots, provenance, and the historical source
  and WASM used for these runs.
- `../target/round1-reconstruction-sampled/`: four additional remote-failure
  hypothesis scenarios, with their historical source and WASM.
- `../submission/`: existing saved WASMs plus
  `switch-home-tier1-validated.wasm`, built from the committed working switch
  source and checked with its native and targeted actual-WASM tests.

`artifact-sha256.json` inventories the archived run files and WASMs. Existing
submission artifacts retain their original names and bytes; the tests for the
current source do not retroactively validate those older builds.

Generated world files/manifests preserve the original absolute paths as evidence.
On another checkout, rerun `python3 tools/a4_round1/sim.py --run --out
target/round1-local` to regenerate paths; do not assume the archived absolute
paths exist on another machine. Source-only reconstruction is pinned to the
revision recorded in each manifest, not proven identical to the uploaded WASM.

Compiler caches, Python bytecode, native executables, and editor databases are
excluded. The general `runs/`, `target/`, and WASM ignore rules remain in place;
these are explicitly selected snapshots, not automatic tracking of every build.
