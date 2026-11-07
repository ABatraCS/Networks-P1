# Run 3 egg logging: design

Combined design for changes to `examples/our_logger` for truth run 3,
on branch `p3-main`, incorporating Arnav's logging design and bucket-generation
discovery. Truth run 3 is our last full view of the
world with every egg on, so the logger should spend its log on the
questions runs 1 and 2 left open.

Marked **(decided)**: settled with the team. Marked **(my call)**:
the designer's choice; challenge it before building if it looks wrong.

## Implementation decisions (2026-11-07)

The measured additive design needs about 7,600 bytes per timer against 4,096.
The user approved prioritizing new telemetry in a separate `run3` build, with
these requirements overriding older retained-feature assumptions below:

- Preserve **basic sent/received packet and byte counters**, using app attachment
  ports or an equivalent identifiable grouping. Distinguish source-host ingress
  and offered-to-host output; the latter is not confirmed host delivery.
- Preserve destination-IP totals, LATENCY, CAPACITY and port drops. Replace old
  bulk customer detail, route and packet-size telemetry as needed; dedicated
  pair-volume counters are lower priority than destination totals.
- Keep the existing logger build available unchanged. Measure the new build's
  full stage, timer, callback-output, log and fuel envelope.
- For camera debugging, prefer a small selected **per-IP [15 s,25 s)** sample
  with both source-observed sends and receiver-switch **offered-to-host** counts,
  accompanied by shared-link drops. The user approved this proxy explicitly.
  Do not claim confirmed host delivery or infer individual camera losses from
  link-wide drops. Use data-driven selection and explicit missing coverage.
- Discovery supports fewer than 16 buckets if needed for the measured budget;
  document actual capacity and collision/coverage costs. Full buckets preserve
  existing entries and unknown traffic remains explicit.

## Measured implementation choices

The isolated `run3` profile implements the approved replacement with eight
four-way discovery buckets (32 pending records) and 350 shared IP identities.
There are no pair-volume counters. Destination totals take precedence even if
512 pair identities are already learned. The stressed combined input is 3,841 B;
the eight native stages fit with one stage at the 64-instruction limit.

Coarse destination snapshots use 8-second cadence and basic app-port totals use
4-second cadence, both with final cumulative snapshots. Counter collection and
selected fine histories remain at 100 ms; network batches remain staggered every
2 seconds. Transport ports use the accepted nonzero-packet counter alternative.

To preserve destination/basic/fine/final records under heavy traffic, the logged
pair inventory has a global **4,096 encoded-byte quota** with explicit logged/omitted counts;
a collector-only **512-IP dictionary** compresses IP-bearing run3 log records.
Switch reports retain full IPv4 addresses; failed log writes cannot define IDs.
Dictionary saturation falls back to lossless literals. The user clarified that
500-ish addresses refers to the shared output dictionary: the 350-IP per-switch
limit and timer layout remain unchanged. Observed truth-log maxima were 248/290
IPs at S7 and 221/230 at S2 in runs 1/2; these are lower bounds, not guaranteed
bounds on hidden traffic. See [capacity evidence](../../../examples/our_logger/RUN3_IP_CAPACITY.md)
and [dictionary format](../../../examples/our_logger/RUN3_DICTIONARY.md);
this does not stop native discovery. Final cumulative rows may consume reserved
space while retaining 2 KiB; coverage records have priority. Actual end-to-end
coverage, not merely fitting the cap, is required by the validation suite.
Heavy replay exposed export losses in final flooded reports. Sources now pace
batches at one bundle per callback. A beacon-parent tree was tested and rejected:
fast reverse-direction beacons can select a forward report queue starved by
customer traffic. Multipath flooding remains, with sequence deduplication and
bounded callback output. Optional final destination retries were removed because
they crowded the final drain. Native final queues drain in the combined fixture;
end-to-end final coverage remains under validation. Customer forwarding is unchanged.

