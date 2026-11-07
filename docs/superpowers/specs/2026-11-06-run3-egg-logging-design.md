# Run 3 egg logging: current design

**ID-only format update:** the current source uses 2,048 output IDs, explicit
atomic definitions with implicit sequential IDs (tag57), fixed three-byte pair
rows and two-byte other IP fields. This removes 2 B per definition; existing
tag54 logs retain their original decoding.
There are no endpoint modes or literal fallbacks in new records. Existing
350-IP native counters and full-IP network reports are unchanged. The current
tag57 artifact passes seven replays, including 2× baseline/heavy/camera traffic,
with **40,264–63,541 B** logs and zero observation-budget/log refusals. Baseline
pair retention is **632 rows, 258 omitted**, improved from tag54's 506/384 under
the unchanged 4 KiB quota. All 32 required late-flood associations survive.
Summaries finish by 39.2–39.5 s with required source-cutoff coverage; this is not
proof that every report copy arrives or every pair fits. See the latest
[TEST_RUNS entry](../../../examples/our_logger/TEST_RUNS.md) for exact artifacts.
The 4ebd035 and tag54 replay tables below remain historical.

Reconciled on **2026-11-07** against the current combined implementation.
Periodic summaries, Sync, directional ACKs, bounded Fortnite histories, the early
camera reference and late-pair reservation are implemented. **Nine combined
paced-build cases pass**; Delayed-control testing is complete with explicit degraded coverage. Older
artifact measurements below remain labeled historical.
This is the current combined design for `examples/our_logger`, incorporating
Arnav's original proposal, timer-based bucket-generation discovery, subsequent
user decisions, and measured implementation changes. The original proposal is
preserved in Git at `f2dc6e5`; it is not an additional set of active requirements.

**Status: implemented and verified on nine public-model replays.** The final
paced artifact resolves the monolithic-freeze fuel failure, Sync-class mapping
error and unpaced export-loss coverage failure in the tested cases. Its exact
hash and results are below. Delayed-control testing is complete with explicit degraded coverage; finite
native capacities, report loss and untested maxima remain explicit limitations.

The [change record](2026-11-07-run3-implementation-changes.md) logs the decisions,
implementation commits, corrections, rejected approaches and outstanding work.
[TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) preserves individual
artifact hashes and results; tests from older binaries are identified separately.

## Goals and scope

1. Record **destination-IP packet/byte totals** for all learned destinations,
   with exact destination identities and explicit unknown volume. Retain a
   bounded general directed pair/class inventory. There is no special UDP-only
   sender detector, assumed flood destination, or dedicated pair-volume series.
   Late UDP inventory has an explicit bounded output-space reservation.
2. Preserve **basic traffic counters** at every local app attachment: source
   ingress packets/bytes and offered-to-host packets/bytes. These aggregate all
   hosts on an attachment; source-IP/port mappings provide identity context.
3. Select Fortnite-like UDP pause patterns and retain retrospective **100 ms
   packet histories**, with logarithmic counts and explicit missing coverage.
4. Record **per-source-IP camera emission and receiver-side host-queue offers**
   during **[15 s,25 s)**. Preserve shared-link drops as context. Queue offers
   and ACK deficits are not confirmed delivery or exact per-camera loss.
5. Count equal-to-highest and below-highest sequence observations per local app
   ingress port. One app's source and destination IPs may change while its
   sequence stream remains shared.
6. Record run-wide nonzero transport-port observations and high arrival-TTL
   counts at physical interfaces, including physical port zero.
7. Preserve LATENCY, CAPACITY, DROPS and topology/keepalive observations within
   actual TinyVM, timer, callback, export, fuel and total-log limits.
8. Capture ten seconds of the two Sync attachments at
   **100 ms**, in both directions, separating TCP data, UDP data, ACKs and other
   traffic so individual bursts and their responses remain visible.

This is a logging profile, not a detector or claim submission. Customer forwarding
is unchanged. Do not hardcode target IPs or infer a flood destination from an
unknown bucket. Fixed **S6 p101/p102 camera attachments** are an explicit approved
exception to general behavior-based selection; the IPs themselves are learned.

## Profile and retained telemetry

Adding the original proposal to the old logger measured about **7,600 timer
bytes**, exceeding the 4,096-byte ABI. The user approved a separate opt-in
`run3` profile that prioritizes the new measurements while retaining basic
traffic. The legacy build remains available without `run3`.

The run3 allocation replaces old bulk customer detail, ROUTES, packet-size
samples, old burst summaries and emitted LINKS records. Keeping the Cargo
`links` feature does **not** mean retaining every old link-counter/burst pipeline.
The new native allocation is measured as a whole. The implemented profile has
separate directional ACK totals and class-separated Sync histories. Basic and
destination counts retain their original semantics. Camera/Fortnite histories
and sequence observations count data; Sync separates ACKs and excludes zero-byte
announcements. There is no route-per-tick series. Internal logger reports and
keepalives are excluded.

## Implemented recording choices (2026-11-07)

These choices are implemented together and verified on the nine-case paced
actual-WASM matrix below. Delayed-control testing is complete with explicit degraded coverage; historical
replay results remain separate from the final artifact.

- **General ACK counts:** exact cumulative ACK packet counts at every local app
  attachment, separately for app-to-switch ingress and switch-to-app queue offers.
  Preserve switch, physical port, direction, source cutoff and coverage. Refresh
  every four seconds under the periodic-summary scheme; never merge directions.
  Exclude internal reports and keepalives. These are attachment totals, not
  per-IP ACK attribution or proof of host delivery. Sync additionally retains its
  already approved class-separated 100 ms capture.
