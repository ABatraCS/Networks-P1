# A4 log design

What goes in our 64 KiB `log_write` log versus what we take from the replay. Written 2026-11-10.
Purpose: decide business relationships (agreements, prices, hardware) and switch changes.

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

## Log contents (the diary)

Little-endian binary; every record starts with kind u8, switch u32, t_ms u32. Encoder: [diary.rs](../examples/a4_switch/src/diary.rs).

| Kind | Record | Body | Bytes |
|---|---|---|---|
| 0 | header, first timer | version u8, build u32 (`A4_BUILD` at compile time) | 14 |
| 1 | link up/down | port u16, up u8, cause u8 (hello, probe silence, probe reply, status), origin u32 (status sender, else 0) | 17 |
| 2 | border known/unknown | known u8 (some internal helper live) | 10 |
| 3 | counts, every 5 s, nonzero only | n u8, then n × (counter u8, value u16): refusals by protocol, rejected probe replies and statuses | 10 + 3n |
| 4 | full, once | none | 9 |

- Each switch writes at most 64 KiB / switch count, then one `full` record.
- Internal-link changes learned only from another switch's LSA are not logged; that switch logs its own.
- Measured, practice run, 30 s, 5 failures: 116-150 B per switch (about 5 B/s), no counts, no `full`.

## Open risks

- Every switch calls `name_logging_switch`. If the website keeps only one switch's log (as A3 did), we see one switch's diary; shipping lines to it would cost injection budget.
- Confirm on the website's practice dry run that the log appears and decodes, before relying on it: [diary-dry-run.md](diary-dry-run.md).
