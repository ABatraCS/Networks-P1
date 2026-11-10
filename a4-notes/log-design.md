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

- Header per switch, once: build hash, switch id, start time.
- On change, ms timestamp: link up/down with its cause (hello, probe silence, status from switch N), border unknown/known.
- Every 5 s per switch, nonzero only: budget refusals by protocol (hello, LSA, probe, status), rejected inputs.
- Expected 1-3 KB per round, mostly independent of round length; event records stop at a hard cap well under 64 KiB.

## Open risks

- If A4 needs one named logging switch (as A3 did), the others ship diary lines to it on the injection budget.
- Confirm on the website's practice dry run that the log appears and decodes, before relying on it.