- **Fortnite:** retain **20 seconds at 100 ms** per selected attachment, rather
  than the previous up-to-39-second series. Keep the existing pause qualification,
  retrospective coverage and count codec. Place the contiguous sample around
  the first qualifying pause with a pre-pause baseline and recovery; record its
  actual start and any missing/truncated bins. Do not require 20 future seconds
  after a late selection. In ticks, with `left` the beginning of the qualifying
  quiet interval and `recovered` the exclusive end of its following activity
  window, use `start = min(190, max(left.saturating_sub(100),
  recovered.saturating_sub(200)))` and `end = start + 200`. A qualifying baseline
  or recovery clipped by this sample, or an early final cutoff, is marked
  truncated. At current chunk sizes, 200 bins use
  about **320 B versus 629 B for 390 bins**, before outer envelopes.
- **Camera reference:** add **[1,6) seconds** for the two reserved camera IPs,
  retaining **[15,25)** and both observation directions. Compare the reference
  with **[20,25)** to test the observed 19-second recurrence. This adds 200 count
  codes before validity/header overhead. S6 sends observed pin bindings in
  ticks 1–5; the collector freezes their immutable prefix at 0.5 s and rebroadcasts
  it through 1 s. Later general slots append at 13 s without repointing counters.
  Unresolved identities/missing sides remain explicit. General
  camera candidates do not receive this additional reference allocation.
- **Late flood associations:** reserve **512 encoded bytes inside the existing
  4,096-byte pair allowance**, leaving at most 3,584 B for the unrestricted pool.
  Early traffic must not consume the reserve. Use it for a bounded sample of
  newly discovered late UDP associations, without a fixed destination IP. Count
  headers and dictionary definitions against the allowance, preserve omission counts,
  and test competing origins as well as the 32-source flood. The implementation
  uses source discovery/report tick >=100 (10 s) and UDP class, never collector
  arrival time. Late rows may spend the remaining unrestricted pool first, then
  the protected 512 B. Admission follows received report order and source row
  order, splitting records to fit actual encoded bytes. This reserves
  logging space, not guaranteed discovery or unlimited fan-in coverage.
- **Ports/TTL:** retain the existing nonzero-port packet counts and high-arrival-
  TTL thresholds, with periodic refreshes as approved above. No port-value set or
  full TTL histogram is added.
- **Sequence observations:** retain raw equal-to-highest and below-highest counts
  separately. No echo classification or numerical interpretation threshold is
  requested; these observations remain raw numbers.

The combined native profile has eight stages, 1,050 counter cells and a measured
3,985 / 4,096 B stressed timer input. ACK/Sync accounting and bounded histories
have focused native tests. The final nine actual-WASM cases pass output, fuel,
report-delivery and log-coverage checks; Delayed-control testing is complete with explicit degraded coverage.

## Limits, identity scopes and cadence

| Resource | Current allocation or behavior |
|---|---|
| Shared IP identities per switch | **350**, used for exact lookup and destination counters |
| Directed pair/class identities per switch | **512**, inventory only; zero dedicated pair-volume counters |
| Pending discovery buffer | **8 buckets × 4 ways = 32 records**, bounded per bucket |
| Collector output IP dictionary | **2,048 distinct IPs across the entire log**; explicit exhaustion, no literal fallback |
| Pair inventory log allowance | **4,096 actual encoded bytes**, including headers and address definitions |
| Fine UDP selection | At most **12 app ports per switch** |
| Camera selection | At most **8 distinct source IPs globally**: two reserved attachments plus six general slots |
| App/interface allocation | 16 app ports (100–115), up to 20 interfaces including switch ports 0–3 |
| Measurement sampling | 100 ms, unchanged; all declared counter cells enter each timer snapshot |
| Basic app-port reporting | Exact cumulative totals every **4 s**, plus final snapshot |
| Destination reporting | Exact cumulative tracked contributions every **8 s**, plus final snapshot |
| Repeat observations | Nonzero cumulative rows each **1 s**, all app ports at final cutoff |
| Interface/nonzero-port/TTL and ACK reporting | Cumulative refreshes every **4 s**, including covered zeros |
| Collector summary freeze | First callback at/after **38.5 s**; preserve original row cutoffs |
| Frozen preparation/drain | At most **128 identities** prepared and **2,400 encoded bytes** written per callback |
| Report batching | Staggered **2 s** starts; at most one queued bundle per callback |
| Normal measurement end | **39 s**, then drain before the 40 s run ends |
| Total team log | **65,535 B** |

The user clarified that “500-ish IPs” means the shared **output dictionary**, not
500 counters on every switch. No 500-IP native allocation or alternating timer
sampling was implemented. At the stated counter envelope, 500 native identities
would need approximately 5,035 timer-input bytes with the new counters; the
current 350 fit in 3,985.

Cumulative rows replace earlier readings. Differences require two available
readings; missing reports are not zeros. Destination totals begin at effective
identity installation and never retroactively assign earlier unknown packets.
A source switch's destination totals are locally originating offered traffic,
not an end-host delivery count or a sum over every transit hop.

## Implemented periodic summaries and a 38.5 s collector freeze

**Implemented and verified in the nine-case paced matrix.** The user accepts losing the last second or two of
traffic. The goal is to avoid losing whole-run measurements merely because a
final remote report disappears, not to guarantee an exact 39 s snapshot from
every switch. This section supersedes the final-only summary policy as the
implementation target; the cadence table above documents the existing code.

### Periodic source reports

- Send cumulative basic/interface/status summaries every **4 s**, including
  nonzero transport-port, high-TTL and directional ACK counts.
  Retain the existing one-second repeat observations used for time analysis.
