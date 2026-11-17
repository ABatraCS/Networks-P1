# A4 round downloads and archived runs

Dashboard inputs live directly in this directory:

- `state.json`: last read-API snapshot, including its `as_of` timestamp.
- `statement-wN-rN.json`, `readings-wN-rN.csv`, `log-wN-rN.log`:
  one canonical file per world and round.
- `replay-wN-rN.simlog`: manually downloaded replays. Currently W4 R1 and
  all four R2 worlds are present. W1–W3 R1 replays have not been downloaded.

`make site` and `tools/money/fetch.py` now use this flat location. To serve
saved data without a refresh, run `python3 tools/site/server.py`.

`layout-migration.json` records old/new paths, sizes, and hashes. Identical
copies were deduplicated only after checking their hashes. JSON statements
with identical values but different bytes remain as `api-statement-*.json`;
these archival variants are excluded from dashboard discovery. Original
download bytes and modification times were preserved when moving files.

Replays contain local ingress, egress, delivery and drop events, including
packet IDs and drop reasons. They show our AS and its borders, not remote
AS internals or the eventual outcome of every packet leaving our network.

The retained archive consists of:

- The flat R1 files: original manually downloaded statements, switch logs,
  W4 meter readings and W4 replay (moved from `a4-r1/`).
- `a4-r1/`: saved webpage/PDF bundles; companion-file paths remain intact.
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
excluded. General run outputs remain ignored, with explicit exceptions for
previously archived R1 downloads at their flat paths and the migration record.
These are selected snapshots, not automatic tracking of every build.
