# Archived A4 runs

These local artifacts are committed at the user's explicit request:

- `a4-r1/`: original manually downloaded Round 1 statements and switch logs.
- `a4-starting-point/`: existing practice/full-ring starting-point comparisons.
- `../submission/`: existing saved WASMs plus
  `switch-home-tier1-validated.wasm`, built from the committed working switch
  source and checked with its native and targeted actual-WASM tests.

`artifact-sha256.json` inventories the archived run files and WASMs. Existing
submission artifacts retain their original names and bytes; the tests for the
current source do not retroactively validate those older builds.

The manually replaced Worlds HTML and ledger PDF have refreshed size, SHA-256,
and local modification-time records. Each replaced source retains its old
metadata under `previous_versions`, with a Git revision when the old bytes were
verified there. Companion CSS/JavaScript files absent from the new local saves
are recorded under that old HTML version's `companion_artifacts`, rather than
listed as current files. This changes the inventory only; it does not delete
or restore downloaded files. Modification times are capture-time proxies, not
server timestamps. Equivalent saved maps may have different HTML hashes; the
retained world snapshots record the selected source and equivalent copies.

The Round 1 reconstruction generator, helper, tests, report and both generated
scenario directories were removed on 2026-11-16. Their last retained tree is Git
commit `5d2700c`. The corresponding current-inventory entries were removed from
`artifact-sha256.json`; original downloads and unrelated artifact records remain.
Historical world/ledger snapshots live under `obsolete/a4-notes/worlds/`.

Compiler caches, Python bytecode, native executables, and editor databases are
excluded. The general `runs/`, `target/`, and WASM ignore rules remain in place;
these are explicitly selected snapshots, not automatic tracking of every build.