- Initially keep the larger destination-IP updates every **8 s**. Increasing
  their frequency requires a combined export/event/fuel budget measurement.
- Stagger switches and use the existing **2 s report batches**, with bounded
  chunks and output per callback. A reporting epoch must not create one
  simultaneous network-wide burst or one oversized report.
- Periodically resend unchanged cumulative values, including covered zeros.
  Do not rely solely on change suppression: a lost change must be recoverable
  even if the counter subsequently stays constant. ACK-based repair is an
  alternative future design, not required by this revision.
- Preserve each row's source measurement cutoff. Chunked destination reports
  must retain per-row coverage; receiving one chunk does not establish receipt
  of every identity in that snapshot. No new counter cells are implied by
  periodically reporting counters already sampled every 100 ms.

### Collector aggregation and time histories

Continuously maintain the newest received cumulative value and its measurement
cutoff, keyed by **origin switch, record type and port/IP identity**. Replace
older readings; **never sum cumulative snapshots**. Ignore duplicate or delayed
older updates. Keep counter resets and missing coverage explicit rather than
merging distinct counter lifetimes or treating missing values as zero.

This cache is for final totals. Preserve timestamped observations needed for
rate analysis, including basic traffic readings, repeat observations and the
Fortnite/camera histories. The approved Sync capture below follows the same rule.
Histories may be compressed or emitted incrementally, but must not be reduced
to only their newest counter. Repeated unchanged snapshots need not consume
repeated final-log rows; the collector can combine them while preserving the
actual coverage interval.

### Freeze and bounded final logging

At the collector's **38.5 s callback**, freeze the summary view accumulated from
reports already received. Updates arriving after the freeze do not mutate that
view. No synchronization with a last report from each switch is required.
For example, a counter last measured at 36 s is exported as **through 36 s**,
not relabeled as through 38.5 s. Log never-received and stale coverage explicitly.

Serialize and write the frozen summary over bounded callbacks before the
**40 s** run ends. Do not attempt one giant LogWrite/action batch or defer all
aggregation work to the freeze callback. Preserve room and callback budget for
this drain alongside any history/latency work. Final ordering must obey the
shared dictionary's commit-on-write rules, and chunk progress must not advance
when an output cannot be emitted. The implementation reserves 16 KiB and freezes in O(1). Each callback prepares
at most 128 identities and writes at most 2,400 encoded bytes, also checking the
combined action budget and leaving 2 KiB for final metadata. Chunk preparation
groups at most 32 adjacent identities sharing source/type/exact cutoff. Progress
advances only after a committed LogWrite. SummaryEnd counts cached identities,
including unprepared ones, not encoded records: destinations/basic/interface/ACK
ports and reset markers each count one; status, manifest and timing each count
one. A nonzero pending count at the final deadline explicitly reports incomplete
drain. The first monolithic-freeze replay exhausted fuel. Incremental preparation
removed that execution failure, but a subsequent independent audit caught a
controller Sync-class ordering error. Both are corrected in the final paced
artifact, whose nine normal/pressure replays pass. Their failed predecessors
remain recorded; Delayed-control testing is complete with explicit degraded coverage.

The frozen totals and retained histories may have different cutoffs. Coverage
metadata must describe what the collector actually recorded, not just what a
source produced. Failure to receive a final update should leave a usable earlier
summary, rather than erase the measurement or manufacture a zero tail.

### Required validation

- Drop the final remote update: an earlier TTL/port/destination total must still
  appear with its original cutoff.
- Drop a changed update, then keep the value constant: a periodic resend must
  repair the collector's state.
- Deliver duplicates, reordered updates and partial destination chunks: no
  double counting, stale overwrite or false whole-snapshot coverage.
- Verify counter resets, covered zeros and never-observed entries remain
  distinguishable; preserve history bins and rate changes through aggregation.
- Test reports just before/after 38.5 s, freeze callback delays, and a busy
  collector during the drain. Verify bounded serialization/fuel and completion
  before 40 s on the exact WASM, including reserved log capacity.
- Rerun combined stress cases and report received cutoffs. Missing the accepted
  tail alone is not a release blocker; missing whole-run summaries or silently
  truncating the collector drain remains a coverage failure.

## Implemented ten-second Sync burst capture

**Implemented and verified in the nine-case paced matrix.** Capture a burst or two from each of the two Sync
source attachments, with **100 bins of 100 ms** and their returned traffic.
Use **[18 s,28 s)** as the initial test window: it includes quiet lead-in and
at least two complete bursts under the observed approximately 20/24 s timing.
A third burst may start near the boundary and must be labeled partial. This
window is an observed-timing assumption, not a guarantee for shifted workloads.

### Identity, directions and classes

- The two verified Sync attachments are **S1 p101/p102**. Their associated
  source IPs are learned and logged; no customer prefix is hardcoded and no
  generic top-K slot is required.
- At each selected attachment, measure **app-to-switch ingress** and
  **switch-to-app egress offers**, including returned ACKs. The second direction
  is before host-queue drops and is not confirmed application receipt. This
  proposal samples both directions at the source attachment, not another
  per-IP trace at the distant peer.
- Split packet counts into mutually exclusive **TCP data, UDP data, ACK, other**
  classes. ACK classification uses packet kind first; an ACK must not also count
  as TCP data. Exclude internal reports, keepalives and zero-byte startup
  announcements from this burst capture. Retain existing basic traffic totals
  with their original semantics.
- Preserve exact per-class packet totals for the covered sample alongside the
  compressed bins. Derive protocol/class proportions from those totals; do not
  present logarithmic bin midpoints as exact counts. Keep exact cumulative byte
  totals at the existing basic cadence; per-class/per-bin bytes are not required
  by this revision.