The user also approved phase-independent Fortnite selection: nine consecutive
covered quiet 100 ms bins, with active periods before and after, instead of an
aligned whole quiet second. Exact counters determine selection before quantization.

The selected camera sample is globally bounded to eight source IPs, selected at
13 seconds for the 15–25 s window. The user approved reserving two slots for exact
physical attachments **S6 p101 (Cam-B) and p102 (Cam-A)**. Their smallest learned
TCP source IPs bypass the steady-traffic qualification and global score ranking;
the remaining six slots use the existing qualifying app-port ranking. IPs remain
learned at runtime and are used at both observation ends. Missing reservations
are logged explicitly and left empty; late discovery cannot repoint the sample.
This samples one IP per attachment, not all hosts of a multi-host app.
Late qualifying sources are outside this sample. Receive is explicitly a host
queue offer. Actual callback offsets and history sampling-offset bounds are
recorded; nominal 100 ms labels do not claim perfect grid-aligned observation.

See [the implementation guide](../../../examples/our_logger/RUN3.md),
[resource measurements](../../../examples/our_logger/RUN3_RESOURCES.md) and
[test coverage matrix](../../../worlds/run3-validation/README.md). These measured
choices supersede conflicting estimates in the original proposal below.

## Testing checkpoint

The implementation is on `p3-main`, explicitly marked testing. All 13 controlled
replays finished: five have complete required coverage and eight stress/degradation
cases have missing coverage, despite zero numerical mismatches in received records.
[TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) records the tested artifact,
all results and unresolved final-export/log-allocation issues. Do not treat this
checkpoint as ready for the hidden truth run.

## Goals

1. **Destination-IP visibility:** preserve actual source and destination IPs
   in the general learned pair/class inventory, so outgoing traffic patterns
   can be associated with their destination IPs during offline DDoS analysis.
   No separate one-way-UDP sender selection or destination report is needed
   **(decided, user clarification 2026-11-07)**.
2. **Fortnite-like pauses at 100 ms:** a UDP sender with at least nine
   covered quiet bins between active periods gets its sending logged per
   100 ms. Selection works across second boundaries; measured sampling offsets
   bound timing precision. Run 2's Fortnite player cycles 4 s on,
   1 s off, then a double second.
3. **Repeated sequence numbers:** count, per sending customer per
   second, equal-to-highest and below-highest sequence observations at each
   local app ingress port. These are evidence for echoes/retransmits, not
   definitive classifications.
4. **Per-camera-host loss:** packets sent against ACKs returned, for
   each camera-like sender.
5. **Camera-like flows at 100 ms:** every steady TCP sender gets its
   sending logged per 100 ms, using the broad rule (decided; see below).
6. **Room for all of it:** stop writing per-port LINKS records (tag 14
   and its short form) but keep the `links` feature, since it sets the
   64 KB cap and feeds bursts and drop bursts. Keep LATENCY **(decided)**.
7. **Nonzero transport ports:** record which nonzero source/destination
   ports appear, or count packets carrying them if that is substantially
   cheaper. Run-wide totals per switch/interface/direction are enough;
   no per-customer or time-series breakdown is required **(decided,
   user clarification 2026-11-07)**.
8. **High TTLs:** two run-wide packet counters at each switch input
   interface: arrival TTL strictly greater than 64, and strictly greater
   than 66. No per-customer or time-series breakdown **(decided,
   user clarification 2026-11-07)**.

## Non-goals

- New detectors or claims. This branch only logs.
- Changes to other existing records.

## Anti-goals

- **No addresses:** don't pick any target by address or prefix. Every
  rule picks by behaviour **(decided)**. Claim runs reshuffle addresses,
  and run 3 may not match runs 1 and 2.
- **No lost records:** don't let new records push LATENCY or
  end-of-run records past the cap.
- **No broken program:** don't break the data-plane program's
  stage, instruction, or timer limits. A rejected program logs
  nothing.

## Constraints

### Log budget

Truth runs cap the log at 65,535 B. Run 2's log was 50,490 B:

