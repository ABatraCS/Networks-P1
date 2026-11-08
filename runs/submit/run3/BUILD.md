# Truth run 3: switch.wasm

- **SHA256:** `e648c775ba7326def4275064a82e2086e182c21ff3d7185b08bc2f9e80f6541c`
- **Size:** 449,977 bytes
- **Source:** commit `bc1c79a`, clean `examples/our_logger` tree
- **Toolchain:** rustc 1.98.1 (48a229cea 2026-09-01), cargo 1.98.1

## Build

Run from the repo root. Features: `run3` only (`switch`, `links`); no
`routes`, so the customers record holds at most 15 ranges.

```
cargo build --offline --release \
  --manifest-path examples/our_logger/Cargo.toml \
  --target wasm32-unknown-unknown --lib \
  --no-default-features --features run3 \
  --target-dir examples/our_logger/target/run3-noroutes
```

The hash embeds absolute cargo registry paths and the rustc commit, so a
build on another machine gives a different hash from the same source.

## Checks before upload

- **Run 3 validation at load 1.5** (`scripts/run3-validation.py`):
  - 9 cases audited with complete coverage and 0 errors.
  - Largest log: selection-pressure, 63,542 B of 65,535 B.
  - No refusals in any case: controller, export, report or team log.
  - Negative controls behave as designed: delayed-control fails,
    report-pressure stays pending.
  - Every audited field except log size matches the `routes` build
    (`7c7ac78b`). Logs here are 85-150 B smaller, from the 15-range
    customers cap.
- **Practice truth worlds** (`worlds/practice/truth/run-{a,b,c}.toml` at
  loads 1.0, 1.25, 1.5):
  - All 9 runs exit 0 and run the full 40,000 ms.
  - No traps.
  - Simlogs are byte-identical to the `routes` build's.