- This is per-attachment aggregation. If multiple hosts share an attachment,
  retain that attribution limitation; IP mappings cannot reconstruct separate
  per-host histories afterward.

### Local compression and delivery

Read the counters every **100 ms**, form deltas locally, and encode using the
existing logarithmic packet-count scheme. Run-length encode repeated encoded
values (especially quiet stretches), with a packed-bin fallback when shorter.
Every chunk carries explicit identity, direction/class, time coverage and
validity. Missing bins are not zeros or a continuation of the previous rate.
Do not suppress unchanged observations without recording their covered duration.

Send bounded chunks through the existing staggered **2 s batches**, rather than
one report per 100 ms observation. The collector preserves the history and
class totals through its 38.5 s summary freeze; it must not collapse the capture
into only a final cumulative value.

The full sample contains **2 attachments × 2 directions × 4 classes × 100 bins**
= **1,600 count-code bytes** before validity and headers. Tag 50/subtype 7
uses 20-bin chunks with a fixed 18-byte prefix including an exact u64 covered-bin
total. Packed fallback is 43 bytes per chunk; constant RLE is 23 bytes. Thus all
16 histories use at most **3,440 B** (80 chunks), or **1,840 B** when every chunk
is constant, before network envelopes. Missing runs carry validity separately.
The exact format is in FINE_SERIES_FORMAT.md; this supersedes the earlier 2.5 KiB
estimate that excluded direction/class metadata and exact totals.

ACK/protocol separation is implemented in native TinyVM counters;
existing aggregate counters cannot supply those counts retrospectively. Validate
instruction/stage capacity, timer serialization, callback size, fuel, export
load and collector log reserve together before declaring this feature fitting.

### Required validation

Use two distinct Sync streams with approximately one-second bursts separated by
three-second quiet periods, then test shifted phase, changed rates, no burst,
missing ACKs, delayed ACKs and mixed protocol traffic. Check both directions and
all classes against actual collector receipt. Confirm that ACKs are counted once,
zero-byte announcements are excluded, partial bursts remain partial, and lost
chunks remain explicitly missing. Compare RLE and packed decoding on quiet,
steady, alternating-count and missing-bin sequences; class totals must match
exact packet observations over the covered sample.

## Timer-based IP and pair discovery

The integrated implementation is
[run3_discovery.rs](../../../examples/our_logger/src/run3_discovery.rs). It replaces
old first-packet/UDP discovery punts with a native exact-table fast path and a
bounded pending hash table drained by the controller. The isolated timer-discovery
prototype is historical; its 16-bucket and dedicated pair-counter allocations
are not the integrated allocation.

### Packet behavior and full buckets

Observe local host ingress. A native exact table maps full source/destination
IPs to stable IDs and directed `(source ID, destination ID, class)` to learned
pair identities. Classes distinguish other, TCP data, UDP data and ACK. This is
not a transport-port or application-flow-ID key. Pure transit packets do not
create another copy of the pair inventory at each hop.

Hash pending records with `(src XOR dst XOR class) & (bucket_count - 1)`, then
compare full keys. The controller also learns observed source-IP/app-port
associations. The inexpensive hash can concentrate many keys in one bucket;
32 slots overall do not guarantee that 32 arbitrary concurrent keys fit.

Each bucket has a header and four pair/class payload records:

```
header = (generation << 3) | used_count
used_count: 0..4
generation: 1..65535; zero is uninitialized
```

On a table miss, treat a stale bucket as empty, and search only the current
occupied prefix. Suppress duplicates. Append when a slot is free. When full,
preserve existing records and count failed insertion attempts; never overwrite
an entry to admit a new pair. Attempts are not unique missing pairs or drops.
Stale payload cells outside the occupied prefix need not be cleared.

All eligible pair volume remains explicitly **untracked by pair**, even for
learned inventory identities: the integrated profile has zero pair-volume
counters. Destination totals are an independent view. Unknown destination
packets/bytes are separate. Pair inventory exhaustion does not block learning or
repairing IP identities; when one IP slot remains, prefer the destination.
Forwarding and traffic accounting continue regardless of discovery success.

### Snapshot, handoff and terminal generation

Registers use a padded power-of-two bucket stride; snapshots contain a compact
header plus eight record words per bucket. Modified headers/keys/classes are
mirrored into counters using wrapping `new - old` additions. All cells serialize,
including stale payloads; invalidating a bucket does not shrink a timer input.
The packet pipeline executes synchronously, so snapshots see complete updates.

Initialize the reserved generation entry to `1 << 3`. Each 100 ms callback
validates the complete snapshot, learns newly appended records, installs or
repairs stable identities, and requests the next generation. Invalid snapshots
must not partially learn or advance the generation. Per-bucket consumption
cursors prevent repeated processing of unchanged records. No controller action
writes registers directly.

A register/counter watermark records the largest generation observed by an
eligible unknown packet. Missing generation controls pause insertion; delayed
older controls cannot reuse an earlier epoch. Identity-install loss permits
rediscovery when traffic arrives in a later generation. Identical callback
timestamps retry cached controls; newer callbacks within one nominal bin may
learn without duplicating measurement reports; older callbacks do nothing.

A 40 s run needs about 400 advances, so logical generations are **u16**, not u8.
The 255→256 transition must not revive stale entries. At 65535, checked arithmetic
freezes advancement and exposes `generation_exhausted`; never wrap to zero or
reuse generation 1. Forwarding, counting, installed lookups and consumption of
retained records continue. A fresh instance is needed to restart exhausted discovery.

