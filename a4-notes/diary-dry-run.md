# Diary dry run on the website

Practice runs to confirm the diary survives the website before we rely on it ([log-plan.md](log-plan.md) step 9).
A person does every website step by hand (R34). Written 2026-11-10; format 3 since the 2026-11-10 probe and normal runs ([log-design.md](log-design.md)).

## Run 1: probe build (once)

Answers what the website escapes and how its cap counts.

1. Build: `A4_BUILD=$(date +%m%d%H%M) make program-probe`; note the number. Upload `submission/switch-probe-dry-run.wasm` (manual). Never submit it for a round.
2. Start a practice run (manual); note the world and our AS.
3. Download the log into its own new directory (manual).
4. Decode (step below) and check:

| Check | Expect | If not |
|---|---|---|
| `escape probe from switch N` | `intact` | `changed`: compare `rendered=` in `diary.csv` with bytes 00..7f; teach the decoder the rewrite and drop that byte from the varints |
| `last fill seq S`, text size | S = 2047 and about 141 KiB: no cap we hit | Cap reached. Text size ≈ 64 KiB: it counts text per AS. S × 64 B ≈ 64 KiB minus the other switches: it counts our bytes. Only switch N's writes stop: per switch |
| `ends inside a line` warning | none | The cap cuts mid-write; keep the accounting conservative |
| Headers | one per switch, `build=` our number, version 3 | |
| `log full` warning | none (the escape probe and fills overrun the cap on purpose, so expect one here) | |

## Run 2: normal build

1. `A4_BUILD=$(date +%m%d%H%M) make program`; upload `submission/switch.wasm` (manual).
2. Start a practice run with link failures if offered (manual); download the log, and the replay if offered, each into its own new directory.
3. Decode and check:

| Check | Expect | If not |
|---|---|---|
| `a4_diary` exit | 0 | Error names file and byte offset; inspect with `xxd` |
| Headers in `diary.csv` | one per switch, `build=` our number | |
| `full` warning | none | Share too small; shrink or resize from run 1 |
| `log full: N later writes dropped` warning | none | The AS hit the 65,536 raw-byte cap; later records are lost |
| `selfcheck.csv` | `first_trace_ms` > 0 on switches that probe a border (traces work on the website); `counters_seen` 0 | `first_trace_ms` 0 everywhere: no trace reply came back, so trace sampling cannot work. `counters_seen` 1: counters exist, use them instead |
| `delivery.csv` | rows for every class in both directions after a few snapshots | None: traces do not come back, see `selfcheck.csv` |
| `drop_causes.csv` | reasons and dropping switches that match the failures and congestion | |
| `coverage.csv` | empty or small | Rows name the record kinds the log omitted |
| `routes_offered.csv` | one row per route our neighbours offer: prefix, border switch, port, relationship, AS path; from the lowest-numbered switch only | Rows match the world's border links; a cut shows as a `routes_offered` row in `coverage.csv` |
| `ports.csv` | one row per border port: peer AS and relationship, with the queue size | Matches the map; a bigger `queue_bytes` than 12500 means a buffer upgrade is installed |
| `inject`, `drops`, `routes` rows | drops and routes around failures; inject only when a protocol was refused | |
| `failover.csv` | every listed failure at our switches has a down within about 1 s | Missing down: detection gap, or the log lost records |

## Run 3: the new records

Same upload as Run 2 (a normal build, a practice run with link failures). After decoding, check the new kinds:

| Check | Expect | If not |
|---|---|---|
| `link_delay.csv` | a row per internal port per snapshot; `mean_us` near the link latency (6000 access, 10100 crossing locally), `hellos` rising about 100 per 5 s | No rows: hellos are not arriving with the 12 B payload, or the id check fails. Means far above latency: queues delay control traffic |
| `link_delay.csv` around a failure | `d_hellos` drops (about 60 for a 2 s outage) while `d_mean_us` stays flat | A delay spike instead of a deficit would mean the website's link failures queue hellos |
| `border_rtt.csv` | `replied` rows from each border switch and `sent` rows from its helpers; `mean_us` near 2000 | No `replied` rows: probe replies are not accepted (see `selfcheck.csv`). `sent` far above `replied` outside failures: probes are refused (`inject` rows) or lost |
| `border_rtt.csv` around a border failure | `d_replied` below `d_sent` in the failure window | |
| `delivery.csv`, `drop_causes.csv` | as in Run 2 | |
| `diary.csv` `inject` rows | absent unless a protocol was refused; then `refused hello=N ...` | Rows every period mean the injection budget is being exhausted |
| `selfcheck.csv`, `coverage.csv` | as in Run 2 | `coverage.csv` naming kinds 18 or 19 means the share ran out before the snapshots |
| Bytes | a snapshot is about 60 to 160 raw B per switch; the whole diary 1.5 to 7 KB in 30 s | Much larger: pick a longer interval (`COUNTS_NS`) |

## Decode

```sh
cargo run --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary -- \
  --log LOG [--log LOG2 ...] --out OUT [--world WORLD.toml --as N --replay REPLAY]
```

Local reference (practice, 30 s, 5 failures): 126-268 raw B per switch; internal links detected in 200 ms, borders in about 755 ms; recovery 6-63 ms after restore. The probe build locally: probe intact, 2048 fills written (the website keeps what fits its cap).