| Kind | Bytes |
|---|---|
| local_traffic | 19,002 |
| links (dropped by this design) | 9,691 |
| latency (written last, into the room left) | 8,380 |
| pairs | 5,188 |
| routes, low_ttl_hosts, size_quartiles, drops, others | 8,229 |

Without links that's 40,799 B, which leaves about 24.7 KB free.

### Data-plane limits

- **Stages:** at most 8 (`MAX_STAGES`, [src/tinyvm.rs:301](../../../src/tinyvm.rs)).
  With the default features (switch, links, routes, ttl) the logger
  already uses all 8. See the stage-count assertion in
  `the_program_assembles_and_fits_a_timer`.
- **Instructions:** at most 64 per stage.
- **Timers:** every timer carries every counter array and must fit in
  4,096 B (same test).
- **Punts:** 80 events/s per switch in the truth-like worlds,
  shared with the keepalive punts that feed LATENCY.

### What a packet tells us

- `flow_id` and `app_id` read 0. The local ordinary app generator leaves
  `src_port`/`dst_port` unset, but the logger must observe nonzero values
  rather than assume all traffic has zero ports (item 7). TinyVM exposes
  both fields; an unset field reads as zero. The proposed pair key is
  (ip_src, ip_dst, ip_proto), which does not distinguish transport ports.
- Sequence numbers ([src/flow.rs](../../../src/flow.rs),
  [src/app.rs](../../../src/app.rs)):
  - Every customer data packet carries one. The first is 0 and the
    rest count up.
  - TCP senders resend what isn't ACKed in time. The timeout is
    100 ms before the first RTT sample.
  - UDP is never resent.
  - `echo` sends every data packet twice in the same tick, with the
    same sequence number.
  - A multi-host app sends from its hosts in turn, sharing one
    sequence counter.

### Timing

- The controller ticks every 100 ms (`TICK_NS`) and gets every counter
  each tick. So 100 ms series cost log bytes only, not data-plane work.
- Reports go out every 2 s, staggered by switch.
- The run is 40 s (`RUN_NS`).

## Design

### Item 1: general pair inventory with destination IPs

Use the shared discovery inventory for all traffic classes, without a dedicated
UDP-sender destination log or one-way-traffic selection rule. For this requirement,
"egress IP" means the packet's destination IP (`ip_dst`), not the switch's
physical egress port or a next-hop address. Preserve the full IPv4 destination,
including for learned inventory-only pairs, rather than logging only a customer,
prefix, hash or opaque ID with no exported mapping. Do not hardcode a flood target.

Outgoing traffic patterns and destination identities support offline analysis;
this logging design does not itself assert that a pattern proves DDoS. Discovery
remains bounded and best effort as specified below.

**Mechanism (decided, user clarification 2026-11-07):** the full
bucket-generation discovery specification is merged below from
`codex/timer-discovery` commit `a3a81cf`. This document is the single source of
truth for discovery and logger integration. It replaces the earlier UDP-only
seen-pair hash and first-packet punts, not a second parallel mechanism.

### Timer-based IP and pair discovery

This replaces the native prototype's FIFO, publication sequence and separate
pending cache. The prototype remains isolated from `our_logger`; integration,
WASM fuel and the complete logger telemetry budget remain outstanding.

#### Packet behavior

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

#### Snapshot and generation handoff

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

#### Generation range and rollover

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

#### Bounds and validation

The isolated prototype budgets 64 dedicated pair/class packet/byte counters; additional
learned pairs are inventory-only. For integration, destination totals take priority as specified below. This reduces the previous prototype's 128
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

#### Discovery logging

Each exported pair identity must resolve to `(source IPv4, destination IPv4,
class)`. If reports/logs use compact IP IDs, export their full-address mappings
with switch/run scope so the offline decoder can recover the destination IP.
Missing mappings must be explicit unresolved identities, never silently assigned
to another IP. Validate destination reconstruction for TCP, UDP and inventory-only
pairs, including multiple destinations from one app.