Discovery is best effort. A packet inserted between a snapshot and its generation
update may be invalidated before observation. Full buckets can lose one-off
identities. Repeated traffic gets later opportunities, not a completeness promise.
Final polling consumes retained records even if no further packet arrives.

## Fine histories and selection

[Fine-series format](../../../examples/our_logger/FINE_SERIES_FORMAT.md) defines
exact layouts. Selection uses exact counter deltas before quantization. The
existing `bursts::{encode_count, lower, range}` codec uses eight steps per doubling:
zero is exact zero, 1–254 are integer ranges, and 255 is an overflow lower bound.
Bins **do not saturate at 255 packets**. No exact per-bin byte series or mean-size
reconstruction is implemented.

Each history has validity bits separate from count codes. Missing snapshots,
resets or gaps invalidate affected deltas; recovery establishes a new baseline.
Nominal 100 ms labels are accompanied by measured per-switch sampling-offset
bounds. They do not imply perfectly simultaneous grid-aligned observations.

### Fortnite-like UDP histories

Qualify an app port after **nine consecutive covered quiet 100 ms bins** between
two covered ten-bin windows, each containing at least 20 exact UDP packets.
Check every 100 ms. Activity windows may contain quiet padding, but cannot use
unobserved future bins. A steady sender, permanent stop, never-active source or
missing interval is not a qualifying pause. This replaces the aligned-whole-
quiet-second rule that missed phase-shifted pauses.

Selection is sticky, capped at 12 app ports per switch with deterministic port
order for simultaneous qualification. Keep the deterministic 200-bin sample
described above and send it in round-robin chunks of at most 20 bins.
The current controller drains at most 480 history bytes per call alongside other
telemetry. Late selection can leave undelivered backlog; final flags explicitly
report truncation/incompleteness. An app-port series aggregates its source hosts.

### Camera IP histories

Freeze reserved camera identities at **0.5 s**, then append general candidates
at **13 s** for the common **[15 s,25 s)** window:

- Reserve an existing slot for **S6 p101 (Cam-B)** and one for **S6 p102 (Cam-A)**.
  Each proposes its smallest learned source IP with TCP-data evidence during
  ticks 1–5. These attachments bypass steady-traffic qualification and score
  ranking. ACK-only evidence does not qualify an IP.
- Fill at most six general slots using qualifying app attachments: ten consecutive
  nonzero TCP-data seconds, mean at least 20 packets/s, population standard
  deviation strictly below 30% of mean. Rank by exact aggregate score with IP
  tie-breaking, excluding already reserved IPs. A port score is not necessarily
  the selected individual IP's rate.
- Log the resolved/missing reservation map. Missing reservations stay empty;
  they are not silently reassigned. A duplicate IP consumes one native entry.
  Later discovery cannot repoint a frozen selection. No target IP is hardcoded.
  The reserved prefix also receives **[1,6)** emission/host-offer histories;
  general candidates receive only the existing main window.

At both observation ends, track the selected **source IP**. Emission means
source-host ingress; receiver-side means a packet with that source IP offered
to a destination-host queue. These histories count all data protocols for the
selected IP, excluding ACKs. Receiver peers may share a physical port, so source
IP identity remains necessary there. Link-level drops provide context, not an
allocation of losses to individual cameras.

Each side's first positive counter establishes a baseline; until then its
installation/observation is unknown. Subsequent adjacent samples may establish
covered zero deltas. Install camera table entries once for the immutable
selection. Rebroadcasting selection does not repair a lost install: naive
install-only retries append duplicate entries in this simulator. Missing sides
remain explicit. The optional paired-link history representation is supported by
the codec but is not the integrated run3 camera representation.

## Sequence, transport-port and TTL observations

### Repeated sequence numbers

Use one full-width highest-sequence register per physical local app ingress
port. A multi-host/multi-destination app shares that state; do not split it by
IP pair. Exclude ACKs, logger reports and keepalives. Skip sequence zero because
the exposed value also represents absence. Initialize on the first eligible
nonzero value; count equality and values below the highest; update on a new high.
Discovery generations never reset this state.

Equal-to-highest and below-highest are observations, not definitive duplicate,
echo, retransmission or loss classifications. A reset can look below-highest;
a below-highest value need not have been seen before. The current key is **port
alone**, not `(port, protocol)` or flow ID. Independent streams sharing a port
can therefore mix. The user explicitly left that behavior unchanged after the
review; it remains an interpretation limitation, not an implemented protocol split.

### Nonzero transport ports

Choose the approved cheaper counter alternative, not port-value sets. Count a
packet once if `SrcPort != 0 OR DstPort != 0`, per switch/physical interface and
input/output direction, accumulated over the run. This detects nonzero ports
without recovering their values. Observe data and ACKs; exclude internal traffic.
Physical port zero is valid. Output uses the harness-selected egress interface
when present and means a queue offer. Report final covered zeros and actual cutoffs.

### High arrival TTLs

Count arrival TTL **>64** and **>66** independently at every physical input
interface, accumulated over the run. Because the harness decrements before
TinyVM, compare VM-visible TTL **>=64** and **>=66**. Arrival 64 increments
neither; 65/66 increment only the first; 67–255 increment both. This is arrival
at this switch, not reconstruction of original sender TTL across hops.

Current tag-51 subtype **13** identifies these semantics. Legacy subtype **3**
retains its old post-decrement interpretation when reading saved logs. Covered
zeros and final cutoffs are explicit; cumulative retries replace earlier totals.

## Network reports, log encoding and the end of the run

### Transport and scheduling

