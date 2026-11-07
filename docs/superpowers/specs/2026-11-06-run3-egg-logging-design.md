# Run 3 egg logging: current design

Reconciled on **2026-11-07** against implementation **`e38d4d1`** on `p3-main`.
The approved revisions below (periodic summaries, Sync, directional ACKs, shorter
Fortnite histories, camera reference and late-pair reservation) remain
**pending implementation**; the current-code tables and measured results still
describe the tested build.
This is the current combined design for `examples/our_logger`, incorporating
Arnav's original proposal, timer-based bucket-generation discovery, subsequent
user decisions, and measured implementation changes. The original proposal is
preserved in Git at `f2dc6e5`; it is not an additional set of active requirements.

**Status: implemented and testing; not ready for the hidden truth run.** The
latest camera replay has complete required coverage. Heavy mixed traffic still
loses S2 final destination reports. A fitting timer, a fully decodable log and
correct received values do not establish complete recording coverage.

The [change record](2026-11-07-run3-implementation-changes.md) logs the decisions,
implementation commits, corrections, rejected approaches and outstanding work.
[TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) preserves individual
artifact hashes and results; tests from older binaries are identified separately.

## Goals and scope

1. Record **destination-IP packet/byte totals** for all learned destinations,
   with exact destination identities and explicit unknown volume. Retain a
   bounded general directed pair/class inventory. There is no special UDP-only
   sender detector, assumed flood destination, or dedicated pair-volume series.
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
8. **Pending revision:** capture ten seconds of the two Sync attachments at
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
no separate returned-ACK series or route-per-tick series; basic/destination counts
include ACKs and other eligible traffic, while fine histories and sequence
observations count data packets. The approved Sync revision below adds a bounded
class-separated capture for those attachments. The additional approved revision
below restores general ACK packet totals in both attachment directions; neither
revision is yet in the tested build. Internal logger reports and keepalives
are excluded.

## Approved recording choices (2026-11-07; pending implementation)

These choices supersede the corresponding current-code behavior described below.
They do not change the reported resource measurements or claim test completion.

- **General ACK counts:** exact cumulative ACK packet counts at every local app
  attachment, separately for app-to-switch ingress and switch-to-app queue offers.
  Preserve switch, physical port, direction, source cutoff and coverage. Refresh
  every four seconds under the periodic-summary scheme; never merge directions.
  Exclude internal reports and keepalives. These are attachment totals, not
  per-IP ACK attribution or proof of host delivery. Sync additionally retains its
  already approved class-separated 100 ms capture.
- **Fortnite:** retain **20 seconds at 100 ms** per selected attachment, rather
  than the current up-to-39-second series. Keep the existing pause qualification,
  retrospective coverage and count codec. Place the contiguous sample around
  the first qualifying pause with a pre-pause baseline and recovery; record its
  actual start and any missing/truncated bins. Do not require 20 future seconds
  after a late selection. The exact deterministic placement must be documented
  and tested, including late qualification. At current chunk sizes, 200 bins use
  about **320 B versus 629 B for 390 bins**, before outer envelopes.
- **Camera reference:** add **[1,6) seconds** for the two reserved camera IPs,
  retaining **[15,25)** and both observation directions. Compare the reference
  with **[20,25)** to test the observed 19-second recurrence. This adds 200 count
  codes before validity/header overhead. Early IP binding or actual retrospective
  instrumentation is required: the current 13-second install cannot reconstruct
  the reference. Preserve explicit unresolved identities/missing sides. General
  camera candidates do not receive this additional reference allocation.
- **Late flood associations:** reserve **512 encoded bytes inside the existing
  4,096-byte pair allowance**, leaving at most 3,584 B for the unrestricted pool.
  Early traffic must not consume the reserve. Use it for a bounded sample of
  newly discovered late UDP associations, without a fixed destination IP. Count
  headers and dictionary literals against the allowance, preserve omission counts,
  and test competing origins as well as the 32-source flood. The implementation
  must specify the late-discovery cutoff and admission ordering; report arrival
  time alone must not turn an old delayed batch into a new flow. This reserves
  logging space, not guaranteed discovery or unlimited fan-in coverage.