The prototype's 64 pair-volume slots are not the integrated requirement:
see the revised priorities below. Destination totals take precedence over pair
volume. Inventory-only pairs still retain identities; unknown destination volume
must remain explicit rather than being assigned to a guessed IP.

**Integration budget remains open:** the isolated prototype's stressed timer
input is 3,954 / 4,096 B, leaving 142 B before the existing logger's other
telemetry. Its six stages and serialized input/output must be measured together
with this design's features. The former UDP-only estimate of under 1 KB is not
a validated budget for the combined discovery inventory.

### Revised priorities: destination totals and camera histories

**Decided, user clarification 2026-11-07:** prioritize packet/byte totals for
 every learned destination IP over dedicated pair-volume counters. Keep pair
identities, but reduce or remove their 64 dedicated counter slots as needed to
fund destination totals. The 350-IP identity bound remains; report unknown or
capacity-exceeded destination traffic explicitly. Totals begin when tracking is
installed, with coverage recorded; never retroactively attribute earlier unknown
traffic. These destination totals observe locally originating traffic, avoiding
summing the same packet at every transit switch. They are offered destination
traffic, not proof of end-host delivery. Exact counter allocation and report
cadence require measurement; a run-wide total alone does not show temporal bursts.

**Camera detail:** prefer per-IP 100 ms histories, but permit a bounded set of
relevant links if that fits substantially better. Record **both send and receive**
for either representation. Prefer a contiguous **[15 s, 25 s)** slice (100 bins)
as the initial budget-saving option; full-run per-IP detail is optional. This
supersedes the blanket full-run/per-customer requirement below for cameras only;
Fortnite selection and history remain separate.

- Use one-byte logarithmic packet-count bins: 100 send + 100 receive bins cost
  **200 B per selected IP or directed link**, before identity, timing and coverage
  headers. Separate byte-count series would double that payload; do not claim
  exact bytes from a mean packet size. Selection and bin arithmetic use exact
  counters before encoding.
- Link histories identify the directed link and both observation endpoints.
  Sending means actual transmission, receiving means arrival at the far end.
  If existing counters only measure queue offers, label them offered explicitly
  and do not substitute them for actual transmission without noting the gap.
  Reverse-direction traffic is a separate series, not the receive half.
- Per-IP histories identify source emission and destination reception observation
  points. Switch output offered to a host is not confirmed host receipt; validate
  the available observation hooks and label any proxy honestly.
- Link aggregation combines cameras and unrelated traffic; it cannot establish
  individual camera loss. Send/receive bins can differ because of propagation
  and queueing across bin boundaries, even without loss.
- Select a small bounded set based on camera-like traffic and observed routes,
  without hardcoded IPs. The later approved S6 p101/p102 reservations above are
  an explicit attachment-based exception to general traffic ranking; other worlds
  must preserve those camera attachments or change the configuration. Use common simulation-time bins, explicit
  missing coverage, and deterministic selection. The exact cap and choice of
  per-IP versus per-link detail are implementation decisions based on measured
  timer, instruction and log budgets.
- Narrowing the exported time slice reduces log bytes, not automatically timer
  snapshot size. Reuse existing observable counters where possible; measure any
  new receive-side counters in the combined program.

### Items 2 and 5: 100 ms series

**Controller only. History kept:**
- The controller keeps, for every customer slot and class at its
  switch, the last 40 s of 100 ms packet deltas.
- That's 400 bins per slot, in memory; nothing is logged until a slot
  is picked.
- When a slot is picked, its history from 0 s goes out too, so a late
  pick still has the start of the run.

**Rules:**