Switch reports carry full IPv4 addresses. Queue report production on absolute
2 s slots with offset `(switch_id % 20) * 100 ms`; delayed callbacks must not
miss a modulo equality and stall reporting. Send at most one local bundle per
callback, carrying remaining queued records forward. Flood over switch ports
with origin/sequence deduplication. When known, inject the direct collector
neighbor's copy first. Preserve customer forwarding and bound serialized actions.

The transport revision adds a local export scheduler (`run3_export.rs`) using
`InitInput.observe.export_bytes_per_s` and `export_burst_bytes`. Its token bucket
matches the published byte accounting, including the 40-byte injected-packet
header and every payload copy, and starts full. **Every InjectPacket action**
passes through one FIFO: direct and alternate flood copies are retained, and a
copy that cannot yet spend tokens stays queued. Non-injection actions execute
immediately. The queue drains on each punt callback and each 100 ms timer,
subject to tokens and the 4,096-byte serialized callback limit. This adds no
native counters, tables or pipeline stages.

The queue is bounded to **4,096 packets and 1 MiB of accounted entry/payload
memory**. Rejected copies are counted explicitly. Status flag **mask 8 (bit 3)**
indicates export-queue rejection; the tenth Status field accumulates log-record
skips plus local export-copy rejections. These are different event types sharing
a skip count, not packet-loss volume or unique missing reports. FIFO retention
prevents discarding alternate paths solely because tokens ran out; it cannot
guarantee delivery before the deadline or recover packets already lost downstream.

This change follows an actual unpaced identity-pressure replay with **65 export
budget drops**, a missing **22–24 s Sync** span and **30 destination summaries
whose latest received cutoff was 16 s**. The corrected unpaced 2× baseline and
heavy cases passed, both late-flood controls retained all 32 pairs, and selection
pressure passed with a **63,540 B** log. Those results belong to the unpaced
artifact. The final paced artifact passes all nine cases below, including
identity pressure with no export-budget diagnostics or missing coverage. The
earlier freeze-fuel, Sync-class and export failures remain in the artifact record;
the delayed-control negative test records degraded coverage; untested traffic
extremes are not claimed complete.

A beacon-parent tree was tested and rejected: a fast reverse-direction beacon
can select an unusable forward report queue. Flooding remains best effort.
There are no delivery acknowledgments; successful injection or an empty source
queue does not prove receipt. Final destination chunks are sent once. Additional
final retries were removed because they crowded the drain; identical final
chunks received repeatedly are suppressed only after a successful log write.

Normal final measurement is near 39 s, with its actual callback offset recorded.
If missed, the first valid snapshot through 39.5 s may supply a later final
cutoff; never relabel it as 39.0 s. History finalization survives a skipped
39.7 s callback. The unobserved tail before 40 s and any undrained history are
explicit. LATENCY uses its existing final flush.

### Shared output dictionary and wire layouts

The logging switch uses a **2,048-entry ID-only dictionary** across all
IP-bearing run3 rows and both camera windows. Network records retain full IPs;
TinyVM remains at 350 live IP counters per switch. IDs are immutable and assigned
on successful log writes, source before destination in pairs.

Pairs pack `class:2 | source ID:11 | destination ID:11` into three little-endian
bytes. Other IP fields use u16 IDs. There are no endpoint modes or in-row literals.
A newly seen IP is defined once as `[IPv4:u32le]` (4 B); its ID is the next
dictionary index. When needed,
`[tag57, definition_count:u16le, definitions...]` precedes the first referencing
record in the same atomic LogWrite. Known-ID writes have no definition header.
At 2,048 IDs, new-address records are explicitly rejected with a subtype19
collector marker; existing IDs remain usable and no ID is aliased or recycled.
Definitions and rejected writes cannot create phantom IDs. Preview operates on
the committed map plus only per-record additions; it does not clone the full map.

- **Tag 51:** full-IP run3 records; header
  `[51, subtype:u8, switch:u8, tick:u16le, offset_ns:canonical ULEB64, row_count:u8]`.
  Cutoff is `tick * 100,000,000 + offset_ns`, with offset below 100 ms.
- **Tag 50:** full-IP fine histories and coverage records; logarithmic count
  codes plus validity masks. At most 20 bins per UDP record, 100 per camera side.
- **Tags 52/53:** read-only compatibility for historical mode-based logs.
- **Tag 54:** read-only historical definitions with explicit u16 IDs.
- **Tag 57:** nonempty implicit-ID definition frame followed by one tag55/56 record.
- **Tag 55:** ID-only run3 subtypes 0, 1, 6, 7, 10 and 14.
- **Tag 56:** ID-only camera subtypes 4/5/6, including the early reference.
- **Tag 51/subtype 19:** dictionary-exhaustion marker, row_count=1, limit:ULEB64.
- **Tag 50/subtype 6:** full-IP early camera window with explicit start, flags
  and two validity/count arrays; reserved references are 50 bins at tick 10.
- **Tag 50/subtype 7:** attachment class chunks, explicit direction/class/start,
  exact u64 covered total and RLE/packed bins (maximum 20).
- **Tag 51/subtype 15:** `port:u16, ingress_ACK_packets:ULEB64, host_offer_ACK_packets:ULEB64`.
- **Tag 51/subtype 16:** physical-port manifest rows `port:u16`.
- **Tag 51/subtype 17:** reset rows `source_subtype:u8, identity:u32, reset_tick:u16`.
- **Tag 51/subtype 18:** one row of four ULEB64 values: freeze tick, total
  identities, written identities, pending identities (including unprepared rows).
- **Tag 51/subtype 11:** actual pair bytes, logged rows and omitted rows.
  Subtypes 5/8/9 and history End records expose identity, selection, time and
  production coverage. Production End does not acknowledge network delivery.

