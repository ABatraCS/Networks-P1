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