| Item | Picks a slot that... | Run 2 result |
|---|---|---|
| 2, Fortnite-like | sends UDP, with at least nine consecutive covered zero 100 ms bins between covered ten-bin windows containing at least 20 exact packets each; windows may include quiet padding | broadened to catch phase-shifted pauses; replay validation below |
| 5, camera-like (broad, decided) | sends TCP data every second for 10 s in a row, at least 20 pkt/s on average, with a per-second standard deviation under 30% of its mean | 17 series: both cameras, Netflix, Offsite, Ledger, Vault, 5 Cloudflare hosts, Cloudflare users, Home users, Fastly host, Amazon Prime member, Login, one unknown S7 sender |

The run 2 result for item 5 was checked over 1 to 38 s. The 10 s
online version is my call and may pick a few more series.

**Details (my call):**
- **Once picked, a slot logs to the end of the run.**
- **Each bin uses the existing one-byte logarithmic count encoding**
  (`bursts::encode_count`, `lower`, and `range`): eight steps per doubling,
  code 0 is exact zero, codes 1..254 are integer ranges, and code 255
  is an explicit overflow lower bound. It does not saturate at 255 packets.
  Reuse the same encoding for network reports and stored logs; display ranges
  rather than treating codes or decoded estimates as exact packet counts.
- Compute deltas and selection rules from exact controller counters before
  quantization. Retrospective history must use this encoding too, never a
  saturating raw u8 count. Keep timing/coverage validity separate from count
  codes: an absent observation is not an exact zero bin.
- A picked slot can log its mean packet size once for approximate byte
  estimates. Multiplying a count range by that mean does not recover exact
  per-bin bytes, especially when a customer slot combines different packets.
  The 100 ms boundaries and genuine zero bins remain exact.
- **Records go out with the 2 s reports:** one record per picked slot
  per report, holding twenty 1 B bins.
- **Cap per switch:** at most 12 picked slots per switch. Run 2's
  busiest, S7, would pick 9.
- **Cost:** about 500 B per slot per run with headers. 18 slots is
  about 9 KB.

### Item 3: repeated sequence numbers

**Counted at the sender's own switch,** on data packets coming in from
its host ports. ACKs are not counted. Nothing can be reordered before
that point, so the shuffle egg can't fake a repeat.

**Identity and data plane:** use the physical local app ingress port, not an
IP-pair hash. In this simulator one app owns each attachment port, while one
app's sequence stream can span several source IPs and destinations. Echoes and
retransmissions can therefore change endpoint pairs. Keep forwarding and pair
inventory independent of this sequence detector.

- Keep one highest-sequence register plus initialization state per app port.
- Exclude ACKs, logger reports and keepalives. Skip sequence zero because the
  exposed field also uses zero for an absent sequence.
- Initialize on the first eligible nonzero sequence.
- Equal to highest: increment an equal-to-highest counter.
- Below highest: increment a below-highest counter.
- Above highest: update the stored highest sequence.
- Preserve the full exposed sequence value; do not pack it into a truncated
  hash tag. Discovery-generation changes must not reset this state.
- Log both counters per switch/app ingress port per second through existing
  batches. No first-repeat identity punts are needed. Customer labels may be
  resolved separately without merging independent app-port sequence states.

**Interpretation:** equal-to-highest can be an echo or a retransmission of the
newest packet. Below-highest can be an older retransmission or injected traffic;
it does not prove that this exact sequence was previously observed. These are
observations, not definitive echo/retransmit classifications. Verify the
one-app-per-port assumption; multiple independent streams sharing a port would
invalidate this grouping. Sequence resets/wraps require explicit treatment in
validation rather than silently interpreting them as ordinary retransmissions.

**Stage budget:** all 8 stages are in use. Fold this into existing
stages, within their instruction and memory-resource limits, and keep
the timer under 4,096 B. **If it can't fit without removing an
existing feature, stop and ask the team which to give up.**

### Item 4: camera send/receive evidence

Use the paired send/receive observations specified above for selected camera IPs
or links. Existing per-customer sent-data and returned-ACK totals remain useful
context, but their difference is an acknowledgment deficit, not exact packet loss.
ACK delay/loss, duplicate data and retransmissions affect that difference. A
link-level fallback cannot provide per-camera attribution; missing observation
coverage must be explicit.