Exact integer fields use canonical lossless encoding. All IP identities must
reconstruct exactly. Invalid/missing references are decode errors, never guessed
IPs. Decode the ordered log with its dictionary prefix, not isolated LogWrite
chunks. Full layouts and backwards compatibility are documented in
[RUN3.md](../../../examples/our_logger/RUN3.md),
[RUN3_DICTIONARY.md](../../../examples/our_logger/RUN3_DICTIONARY.md) and
[FINE_SERIES_FORMAT.md](../../../examples/our_logger/FINE_SERIES_FORMAT.md).

### Allocation and explicit omissions

Charge pair inventory against **4,096 encoded bytes**, including its headers and
definitions. This quota does not stop native discovery or destination counters.
Ordinary new records and fine histories preserve **16 KiB** for the frozen
summary. The summary drain may use that reserve while leaving **2 KiB**. Small coverage/selection records have priority. Log skipped/omitted rows
explicitly. The reserves are a policy, not a proof that every required final
record or LATENCY record will arrive and fit under stress.

## Measured capacity and evidence

| Measurement | Current result |
|---|---|
| Native stages | 8; instruction counts **64, 61, 62, 64, 59, 64, 63, 64** |
| Native memory rule | One memory resource per stage |
| Counter/register allocation | 1,050 counter cells; 145 register cells |
| Exact tables | Table 7 capacity 1,024; table 8 holds 8 camera IPs |
| Setup serialization | 1,834 B |
| Stressed timer input | **3,985 / 4,096 B** |
| Historical pre-revision combined callback outputs | Collector **3,978 B**; four-port sender **3,937 B**; S6 fixture **3,334 B** |
| Historical camera competition replay | 771 pair rows / **4,086 B**; full log **48,336 B** |
| Historical heavy mixed replay | 775 pair rows / **4,088 B**; full log **53,407 B** |

The timer envelope uses full-width keys, maximum u16 generation, 350 populated
destination rows, packet counters below `2^21`, bytes below `2^28`, and stressed
20-port drops. These are measured workload assumptions, not bounds on arbitrary
counter growth. All 16 discovery buckets would exceed the combined input limit.
See [RUN3_RESOURCES.md](../../../examples/our_logger/RUN3_RESOURCES.md).

Old truth logs fully decode to 64,509 B (run1) and 50,490 B (run2). Their recorded
exact-IP maxima were S7 **248/290** and S2 **221/230**; network-wide distinct unions
were **368/399**. These are lower bounds because old discovery/logging omitted
identities, not guarantees about hidden traffic. See
[capacity evidence and reproducible script](../../../examples/our_logger/RUN3_IP_CAPACITY.md).

The independent pair-count investigation found **535/596 directed IP pairs** in
old truth runs 1/2, including **50/46 startup self-pairs**. No duplicate or
cross-switch replicated pair rows were observed. Old PAIRS lacks class and ACK
coverage, so this is not a count of all new pair/class identities. The 771/775-row
model capacity exceeds those recorded totals but does not prove complete truth
coverage. See [pair capacity and provenance](../../../examples/our_logger/RUN3_PAIR_CAPACITY.md).

## Validation status and remaining work

Prior mode-based paced WASM SHA256: `4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`. A rebuild matched the hash.

| Case | Load | Fully decoded log bytes |
|---|---:|---:|
| Baseline | 2× | 40,285 |
| Heavy mixed | 2× | 44,817 |
| Camera pinned competition | 2× | 50,775 |
| Identity pressure | 1× | 49,415 |
| Selection pressure | 1× | 63,542 |
| Late flood | 1× | 40,475 |
| Late flood with echo | 1× | 40,859 |
| Camera address permutation | 1× | 43,943 |
| Distributed dictionary pressure | 1× | 44,653 |

All nine actual-WASM audits report simulator exit 0, complete trace/log decode,
empty diagnostics, no integrity/numerical errors, no missing required coverage
and no missing challenge conditions. Both late-flood cases retain **32/32**
associations; equal-sequence observations are 0 and 34,999 respectively, without
an echo-classification threshold. The paced identity-pressure run repairs the
previous Sync/destination coverage gaps. These are public model validations,
not hidden-truth or egg-claim proof. Delayed-control testing is complete with explicit degraded coverage.

See the [implemented audit manifest](../../../worlds/run3-validation/results/2026-11-07-implemented.json)
and [artifact/test record](../../../examples/our_logger/TEST_RUNS.md).

### Completed boundary checks

The same frozen artifact passes the 1× camera-address permutation case at
**43,943 B** and distributed dictionary pressure at **44,653 B**. The latter
retains **737 exact logged IPs** with a per-switch observed maximum of **273**,
exercising exact literal fallback beyond the 512-entry output dictionary without
changing the 350-IP native allocation.

The **250 ms delayed-control negative test was performed** and is **incomplete**,
not a release pass. Its 19,156-byte log fully decodes; simulator exit is 0,
diagnostics are empty and received values have no numerical errors. Its actual
freeze is tick 387; SummaryEnd at tick 399 reports **1,002 identities total,
640 written and 362 pending**. The audit records 715 stale destination coverage
entries, 56 missing interfaces, eight missing status switches, all sixteen Sync
channels invalid under stale sampling, and absent LATENCY. These are explicit
limits when control delay exceeds the 100 ms observation cadence. No duplicate
camera-install retry or revised sampling design is introduced to hide them.
The **4,000 B/s export, 2,000 B burst, two-packet queue** negative test is also
complete and **incomplete in coverage**. Its **38,602-byte** log fully decodes,
with simulator exit 0 and no diagnostic, numerical or integrity errors.
SummaryEnd reports **998 total identities, 998 written, zero pending**, with
freeze tick **385** and drain tick **392**. Nevertheless, the audit finds
41 stale basic rows, 94 stale interface rows, 38 stale destination rows,
108 stale ACK rows, missing HistoryEnd records for all 14 switches, and three
camera observation sides without valid bins. An empty collector cache proves
that received summaries were drained; it does not prove complete report receipt.
This is a documented lower-bandwidth limit, not a release pass.

