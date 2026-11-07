# Bucket-generation discovery

Integration schedule: see the [combined logger design](../../docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md#combined-rewrite-schedule)
on `p3-main`. This document remains authoritative for discovery semantics.

This replaces the native prototype's FIFO, publication sequence and separate
pending cache. It remains isolated from `our_logger`: integration, WASM fuel and
the complete logger's telemetry budget are separate work.

## Packet behavior

Observe local source-host ingress only. Preserve forwarding; emit no discovery
punts. A native exact table maps source/destination IPs to IDs, and directed
`(source ID, destination ID, class)` to a counter slot. Classes distinguish other,
TCP, UDP and ACK. Retain limits of 350 IP identities and 512 pair/class identities.

Unknown packets always increment explicit untracked packet/byte totals. Discovery
success, duplicate suppression and bucket fullness must not affect those totals.
Learned inventory-only pairs also remain in untracked totals. Dedicated pair
counters and untracked counters partition eligible traffic; source-IP totals are
an independent overlapping view. Never retroactively attribute untracked traffic.

Default discovery capacity is 16 buckets x 4 ways = 64 records. Hash with
`(src XOR dst XOR class) & (bucket_count - 1)`, then compare full IPv4 pairs and
classes. This inexpensive hash has collision limitations; capacity is per bucket.
Support power-of-two bucket counts from 1 through 16, bounded by action size.

Each bucket has one header followed by four `(full IPv4 pair, class)` records:

```
header = (generation << 3) | used_count
used_count: 0..4
generation: 1..65535; zero is uninitialized
```

On a table miss, a stale bucket is logically empty. Search only the current
generation's occupied prefix. If the full pair/class matches, do nothing. If a
slot is available, append and increment the count. If full, preserve all records
and increment failed-insertion attempts. Attempts are neither unique pairs nor
network drops. Old payload cells outside the occupied prefix are ignored, not
zeroed. No FIFO, replacement policy, per-record generation or ACK is needed.

## Snapshot and generation handoff

Registers use a power-of-two bucket stride for cheap indexing. Counter snapshots
use compact rows (one header plus eight record words per bucket), without register
padding. Every modified header/key/class is mirrored with wrapping `new - old`
counter additions; counters are not incorrectly treated as writable registers.
The simulator executes a packet pipeline synchronously, so snapshots observe
complete changes. All counter cells serialize, including stale payload cells.

Initialize a reserved native table entry with generation 1, encoded as `1 << 3`.
Every 100 ms, the controller validates the entire snapshot, learns newly appended
records, installs/repairs entries using stable IDs, then requests the next
generation through that reserved table entry. Invalid snapshots cause no learning
or generation advance. Repeated callbacks at the same timestamp retry the same
actions; older callbacks do nothing. No controller action writes registers.

Keep a single register/counter watermark of the largest generation base actually
observed by an eligible unknown packet. Missing control entries pause insertion;
older delayed generation updates cannot make the dataplane reuse an older epoch.
The controller retries generation publication on later polls. A lost identity
install becomes eligible for discovery again when traffic arrives in a new epoch.
Controller learning cursors track actual bucket header/count, not an assumed
delivery time. Already consumed stale buckets are not repeatedly exported as new.

This is best-effort discovery. A packet arriving after a snapshot but before its
generation update can be invalidated by that update before observation. A full
bucket can miss a one-off pair. Ongoing traffic has later opportunities, without
a completeness guarantee. Final polling consumes the occupied records even when
no further packet arrives. Forwarding and untracked volume remain unaffected.

## Generation range and rollover

A 40-second run with 100 ms polls needs about 400 advances: use a **16-bit logical
generation**, not an 8-bit modulo counter. Keep the full 16 bits in every bucket
header; 255 to 256 must not revive an old bucket. TinyVM words are physically
64-bit, but the packed header uses at most 19 bits and at most three postcard
bytes. There is no per-entry generation field.

Advance with checked arithmetic. At 65535, freeze the generation and expose
`generation_exhausted`; never wrap to zero or reuse generation 1. Current buckets
are no longer flushed; previously stale/unused buckets may fill once. Continue
forwarding, traffic accounting, learning retained records, and using installed
entries. This terminal state is outside the 40-second operating envelope but
must be tested. Resuming discovery after exhaustion requires a fresh instance.

## Bounds and validation

Budget the default with 64 dedicated pair/class packet/byte counters; additional
learned pairs are inventory-only. This reduces the previous prototype's 128
dedicated counters to make space for the larger discovery buffer. Validate the
actual generated program against eight stages, 64 instructions per stage and one
memory resource per stage. Measure 4096-byte input/output limits with full-width
IPv4 keys, maximum generation, 350 source-IP totals and 20-port drop fields,
using the existing 21-bit packet/28-bit byte traffic-counter envelope. This is
not a bound for arbitrary counter growth or the old logger's other telemetry.

Tests must execute real TinyVM instructions and cover duplicate packets, four
colliding keys, full buckets, generation reuse from slot zero, stale payloads,
zero-valued keys, direction/class separation, native-table hits, all traffic
accounting, missing/delayed generation actions, lost identity installs, snapshot
gaps, final polling, timestamp retries, malformed snapshots, IP/pair limits,
negative mirror deltas, 255-to-256 rollover and 65535 exhaustion. Record stage and
serialization measurements in the README after implementation.
