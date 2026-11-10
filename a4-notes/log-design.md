# A4 log design

What goes in our 64 KiB `log_write` log versus what we take from the replay. Written 2026-11-10.
Purpose: decide business relationships (agreements, prices, hardware) and switch changes.

> Superseded in part (2026-11-10): the website gives us only our log, and its escaping and cap differ from below. See [log-v3-spec.md](log-v3-spec.md) for the measured rules and the format 3 plan.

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
- Unknown until the probe run below: whether LF, tab and backslash are escaped, and whether the 64 KiB cap counts our bytes or the text, per switch or per AS.

## Log contents (the diary, format 2)

Records carry no time or switch (the line has them) and every byte stays below 0x80. Numbers are varints: 6 data bits per byte, 0x40 = more follows, low bits first. A write holds one or more records. Encoder: [diary.rs](../examples/a4_switch/src/diary.rs); decoder: [tools/a4_replay](../tools/a4_replay/README.md).

| Kind | Record | Body |
|---|---|---|
| 0 | header, first timer | version byte (2), build v (`A4_BUILD` at compile time) |
| 1 | link up/down | port v, state byte (cause << 1 \| up; causes hello, probe silence, probe reply, status), origin v (status sender, else 0) |
| 2 | border known/unknown | known byte (some internal helper live) |
| 3 | counts, nonzero only | n v, then n × (counter byte, value v): refusals by protocol, rejected probe replies and statuses |
| 4 | full, once per scope | scope byte: 0 periodic records stopped, 1 everything stopped |
| 5 | queue drops, nonzero ports only | n v, then n × (port v, dropped v, policy v, q v, q × drops v), summed over the period's timers |
| 6 | injection usage | lowest credit in bytes v, n v, then n × (protocol byte: 0 hello, 1 LSA, 2 probe, 3 status; bytes admitted v) |
| 7 | route changes | added v, removed v, default exit port + 1 v (0: none) |
| 8 | escape probe (probe build only) | our bytes 0x00..=0x7f |
| 11 | fill (probe build only) | sequence in decimal digits, `.` padding to 64 bytes |

- Kinds 9, 10 and 13 are unused (tab, LF, CR). The decoder undoes `\r`, `\n` and `\\`; a raw LF inside a record is read as data.
- Records 3, 5 and 6 are periodic: one write every 5 s (meter epochs), 6 always, 3 and 5 when nonzero.
- Each switch spends at most 64 KiB / switch count, counted as stored text (line prefix, newline, CR/LF/backslash as two bytes). Periodic writes stop at 3/4 of that with `full` scope 0; events use the rest, then `full` scope 1.
- Internal-link changes learned only from another switch's LSA are not logged; that switch logs its own.
- Measured, practice run, 30 s, 5 failures: 298-482 B of text per switch (10-16 B/s), no `full`. At 16 B/s a 16 KiB share lasts about 17 minutes.

## Probe build

`A4_BUILD=<n> make program-probe` writes `submission/switch-probe-dry-run.wasm`, never `switch.wasm`. On its first timer the highest-id switch writes the escape probe, then 2048 fills (about 141 KiB of text) that ignore its share. One dry run then answers the unknowns above: `a4_diary` reports whether the escape probe is intact and where the fills stop. Steps: [diary-dry-run.md](diary-dry-run.md).

## Open risks

- Our accounting assumes the cap counts stored text per AS; the probe run says whether that is too strict or too loose.
- A rewrite the decoder does not know (for example tab as `\t`) would corrupt a varint containing that byte. The escape probe shows any such rewrite before we rely on the log.
