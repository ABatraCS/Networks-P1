# A4 switch logging

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Verified 2026-11-10 on the local kit (`worlds/practice/practice.toml`, AS 1). Website behaviour is unverified.

## What we get by default

- Replay: `run-a4 WORLD --program X.wasm --as 1 --log run.simlog` (about 58 MB per 10 s practice run). The website gives one per round (R30).
- It records packet headers (no payload), egress, drops with reason, delivery, punts, table installs/deletes, queue configs, `LinkDeclared`, and true link failures/restores.
- `--json statement.json` writes every AS's statement (money, on-time fractions). [README](../../README.md)
- The starter logs nothing of its own. Our switch's `link_down`/`link_up` on hello timeout and its route reinstalls do show up. [control.rs](../../examples/a4_switch/src/control.rs)

## Writing our own records

- The A3 team log (`log_write`, `name_logging_switch`) is a no-op in A4: it needs a `[harness]` world. Our probe left 0 events. [sim.rs](../../src/sim.rs)
- What works: `install_entry` into an undeclared table (e.g. 15). It is logged before apply, then ignored, so forwarding is unchanged (identical statements, 0 stopped).
- Each record carries about 37 B of our data: id u64, key u64, prefix_len u8, priority i32, `SetMeta` key u32 + value u64, plus the timestamp.
- `link_up`/`link_down` (`DeclareLink`) logs one bit per port; compare it with the true `LinkFailed`.
- Read with `cargo build --release --bin simlog_dump && ./target/release/simlog_dump run.simlog`. The viewer hides undeclared tables; the dump omits priority.

## Costs and unknowns

- Each install costs 96 B on the config pipe (1 Gb/s, 1 MiB queue). Overflow silently drops actions, route installs included, so keep the volume low. [controller.rs](../../src/controller.rs)
- Unverified: whether the website replay or its "switch logs" keep undeclared-table records.
