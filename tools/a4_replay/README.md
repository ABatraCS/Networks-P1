# a4_replay

Turns one round's replay into CSV tables for our AS. Current logging reference:
[log-design.md](../../a4-notes/log-design.md).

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
| `diary.csv` | every record by time: header, link up/down with cause and status origin, border known/unknown, counts per snapshot (500 ms since format 5), queue drops (one row per port), inject refusals, link_delay and border_rtt counts, route changes, selfcheck, coverage, routes_offered and ports summaries, `full`, probe records | What each switch believed, dropped, injected and refused |
| `selfcheck.csv` | per selfcheck record: counters seen, first trace reply (ms, 0 = none), rejected replies and inject refusals, each with its change since the switch's previous row; program memory in bytes (format 6, else empty) | Whether traces and counters work on the website |
| `delivery.csv` | per sampled key and snapshot: class, direction, port, remote switch and AS, samples, on-time/late/dropped with changes, delay bins, volume in Mb (samples x packets per sample x 1000 B x 4 classes x window/(window-150 ms)) | Delivery and volume per neighbour AS |
| `drop_causes.csv` | per class, dropping switch and AS, reason: count and change | Where and why sampled packets died |
| `link_delay.csv` | per internal port and snapshot: hellos, sum and mean one-way delay (us) with changes, max since the last snapshot | Link latency, congestion on control traffic, hello deficits during failures |
| `border_rtt.csv` | per logging switch, border port and snapshot: probes sent, replies, round-trip sum and mean (us) with changes, max | Border liveness and round trip; the helper's row has `sent`, the border switch's has `replied` |
| `coverage.csv` | per coverage record and omitted record kind: cumulative count and change | What the log left out |
| `route_snapshot.csv` | format 7 startup totals, written/omitted counts, decoded counts and complete/truncated/incomplete status | Whether the selected-route and border-port lists are fully captured; no row means unknown |
| `selected_routes.csv` / `routes_offered.csv` (compatibility alias) | per route our policy chose (`input.a4.routes`; routes offered but not chosen are not in the log): prefix, border switch, port, relationship, MED (format 6, else empty), AS path | Which agreements carry traffic; other ASes' deals, inferred from AS paths |
| `ports.csv` | per border port: queue bytes, peer AS, relationship | Border map; whether buffer hardware is installed |
| `failover.csv` | per true outage and our end: failed/restored, first local down and up, cause, detect/recover ms; then local downs no outage explains | Detection lag and false alarms |

- Reads the website's log text: one `<t_ms> <switch> <record>` line per write, one file or several. Undoes the website's repr-style escapes (`\\`, `\t`, `\n`, `\r`, `\xNN`); any other escape, a bad hex digit or a raw byte ≥ 0x80 is an error. Format 3 also un-doubles backslashes; format 2 logs are refused as ambiguous.
- Detection counts only a local down inside [failed, restored]; recovery is the first local up at or after the restore. Status records (origin set) are other switches' news and are not joined.
- Exits 1 naming the file and byte offset on a byte ≥ 0x80, an unknown record, or a diary version outside 3 to 6. Warns if a log ends inside a line, if a switch logged `full` (its share ran out), or if the website appended `log full: N later writes dropped` (the AS hit the 65,536 raw-byte cap; the CSV gets a `log_full` row).
- Prints the raw and escaped payload bytes the log kept (the website's cap counts raw bytes). On a probe build's log, also prints which of the 256 probe bytes survived and the last fill sequence ([diary-dry-run.md](../../obsolete/a4-notes/diary-dry-run.md)).
- `tests/fixtures/local-format3/` and `local-format4/` hold logs from our volume test; `tests/format3_fixture.rs` and `format4_fixture.rs` decode them.
- `src/website_log.rs` frames the website's lines (prefix, escapes, end marker). Real website logs of 2026-11-10, copied from [a4-notes/website-runs/](../../obsolete/a4-notes/website-runs/2026-11-10/): `website-2026-11-10-v4/` (format 3), `-v5/` (format 4 and the escape probe) and `-v8/` (format 5, the Round 1 build), tested by `website_fixtures.rs`, `website_v5_fixtures.rs` and `website_v8_fixtures.rs`.
- CSV layout: [src/diary_csv.rs](src/diary_csv.rs).
- Format: [examples/a4_switch/src/diary.rs](../../examples/a4_switch/src/diary.rs).

Format 7 reserves the selected-route snapshot before dividing the remaining log
space among switches. Route growth reduces periodic history; at least 1 KiB per
switch is retained for diagnostics. The decoder reports snapshot counts on
stderr and checks decoded row counts against the manifest. Formats 3–6 remain
readable, but without a manifest their completeness is unknown. No rejected
routing-policy offers can be recovered from the live switch API.
