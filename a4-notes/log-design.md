# Current A4 diary reference

Checked against the encoder and decoder on 2026-11-17. The complete older design
and escaping investigation are in [obsolete/log-design.md](../obsolete/a4-notes/log-design.md).

## Format and sources

The current encoder emits **format 7**. Records use 7-bit payload varints with
bit `0x80` indicating continuation. Website text framing uses printable ASCII
and `\\`, `\t`, `\n`, `\r`, `\xNN` escapes. This is the local documented and
fixture-tested format; no website check was performed for this cleanup.

Use source as the record-layout authority:

- [diary.rs](../examples/a4_switch/src/diary.rs): framing, version, kinds,
  headers, failures, refusals, coverage and Tier-1 drop mask.
- [sample_log.rs](../examples/a4_switch/src/sample_log.rs): sampled deliveries
  and drop causes.
- [offered.rs](../examples/a4_switch/src/offered.rs): selected routes and ports.
- [Decoder README](../tools/a4_replay/README.md): CSV schema, supported legacy
  formats and validation fixtures.

Format 7 adds peer heartbeat/evidence records 22/23 and separate ordinary/evidence
stop scopes; see [peer-heartbeats.md](peer-heartbeats.md). Format 6 added memory pages to selfcheck and MED to the route records. The record
named `routes_offered` contains `input.a4.routes`: routes selected by our policy,
not every candidate the policy was offered. Delivery samples estimate traffic;
they are not exact meter totals.

The log budget is 64 KiB per AS, shared across switches. The encoder allocates
per-switch shares and records coverage omissions and `full` markers. Preserve
both the original downloaded file and decoding warnings when analyzing a round.
A build tag identifies the configured build, not a cryptographic WASM hash.

## Offline checks

```sh
cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary
tools/a4_replay/target/release/a4_diary --log PATH_TO_DOWNLOADED_LOG --out target/diary-check
make test-replay
```

Check header version/build, parse errors, coverage omissions, `full` / `log_full`,
selected routes, port inventory and selfcheck records. Use statements and meter
readings for billing; use the replay and diary for paths, drops and detection.
Local tests can capture the switch's writes; do not interpret a missing ordinary
simulator text-log output as evidence that the controller wrote no records.

`make program-probe` remains an optional diagnostic build, separate from the
normal submission. Its purpose is deliberate escape/cap testing, not round use.
The [old manual probe checklist](../obsolete/a4-notes/diary-dry-run.md) documents
historical expected values and must not be treated as the current format spec.