The final matrix is complete: **11 cases executed, nine complete passes and two
negative cases with explicit incomplete coverage**. No validation run remains
pending; stronger recovery under these degraded conditions is outside the
implemented scope.

### Historical failure and correction record

For evidence supporting the remaining choices (ACK coverage, echo interpretation,
Fortnite/camera duration and late-pair admission), see the
[decision memo and measured controls](../../../worlds/run3-validation/DECISIONS.md).
The implemented choices above supersede the memo recommendations. Sequence
observations remain raw numbers; there is no pending echo-threshold decision.

The historical pre-revision tested WASM SHA256 is
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
A final rebuild matched that historical artifact. Its suites: **152 run3 library**, **12 printer**,
and **45 independent Python** tests pass. The last legacy library check passed **146 tests**; it was
not rerun for the latest test-only additions.
These overlapping suite counts are not a count of distinct new tests.

That historical camera-competition replay passes all required coverage and numerical
checks. Heavy mixed traffic has no numerical mismatch or execution failure,
but S2 delivered **101/221 final destination rows**. It remains incomplete.
Three new replays expose additional limits: both 15 s, 32-source UDP flood
controls save **0/32 late pairs**, despite complete normal counter/history
coverage. The echo control observes 34,999 equal sequence numbers. Distributed
pressure logs **737 exact IPs** with a per-switch observed maximum of **273**, but
misses final S1 coverage and records only **21/221 final S2 destinations**.
All three have zero numerical errors; all remain incomplete. See
[expanded challenge audits](../../../worlds/run3-validation/results/2026-11-07-expanded-challenges.json).

The initial 13-case checkpoint had five complete and eight incomplete cases.
Focused TTL and IP-permuted camera replays passed on their documented earlier
binaries; the entire historical matrix has not been rerun on the current one.

Tests cover real TinyVM forwarding/accounting, table-hit bypass, collision/full
buckets, missing and delayed controls, snapshot gaps, generation rollover and
exhaustion, malformed snapshots, multi-IP sequences, TTL harness semantics,
port-zero/unknown-port controls, phase-shifted UDP selection and near misses,
logarithmic overflow, both camera directions under competing candidates, late
history truncation, actual serialized callbacks, dictionary saturation and
transactional writes. Replays use public models based on runs 1/2; none of this
is hidden truth-3 or egg-claim evidence.

Completed integration:

- [x] Merge the two designs and integrate generation-based discovery without punts.
- [x] Measure the replacement profile; prioritize destinations and basic traffic.
- [x] Implement repeats, nonzero-port counters and corrected arrival-TTL totals.
- [x] Implement bounded histories, phase-independent pause selection and pinned cameras.
- [x] Define network/log formats, 2,048-IP output dictionary and 4 KiB pair allowance.
- [x] Implement pacing, explicit final cutoffs, coverage markers and independent audits.
- [x] Record each tested artifact and keep legacy decoding/build tests passing.

Completed revisions and validation:

- [x] Implement Sync at S1 p101/p102, both directions/four classes, exact
  covered totals, RLE/packed chunks and independent numeric/coverage audits.
- [x] Implement general ACK totals, 20-second Fortnite samples, early reserved
  camera references and protected late-UDP pair admission.
- [x] Implement periodic refreshes, source-cutoff replacement, constant-time
  freeze and incremental summary preparation/drain with identity accounting.
- [x] **Combined normal/pressure validation:** nine cases pass on the exact
  paced artifact, including baseline/heavy, camera reference, identity/selection
  pressure and both 32-source late floods.
- [x] **Tested global log pressure:** identity and selection fixtures pass; the
  largest tested log is 63,542 / 65,535 B. This is not an arbitrary-maxima bound.
- [x] **Lost/delayed control coverage:** test missing-side semantics and record
  explicit degraded coverage. Stronger camera-install recovery is outside the
  approved implementation; no duplicate install-only retry is introduced.
- [x] **Tested late-pair coverage:** both 32-source controls retain all 32 pairs
  on the paced artifact. The protected allocation remains finite and does not
  guarantee complete discovery or unlimited competing late-flow inventory.
- [x] **Delayed-control negative validation:** assessed 250 ms control delay
  on the frozen artifact; received values remain correct while timing/summary/
  Sync coverage is explicitly incomplete. This is a tested limit, not a pass.
- [x] **Restricted-export boundary:** assess 4,000 B/s export with a 2,000 B
  burst and two-packet queues. Coverage is explicitly incomplete despite an
  empty summary cache. No hidden truth run or claim is implied by this matrix.

Per-port sequence mixing, one sampled IP per camera attachment, coarse 4/8 s
volume cadence, discovery snapshot gaps and the unobserved tail are documented
limitations. They must not be presented as resolved or as automatically approved
new features. The rejected 500-IP-per-switch/timer-redesign idea is not pending.

Reproduce via `make run3-unit`, `make logger-run3`, and
`make run3-validation RUN3_CASES="camera-pinned-competition heavy-mixed"`.
The replay command exits nonzero for incomplete required coverage as well as
numerical failures. [TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) and
[the validation matrix](../../../worlds/run3-validation/README.md) remain the
artifact-specific evidence record.