### Item 6: dropping LINKS records

Stop emitting LINKS records and their short form. Keep everything the
`links` feature gates, including the C_LINK counters that bursts use
and the 64 KB cap. Update the tests that expect a LINKS record.

### Item 7: nonzero transport ports (decided)

This concerns packet `SrcPort` / `DstPort`, not physical switch port
numbers. Observe customer data and ACK packets, excluding logger reports
and keepalives, on host-facing and inter-switch interfaces.

- **Grouping:** `(switch, physical interface, ingress/egress)`, accumulated
  across the run. No customer attribution, flow key change or 100 ms
  breakdown is required for this measurement.
- **Preferred:** distinct nonzero source-port and destination-port sets.
  Repeated values need not be logged again. Bound any set storage and
  explicitly mark overflow or incomplete discovery; never present a
  truncated set as complete.
- **Accepted simpler implementation:** one cumulative packet counter per
  grouping, incremented when `SrcPort != 0 OR DstPort != 0`. A packet with
  both nonzero counts once. This answers whether nonzero ports occur but
  deliberately does not recover their values. Select this option if sets
  cost too much; both mechanisms are not required.
- Ingress uses the actual ingress interface. Egress uses the harness's
  selected interface only when present (`HarnessEgress - 1` in TinyVM).
  Physical port zero is valid. Egress is offered traffic, not confirmed
  delivery, and ingress/egress observations must not be summed as unique
  network packets.
- Export through the existing batched reports and final-drain schedule.
  Include coverage/cutoff information and explicit empty/zero results for
  covered interfaces so missing reports are not mistaken for no nonzero
  ports. No per-second log series is needed.

The combined implementation must choose and measure this representation
against the stage, timer-input and log budgets. Sets need observed values
transferred to the controller; a controller-side set alone cannot see
unsampled packets. The counter alternative avoids that discovery cost.

### Item 8: high-TTL totals (decided)

Keep two cumulative packet counters for every `(switch, ingress_port)`:

- `ttl_gt64`: arrival TTL >64; increment when VM-visible `IpTtl >= 64`.
- `ttl_gt66`: arrival TTL >66; increment when VM-visible `IpTtl >= 66`.

These overlap: arrival TTL 64 increments neither; 65 or 66 increments only
`ttl_gt64`; 67 through 255 increments both. Thus `ttl_gt64 - ttl_gt66`
also gives the number arriving at TTL 65 or 66. No exact TTL set or
histogram is required.

The harness decrements TTL before invoking TinyVM (`src/sim.rs::harness_ingress`).
Compare the raw VM value against 64 and 66 inclusively to count **arrival TTLs
before this switch's decrement**. This is the user-requested correction on
2026-11-07; it does not reconstruct the original sender's TTL across hops.
New interface records use tag51/subtype13. Legacy subtype3 retains its original
program-observed strict-threshold meaning when decoding saved logs.

Observe customer data and ACKs, excluding logger reports and keepalives.
Keep each physical input interface distinct, including port zero, host
interfaces and inter-switch interfaces; do not collapse all host inputs
into one class. Do not add egress or customer dimensions. A packet can be
observed at several switches, so these are per-interface observations,
not globally unique packet counts.

Accumulate across the run; do not reset these counters with discovery
generations. Use the existing batched reporting/final drain and record the
coverage cutoff. Report explicit zeros for covered interfaces. Repeated
cumulative reports replace older totals rather than being summed; missing
coverage is not zero. No 100 ms or per-second series is needed in the log.

This costs two counter cells per observed input interface (40 cells for
20 interfaces), plus encoding/report overhead. Measure the combined timer,
stage and log budgets; a small final log does not imply zero timer cost.

### Staying under the cap

- **LATENCY's room:** the logging switch already writes LATENCY last,
  into the room left. New record kinds must leave it.
- **Reserve:** write a new-kind record only while the log plus a
  10 KB reserve stays under the cap. Run 2's LATENCY was 8,380 B.