- **Ports/TTL:** retain the existing nonzero-port packet counts and high-arrival-
  TTL thresholds, with periodic refreshes as approved above. No port-value set or
  full TTL histogram is added.
- **Echo interpretation:** retain equal-to-highest and below-highest separately.
  The user will choose a threshold after reviewing the measured four-second
  options in the [decision memo](../../../worlds/run3-validation/DECISIONS.md#echo-threshold-options).
  No numerical echo threshold is approved by this update. Preserve raw counts
  regardless of the eventual interpretation threshold.

Budget and validation: two ACK counters for each of 16 attachment slots add 32
counters. The existing serializer probe measures 3,937 B for that hypothetical
addition, or 3,985 B with 16 more Sync counters. This is not proof of pipeline,
output, fuel or total-log fit. Re-measure the combined implementation and test
ACK direction/class boundaries, 20-second sample placement, early camera binding,
late-pair competition and collector loss/reordering before release.

## Limits, identity scopes and cadence

| Resource | Current allocation or behavior |
|---|---|
| Shared IP identities per switch | **350**, used for exact lookup and destination counters |
| Directed pair/class identities per switch | **512**, inventory only; zero dedicated pair-volume counters |
| Pending discovery buffer | **8 buckets × 4 ways = 32 records**, bounded per bucket |
| Collector output IP dictionary | **512 distinct IPs across the entire log**; exact literal fallback afterward |
| Pair inventory log allowance | **4,096 actual encoded bytes**, including headers and inline literals |
| Fine UDP selection | At most **12 app ports per switch** |
| Camera selection | At most **8 distinct source IPs globally**: two reserved attachments plus six general slots |
| App/interface allocation | 16 app ports (100–115), up to 20 interfaces including switch ports 0–3 |
| Measurement sampling | 100 ms, unchanged; all declared counter cells enter each timer snapshot |
| Basic app-port reporting | Exact cumulative totals every **4 s**, plus final snapshot |
| Destination reporting | Exact cumulative tracked contributions every **8 s**, plus final snapshot |
| Repeat observations | Nonzero cumulative rows each **1 s**, all app ports at final cutoff |
| Interface/nonzero-port/TTL reporting | Final cumulative totals, including covered zeros |
| Report batching | Staggered **2 s** starts; at most one queued bundle per callback |
| Normal measurement end | **39 s**, then drain before the 40 s run ends |
| Total team log | **65,535 B** |

The user clarified that “500-ish IPs” means the shared **output dictionary**, not
500 counters on every switch. No 500-IP native allocation or alternating timer
sampling was implemented. At the stated counter envelope, 500 native identities
would need approximately 4,891 timer-input bytes; the current 350 fit in 3,841.

Cumulative rows replace earlier readings. Differences require two available
readings; missing reports are not zeros. Destination totals begin at effective
identity installation and never retroactively assign earlier unknown packets.
A source switch's destination totals are locally originating offered traffic,
not an end-host delivery count or a sum over every transit hop.

## Approved revision: periodic summaries and a 38.5 s collector freeze

**Pending implementation.** The user accepts losing the last second or two of
traffic. The goal is to avoid losing whole-run measurements merely because a
final remote report disappears, not to guarantee an exact 39 s snapshot from
every switch. This section supersedes the final-only summary policy as the
implementation target; the cadence table above documents the existing code.

### Periodic source reports

- Send cumulative basic/interface/status summaries every **4 s**, including
  nonzero transport-port and high-TTL counts that are currently final-only.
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
when an output cannot be emitted. The exact reserve and per-callback budget
must be measured; this design does not assume that 1.5 s is automatically enough.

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

## Approved revision: ten-second Sync burst capture

**Pending implementation.** Capture a burst or two from each of the two Sync
source attachments, with **100 bins of 100 ms** and their returned traffic.
Use **[18 s,28 s)** as the initial test window: it includes quiet lead-in and
at least two complete bursts under the observed approximately 20/24 s timing.
A third burst may start near the boundary and must be labeled partial. This
window is an observed-timing assumption, not a guarantee for shifted workloads.

### Identity, directions and classes

- Select the two Sync source attachments explicitly for this bounded capture.
  Verify their switch/port bindings against the recorded topology before
  implementation; learn and log the associated source IPs rather than hardcoding
  customer prefixes. Selection must not depend on winning a generic top-K slot.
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
= **1,600 count-code bytes** before validity and headers. At the existing
20-bin record sizing, a conservative reference is approximately **2.5 KiB** for
all sixteen histories before extra class/direction metadata, exact totals and
network envelopes. RLE should reduce quiet spans, but reserve space for the
packed fallback. The final format and measured combined budget are still to be
established; no new wire tags are assigned by this documentation update.

Separating ACK and protocol counts requires additional TinyVM instrumentation;
existing aggregate counters cannot supply those counts retrospectively. Measure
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
order for simultaneous qualification. Keep retrospective history from the start
of observed measurement and send it in round-robin chunks of at most 20 bins.
The current controller drains at most 480 history bytes per call alongside other
telemetry. Late selection can leave undelivered backlog; final flags explicitly
report truncation/incompleteness. An app-port series aggregates its source hosts.

### Camera IP histories

At 13 s, freeze the global sample for **[15 s,25 s)**:

- Reserve an existing slot for **S6 p101 (Cam-B)** and one for **S6 p102 (Cam-A)**.
  Each proposes its smallest learned source IP with TCP-data evidence during
  seconds 10–12. These attachments bypass steady-traffic qualification and score
  ranking. ACK-only evidence does not qualify an IP.
- Fill at most six general slots using qualifying app attachments: ten consecutive
  nonzero TCP-data seconds, mean at least 20 packets/s, population standard
  deviation strictly below 30% of mean. Rank by exact aggregate score with IP
  tie-breaking, excluding already reserved IPs. A port score is not necessarily
  the selected individual IP's rate.
- Log the resolved/missing reservation map. Missing reservations stay empty;
  they are not silently reassigned. A duplicate IP consumes one native entry.
  Later discovery cannot repoint a frozen selection. No target IP is hardcoded.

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

The logging switch applies one **512-entry exact-IP dictionary** across
IP-bearing run3 pair, destination, source-port, selection/reservation and camera
history records. This is independent of each switch's 350 native identities.
IDs are assigned in first-written order (source before destination within pairs),
never evicted, and never created by a refused write. Ordinary supported full-IP
records also seed the dictionary. Saturation falls back to exact literals;
512 is a compression capacity, not a limit on distinguishable logged IPs.

| Two-bit endpoint mode | Bytes after mode | Meaning |
|---|---:|---|
| 0 | 1 | Exact-IP ID 0–255 |
| 1 | 2 | Exact-IP ID 256–511 |
| 2 | 2 | Existing customer ID plus host suffix (/24, or /32 with zero suffix) |
| 3 | 4 | Full IPv4 |

Pairs pack class in bits 0–1, source mode in 2–3, destination mode in 4–5,
with bits 6–7 reserved zero. Other supported address fields use a mode byte.
Common repeated pair rows cost 3–5 bytes before shared headers. First definitions
and raw fallback cost more. The encoder uses packed records only when shorter.
Preview uses the committed dictionary by reference plus per-record proposed IDs;
cloning the entire map per attempt caused WASM fuel failures and was replaced.

- **Tag 51:** full-IP run3 records; header
  `[51, subtype:u8, switch:u8, tick:u16le, offset_ns:canonical ULEB64, row_count:u8]`.
  Cutoff is `tick * 100,000,000 + offset_ns`, with offset below 100 ms.
- **Tag 50:** full-IP fine histories and coverage records; logarithmic count
  codes plus validity masks. At most 20 bins per UDP record, 100 per camera side.
- **Tag 52:** dictionary-compressed run3 subtypes 0, 1, 6, 7, 10 and 14.
- **Tag 53:** dictionary-compressed camera history subtypes 4/5.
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
literals. This quota does not stop native discovery or destination counters.
Ordinary new records preserve 10 KiB of remaining log space; fine histories
preserve 12 KiB; final cumulative snapshots may use that reserve while leaving
2 KiB. Small coverage/selection records have priority. Log skipped/omitted rows
explicitly. The reserves are a policy, not a proof that every required final
record or LATENCY record will arrive and fit under stress.

## Measured capacity and evidence

| Measurement | Current result |
|---|---|
| Native stages | 8; instruction counts **53, 62, 61, 47, 59, 55, 55, 64** |
| Native memory rule | One memory resource per stage |
| Counter/register allocation | 1,002 counter cells; 145 register cells |
| Exact tables | Table 7 capacity 1,024; table 8 holds 8 camera IPs |
| Setup serialization | 1,669 B |
| Stressed timer input | **3,841 / 4,096 B** |
| Measured combined callback outputs | Collector **3,978 B**; four-port sender **3,937 B**; S6 fixture **3,334 B** |
| Camera competition replay | 771 pair rows / **4,086 B**; full log **48,336 B** |
| Heavy mixed replay | 775 pair rows / **4,088 B**; full log **53,407 B** |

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

For evidence supporting the remaining choices (ACK coverage, echo interpretation,
Fortnite/camera duration and late-pair admission), see the
[decision memo and measured controls](../../../worlds/run3-validation/DECISIONS.md).
The approved choices above supersede the memo recommendations where noted;
other recommendations, including a numerical echo threshold, remain unapproved.

The tested current WASM SHA256 is
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
A final rebuild matched it. Current suites: **152 run3 library**, **12 printer**,
and **45 independent Python** tests pass. The last legacy library check passed **146 tests**; it was
not rerun for the latest test-only additions.
These overlapping suite counts are not a count of distinct new tests.

The current camera-competition replay passes all required coverage and numerical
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
- [x] Define network/log formats, 512-IP output dictionary and 4 KiB pair allowance.
- [x] Implement pacing, explicit final cutoffs, coverage markers and independent audits.
- [x] Record each tested artifact and keep legacy decoding/build tests passing.

Open work, not silently marked complete:

- [ ] **Sync burst/ACK capture:** implement the bounded ten-second, 100 ms,
  two-direction class-separated capture above, validate attachment bindings,
  and measure the combined native/wire/log budget. This remains distinct from
  the separately approved general directional ACK counters.
- [ ] **Approved recording choices:** implement directional ACK totals, bounded
  20-second Fortnite histories, the five-second early reserved-camera reference
  and the 512-byte late-UDP pair reservation; validate their combined budget.

- [ ] **Periodic summaries / collector freeze:** implement the approved revision
  above: periodic cumulative refreshes (including unchanged values), collector
  replacement by source cutoff, a **38.5 s** summary freeze and bounded writes
  before 40 s. Preserve time histories. Recover earlier whole-run measurements
  when final updates are lost; exact last-second coverage is no longer required.
  The historical S2 101/221 result remains evidence of the current limitation,
  not a requirement to deliver every final 39 s update.
- [ ] **Global log pressure:** rerun identity/selection-pressure cases with the
  current codec; ensure required final/basic/history coverage and LATENCY fit.
  Compression helps but does not retroactively resolve earlier saturation gaps.
- [ ] **Lost/delayed control coverage:** retain missing-side semantics and assess
  a safe repair if stronger camera-install coverage is required. No duplicate
  install-only retry workaround is approved by the current design.
- [ ] **Late pair coverage:** both new 32-source late-flood controls save zero
  late pairs. 4 KiB also omits 62 received pair rows in the camera
  workload and 133 in heavy-mixed. Implement the approved 512-byte reservation
  and test admission under competing late flows. No completeness guarantee
  or special UDP quota is currently implemented.
- [ ] **Release validation:** run the required combined matrix on the exact final
  WASM, verify both numerical correctness and mandatory receipt, and preserve
  its hash/binary locally before a truth run.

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
