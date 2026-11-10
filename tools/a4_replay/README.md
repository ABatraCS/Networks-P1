# a4_replay

Turns one round's replay into CSV tables for our AS. Plan: [log-plan.md](../../a4-notes/log-plan.md) steps 2-4.

```sh
cargo run --release --manifest-path tools/a4_replay/Cargo.toml -- \
  --world WORLD.toml --as 1 --replay ROUND.simlog --out DIR
make test-replay   # unit tests + practice replay vs statement
```

| Output | Rows | Use |
|---|---|---|
| `border_ledger.csv` | neighbour AS, direction, 5 s meter epoch, class: packets, bytes, real Mb | Per-neighbour volumes; compare with meter readings |
| `tier1_map.csv` | remote AS, direction, class: real Mb, fee; costliest AS first | Peering/transit targets; AS 100 rows are Tier-1-hosted content |

- Reads only events at our own switches, which is all the website replay holds (R6).
- Class comes from the sending app's `[[a4.app]]` row; packets no app sent are `control`.
- Inbound bytes count on arrival, so Tier-1 Mb trails the statement by what was in flight at the end (test-bounded, about 3 Mb).
- Needs the replay's `LinkAdded` frames and the world file; confirm both on the first real download.

## a4_diary: our switches' diary

```sh
cargo run --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary -- \
  --log LOG [--log LOG2 ...] --out DIR [--world WORLD.toml --as 1 --replay ROUND.simlog]
```

| Output | Rows | Use |
|---|---|---|
| `diary.csv` | every record by time: header, link up/down with cause and status origin, border known/unknown, 5 s counts, queue drops (one row per port), injection usage, route changes, `full`, probe records | What each switch believed, dropped, injected and refused |
| `failover.csv` | per true outage and our end: failed/restored, first local down and up, cause, detect/recover ms; then local downs no outage explains | Detection lag and false alarms |

- Reads the website's log text: one `<t_ms> <switch> <record>` line per write, one file or several. Undoes `\r`, `\n` and `\\`.
- Detection counts only a local down inside [failed, restored]; recovery is the first local up at or after the restore. Status records (origin set) are other switches' news and are not joined.
- Exits 1 naming the file and byte offset on a byte ≥ 0x80, an unknown record, or a diary version other than 2. Warns if a log ends inside a line, or a switch logged `full` (its share ran out).
- On a probe build's log, prints whether the escape probe came back intact and the last fill sequence with the file's size ([diary-dry-run.md](../../a4-notes/diary-dry-run.md)).
- CSV layout: [src/diary_csv.rs](src/diary_csv.rs).
- Format: [examples/a4_switch/src/diary.rs](../../examples/a4_switch/src/diary.rs).