- **Order:** 100 ms series stop at the cap less 12 KB, before the other
  new kinds, which stop at the cap less 10 KB. Series are the largest
  and least essential.

## Budget

| Item | Est. bytes |
|---|---|
| Existing records without LINKS (run 2) | 40,799 |
| 1: shared pair/class discovery inventory | Pending integrated encoding and measurement |
| 2 + 5: 100 ms series, ~18 slots | ~9,000 |
| 3: per-app-port sequence observations | Re-measure; previous estimate ~2,000 |
| 4: per-host loss | 0 |
| 7: nonzero transport ports | Pending set/counter choice and measurement |
| 8: high-TTL totals | Two counts per switch/input interface; encoding to measure |
| **Subtotal before items 1, 7 and 8** | **~51,800 of 65,535** |

## Testing

- **TDD, per the repo's rules:** each item's tests sit in the file that
  implements it (small new submodules, e.g. `fine_series.rs` and
  `repeats.rs`).
- **Unit tests:** the selection rules. Feed each rule run 2-shaped
  counter sequences and its near misses:
  - for item 2: a steady UDP sender, a 2 s burst, and a sender that
    stops for good;
  - for item 5: an on/off sender (3 s on, 1 s off), a late starter,
    and one that stops at 18 s;
  - for item 3: multi-source/multi-destination echo and retransmit, independent
    app ports, initialization, seq 0, full-width sequences, resets/wraps, ACK
    exclusion and discovery generations preserving sequence state.
  - for item 7: both transport ports zero, source-only/destination-only
    nonzero, both nonzero counting once, repeated/distinct values, physical
    interface zero, absent egress, transit traffic, internal report
    exclusion, incomplete coverage, and set overflow if sets are used.
  - for item 8: observed TTL 64/65/66/67/255, separate host and switch
    input interfaces, internal packet exclusion, cumulative report retries,
    discovery-generation changes preserving totals, coverage cutoffs, and
    an integration check for the harness's pre-pipeline TTL decrement.
- **100 ms encoding:** test reuse of the existing count codec, exact zero,
  bucket boundaries, counts above 255, overflow, retrospective/live encoding
  agreement, and selection from exact counts before quantization.
- **Discovery integration:** retain the bucket-generation spec's real-TinyVM
  tests, including full/duplicate buckets, class separation, table-hit bypass,
  missing/delayed installs, snapshot gaps, final drain, exact traffic accounting,
  255-to-256 transition and generation exhaustion. No discovery punts or
  completeness claims are permitted.
- **Program limits:** `the_program_assembles_and_fits_a_timer` must
  still pass: 8 stages at most, and the timer at most 4,096 B.
- **Replay:** run the logger on `worlds/truth-like/run1.toml` and
  check `scripts/stress-check.py --cap 65536` passes. Teach it the new
  tags. Then confirm:
  - the series pick the cameras and the Fortnite player;
  - the repeat counts show Cam-A's retransmits;
  - the log ends under the cap with LATENCY intact.

## Left to the builder

- Tag numbers and exact record layouts (document them in `lib.rs`'s
  header table).
- The register layout and sequence-reset handling for item 3.
- Where in the existing stages item 3's instructions go.
- How the controller stores the 100 ms history.


## TODO: unresolved decisions and integration

This checklist tracks the isolated `run3` implementation. Checked items have
implementation and focused tests; they do not imply complete end-to-end delivery.
The measured choices at the top supersede older estimates below. Combined replay
and the remaining transport/coverage work are tracked separately in the schedule.

- [x] **Measure the combined TinyVM budget.** The isolated discovery prototype
  uses 3,954 / 4,096 timer-input bytes. Measure discovery together with existing
  telemetry, repeats, transport-port observations and high-TTL counters against
  stage, instruction, memory, timer input/output and WASM fuel limits. Do not
  assume the isolated prototype's remaining 142 bytes can accommodate them.
