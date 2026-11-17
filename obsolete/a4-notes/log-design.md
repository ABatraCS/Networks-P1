# A4 log design

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

What goes in our 64 KiB `log_write` log versus what we take from the replay. Written 2026-11-10.
Purpose: decide business relationships (agreements, prices, hardware) and switch changes.

> Superseded in part (2026-11-10): the website gives us only our log, and its escaping and cap differ from the first-run notes below. The measured rules are in the next section; the old format 3 plan is retained only in Git history.

## Facts we design around

- Per round, per world we get statements, meter readings, the failure list, our logs and the replay (R6, R30).
- Log: 64 KiB per AS per world (game website), written with `log_write`. Round length is unknown.
- Replay: our own AS in full, other ASes only as what crossed our borders. Raw download.
- Locally `log_write` is discarded outside A3 harness worlds ([logging.md](logging.md)), so the log is only testable on the website.

## The replay already has the traffic

| Need | Replay source |
|---|---|
| rx/tx per port, class breakdown | `PacketIngress` (header incl. DSCP) and `PacketEgress` (port, size) at every switch |
| Latency per link | `PacketEgress` send time and `arrive_at_ns`, per packet, queueing included |
| Drops | `PacketDropped` with reason; port/queue rebuilt from our installed routes and class map |
| Who is attached | World map plus packets crossing each border |
| Link truth and our beliefs | `LinkFailed`/`LinkRestored` and `LinkDeclared`; website also lists failures |
| Route changes | `TableEntryInstalled`/`Deleted` |
| Simulator injection-limit drops | `ObservationDropped` |

So traffic statistics are computed offline from the replay at any bin size, not logged.

## What only the log can hold

- **Budget refusals**: `budget.rs` drops actions before they leave the controller; the replay never sees them.
- **Control payloads**: the replay keeps headers only, so the controller's beliefs (remote down sets, status origin) are lost.
- **Silent decisions**: border "unknown" (no helper), rejected probe replies, ignored stale status, computed timeouts.
- **Build identity**: hash of the running WASM, so a log maps to an exact artifact.

## What the website does to our bytes

First dry run, 2026-11-10 (format v1, practice world, plain and landslide). Reproduced byte for byte by a model.

- Each `log_write` becomes one line: `<t_ms> <switch> <text>\n`. All four switches' lines are in one file; the website's `t_ms` matched ours.
- Our bytes are read as UTF-8: each invalid byte (any byte ≥ 0x80 here) becomes U+FFFD, `EF BF BD`. Lost for good.
- CR (0x0d) is stored as the two characters `\r`. 0x00, 0x01, 0x0b, 0x0c and 0x0e passed unchanged.
- Unknown after the first run; settled by the probe run (next section).

### Measured by the probe run (2026-11-10)

- LF is escaped as `\n` and CR as `\r`. Tab and backslash are stored raw.
- The cap is 65,536 of our raw bytes per AS, shared by all switches. The line prefix and the escapes do not count (the landslide probe log adds up to exactly 65,536).
- A write that does not fit is dropped whole; smaller later writes still fit. The website then appends `log full: N later writes dropped`.
- Raw backslashes made `5c 0d` and `5c 5c 72` indistinguishable, so format 3 doubles every backslash in the encoder: `\\`, `\r` and `\n` are the only escapes.

## Log contents (the diary, format 3)

Records carry no time or switch (the line has them) and every byte stays below 0x80. Numbers are varints: 6 data bits per byte, 0x40 = more follows, low bits first. A write holds one or more records. Encoder: [diary.rs](../../examples/a4_switch/src/diary.rs); decoder: [tools/a4_replay](../../tools/a4_replay/README.md).

