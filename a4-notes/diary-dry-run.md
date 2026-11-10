# Diary dry run on the website

One practice run to confirm the diary survives the website before we rely on it ([log-plan.md](log-plan.md) step 9).
A person does every website step by hand (R34). Written 2026-11-10.

## Steps

1. Build with an id: `A4_BUILD=$(date +%m%d%H%M) make program`; note the number. Upload `submission/switch.wasm` (manual).
2. Start a practice run with link failures if offered (manual); note the world and our AS.
3. Download the log, and the replay if offered, each into its own new directory (manual).
4. Decode:
   ```sh
   cargo run --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary -- \
     --log LOG [--log LOG2 ...] --out OUT [--world WORLD.toml --as N --replay REPLAY]
   ```

## What to check

| Check | Expect | If not |
|---|---|---|
| Download shape | one file per switch, or one file | Either decodes; note which |
| `a4_diary` exit | 0 | Error names file and byte offset: the website wraps or reorders bytes; inspect with `xxd` |
| Headers in `diary.csv` | one per switch, `build=` our number | Only one switch: website keeps one logging switch (see [log-design.md](log-design.md) risks) |
| `full` warning | none | Share smaller than 64 KiB / switches; measure and shrink |
| `failover.csv` | every listed failure at our switches has a down within about 1 s | Missing down: detection gap, or the log lost records |

Local reference (practice, 30 s, 5 failures): 116-150 B per switch; internal links detected in 200 ms, borders in about 755 ms; recovery 6-63 ms after restore.