- [x] **Rewrite the repeat-detection design.** Item 3 now uses per-app ingress
  port sequence state, without IP-pair hashing or first-repeat punts.
- [x] **Implement and validate repeat detection.** Verify port ownership,
  endpoint rotation, initialization, full-width sequences and reset/wrap
  behavior. Confirm stage/timer fit; the design rewrite is not implementation.
- [x] **Choose transport-port sets or counters.** Prefer bounded distinct
  source/destination port sets per interface/direction if they fit; use the
  accepted nonzero-packet counter alternative if materially cheaper. Specify
  bounds, overflow/completeness markers and measured cost.
- [x] **Specify retrospective history delivery and final drain.** Define bounded
  chunks for late-selected 100 ms series, backlog versus live-report priority,
  end-of-run scheduling and deterministic selection when more than 12 slots
  qualify. Report missing coverage and truncation explicitly; never turn missing
  bins into zeros. Validate the busiest combined report batches.
- [x] **Set camera scope and semantics.** Prefer per-IP send/receive histories;
  permit selected-link aggregation and a 15–25 s slice to fit the budget. ACK
  deficits are not exact loss. Both observation directions are required.
- [x] **Measure camera observation feasibility.** Choose bounded IP/link coverage,
  verify actual send/receive hooks versus offered-traffic proxies, and measure
  timer and log costs. Document aggregation and coverage limitations.
- [x] **Clarify destination logging.** Keep actual destination IPs in the
  general pair/class inventory; no special UDP-sender destination report or
  assumed flood destination. Goal 1 and item 1 now state this requirement.
- [x] **Implement destination totals ahead of pair volume.** Allocate packet/byte
  counters for every learned destination within the identity bound; reclaim pair
  counter space first. Validate IP reconstruction, late installation, explicit
  unknown totals and useful report cadence under the combined budget.
- [ ] **Finalize wire/log formats and total budget.** Specify record tags,
  layouts, identity references, coverage/cutoff markers and cumulative-report
  semantics. Reconcile replacement of existing PAIRS records with the new
  inventory so the budget neither double-counts nor omits it. Measure the
  combined log, preserve LATENCY/end-of-run reserves and document truncation.

Settled inputs to this work: bucket-generation discovery replaces the old UDP
punt mechanism; 100 ms bins use the existing logarithmic count codec; high-TTL
observations use the two run-wide thresholds; emitted LINKS records are disabled
while their supporting counters remain.


## Combined rewrite schedule

This is the shared dependency order for the discovery and logging rewrites;
no dates are assigned. The discovery protocol above and this checklist together
govern integration into `our_logger`.

1. [x] Merge both designs into this single specification on `p3-main`,
   and reconcile the repeat-detection design with app-port identity.
2. [x] Establish a combined resource baseline. Allocate tables/registers/counters
   for discovery and retained telemetry; measure actual serialized timer input
   and output, stages, instructions and fuel before adding optional state.
3. [x] Integrate bucket-generation discovery and its native-table fast path.
   Replace old discovery punts; retain explicit untracked accounting and all
   handoff, collision, exhaustion and final-poll tests from the discovery spec.
4. [x] Add app-port sequence observations, nonzero transport-port observations
   and run-wide high-TTL totals. Resolve the set/counter choice using measured
   costs; verify the combined limits after each addition.
5. [x] Add logarithmic 100 ms histories and selection using exact counters.
   Define deterministic slot limits, retrospective chunking, backlog priority,
   coverage markers and the final drain. Correct camera ACK-deficit semantics.
6. [ ] Finalize shared report/log formats and budget. Replace obsolete pair
   records, suppress LINKS output, preserve supporting counters and reserve room
   for LATENCY and final records. Verify destination-IP decoding and report destination-volume coverage.
7. [ ] Run combined TinyVM/WASM and replay validation, including bursty discovery,
   late history selection, missing/delayed updates, maximum report batches and
   end-of-run delivery. Record measured limits and known coverage gaps before
   committing the implementation for a truth run.