| Kind | Record | Body |
|---|---|---|
| 0 | header, first timer | version byte (3), build v (`A4_BUILD` at compile time), window ms v, then packets per sample v for web, video, calls, trading (class rotation: one class per window) |
| 1 | link up/down | port v, state byte (cause << 1 \| up; causes hello, probe silence, probe reply, status), origin v (status sender, else 0) |
| 2 | border known/unknown | known byte (some internal helper live) |
| 3 | counts, nonzero only | n v, then n × (counter byte, value v): refusals by protocol, rejected probe replies and statuses |
| 4 | full, once per scope | scope byte: 0 periodic records stopped, 1 everything stopped |
| 5 | queue drops, nonzero ports only | n v, then n × (port v, dropped v, policy v, q v, q × drops v), summed over the period's timers |
| 6 | inject refusals, nonzero only | n v, then n × (protocol byte: 0 hello, 1 LSA, 2 probe, 3 status; refused v), per period. A quiet period writes nothing. Same numbers as the refusal counters in kind 3 |
| 7 | route changes | added v, removed v, default exit port + 1 v (0: none) |
| 8 | escape probe (probe build only) | our bytes 0x00..=0x7f |
| 11 | fill (probe build only) | sequence in decimal digits, `.` padding to 64 bytes |
| 12 | selfcheck | counters-seen byte, first trace reply ms v (0: none), rejected trace replies v, inject refusals v; cumulative. Format 6 appends the program's wasm memory in 64 KiB pages v (it only grows, so the last record is the round's peak; compare with `switch_program.memory_bytes`). Written with the first period write and again only when a value changes |
| 14 | routes_offered | n v, then n × (addr v, len v, border switch v, port v, rel v, med v (format 6), path_len v, AS path v...). These are `input.a4.routes`, the routes our policy chose, not every route offered. Written once, by the lowest-numbered switch of the AS (the platform tells every switch the same list), at its first timer. Routes past 1/4 of the switch's share are cut and counted in coverage |
| 15 | ports | queue_bytes v, n v, then n × (border switch v, port v, peer AS v, rel v). Same writer; rel 1 customer, 2 peer, 3 provider, 4 backup, 5 tier1 |
| 16 | delivery, cumulative, on change | n v, then n × (class v, dir v: 0 out 1 in 2 transit, port v, remote switch v (0: dropped inside our AS), samples v, on_time v, late v, dropped v, 4 delay bins v). Samples come from `mark_trace` replies credited to the class sampled at the marking time; replies marked within 150 ms after a window boundary are discarded |
| 17 | drop_causes, cumulative, on change | n v, then n × (class v, dropping switch v, reason v, count v); reasons are the simulator's drop codes (7 queue_full, 4 link_down, ...) |
| 18 | link_delay, cumulative | n v, then n × (internal port v, hellos v, sum_us v, max_us v). Hellos carry the sender id and its clock (12 B payload); the receiver checks the id and times arrival minus send. `max_us` is since the last snapshot. Written every period once a hello has arrived |
| 19 | border_rtt, cumulative | n v, then n × (border switch v, port v, sent v, replied v, sum_us v, max_us v). The helper that injects a border probe counts `sent` (probes the budget may still refuse; see kind 6); the border switch counts accepted replies and times the probe's arrival at it to the reply's arrival. `max_us` is since the last snapshot |
| 20 | coverage | n v, then n × (kind byte, records omitted v); cumulative, nonzero kinds only. Written with the first period write, when it changes, and before each `full` marker |

- Kinds 9, 10, 13 and 92 are unused (tab, LF, CR, backslash). The encoder doubles every backslash; the decoder undoes `\r`, `\n` and `\\` and rejects any other `\x`.
- Records 3, 5, 6, 18 and 19 are periodic: one write every 5 s (meter epochs), each when nonzero or, for 18 and 19, once a hello or border probe has been seen.
- Hello delay equals link latency (6.0 ms access, 10.1 ms crossing in the practice world) and congestion adds at most about 2 ms, because hellos ride the control queue. A failed link carries no hellos, so a failure shows as a hello deficit (60 instead of 100 per 5 s for a 2 s outage), not a longer delay.
- Border round trips run about 2.0 ms mean, 2.9 ms max; a failed border shows as a window with fewer replies than probes.
- Measured, practice run, 30 s, 5 failures, after steps 5 to 7: a period write is 63 B (helper) to 162 B (hub) and the whole diary 1.5 KB to 7.2 KB per switch (switch 11: 7226 B, 12: 4915 B, 13: 2536 B, 14: 1451 B), against 14.7 KB of the AS's 64 KiB.
- Each switch spends at most 64 KiB / switch count, counted as raw bytes written (after backslash doubling; the line prefix and CR/LF escapes are free). Periodic writes stop at 3/4 of that with `full` scope 0; events use the rest, then `full` scope 1.
- A write dropped because periodic records stopped, or the share ran out, is counted in coverage by record kind. Events keep `COVERAGE_RESERVE` (48 B) beside the marker's reserve (40 B) so the final coverage fits.
- Internal-link changes learned only from another switch's LSA are not logged; that switch logs its own.
- Measured, practice run, 30 s, 5 failures: 126-268 raw B per switch (4-9 B/s), no `full`. At 9 B/s a 16 KiB share lasts about 30 minutes.

## Probe build

`A4_BUILD=<n> make program-probe` writes `submission/switch-probe-dry-run.wasm`, never `switch.wasm`. On its first timer the highest-id switch writes the escape probe, then 2048 fills (about 141 KiB of text) that ignore its share. One dry run then answers the unknowns above: `a4_diary` reports whether the escape probe is intact and where the fills stop. Steps: [diary-dry-run.md](diary-dry-run.md).

## Open risks

- The cap is per AS, not per switch: the equal per-switch share is a policy, so a switch that uses less leaves room others cannot claim.
- A rewrite the decoder does not know (for example tab as `\t`) would corrupt a varint containing that byte. The escape probe shows any such rewrite before we rely on the log.
