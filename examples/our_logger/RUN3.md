# Run-3 logger implementation

**ID-only format update:** the current source uses 2,048 output IDs, explicit
atomic definitions with implicit sequential IDs (tag57), fixed three-byte pair
rows and two-byte other IP fields. This removes 2 B per definition; existing
tag54 logs retain their original decoding.
There are no endpoint modes or literal fallbacks in new records. Existing
350-IP native counters and full-IP network reports are unchanged. The 4ebd035
replay tables below describe the prior format; see the latest TEST_RUNS entry
for the new artifact's measurements. The prior explicit-ID artifact `860629636989914bcfe996a3e81602f62529c272ce776be83f40785ad4a0d3bd`
passes seven replays (including 2× heavy/camera traffic), with 40,457–63,543 B
logs and no observation-limit/log refusal diagnostics. First-use definitions
reduce baseline pair inventory to 506 rows versus 683 under the unchanged quota;
this is a measured tradeoff, not a silent increase in the allowance.

This is an opt-in replacement profile built from the combined design at
`docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md`. The old default and
claim profiles remain available. Do not use a legacy `switch.wasm` accidentally:

```sh
make logger-run3
make run3-unit
make run3-validation RUN3_CASES="heavy-mixed pause-qualified" RUN3_LOAD=3
```

`RUN3_TARGET` and `RUN3_OUT` can point to a scratch filesystem. Generated worlds,
WASMs, traces and audit JSON are local artifacts, not source files to commit.
**Nine combined paced-build replays pass** on one exact artifact;
Delayed-control testing is complete with explicit degraded coverage.
Controlled worlds approximate observed traffic; they are not hidden truth worlds.
The suite exits nonzero for numerical failure **or missing required coverage**.

## What is recorded

- Every learned destination IP has continuous packet/byte counters, within the
  shared 350-IP identity bound. Exact cumulative snapshots are exported every
  **8 seconds**, plus a final snapshot. These are tracked contributions since
  effective table installation, not retroactively reconstructed all-run totals.
  Unknown destination packets/bytes are separate; pair-cap exhaustion does not
  prevent destination learning. Report gaps are not zero traffic.
- Basic physical app-port source ingress and offered-to-host packets/bytes are
  exact cumulative **4-second** snapshots, plus final totals. Observed source-IP
  to app-port mappings allow attribution without assigning customer names online.
  Multiple IPs can share a port; mappings themselves remain best effort.
- Equal-to-highest/below-highest sequence observations are per app ingress port,
  cumulative, with nonzero rows each second and all ports at the final cutoff.
  They are not definitive echo/retransmission classifications.
- Nonzero transport-port ingress/egress packet counts and arrival TTL >64/>66
  (before this switch decrements TTL) per physical input port refresh every
  **4 seconds**, including unchanged covered zeros. Exact directional ACK
  packet totals also refresh every 4 seconds; ACKs are identified by packet kind.
  Transport-port values are not collected as sets in this allocation.
- Sync attachments **S1 p101/p102** retain **[18,28)** at 100 ms, with separate
  ingress/host-offer directions and mutually exclusive other/TCP/UDP/ACK classes.
  Zero-byte announcements are excluded. Twenty-bin chunks use RLE with packed
  fallback and exact covered-bin totals; all sixteen channels require at most
  **3,440 B** before envelopes. Histories survive the summary freeze.
- Camera selection reserves two of eight slots for **S6 p101 (Cam-B) and p102
  (Cam-A)**. Their source IPs are learned from observed TCP data, bypassing steady
  traffic qualification and score ranking. The remaining six slots rank qualifying
  steady TCP sources by exact traffic score. Reserved identities freeze at
  **0.5 seconds** using S6 reports during ticks 1–5. General slots append at
  13 seconds without reordering the reserved prefix; unresolved reservations
  stay empty. Early selection is rebroadcast through 1 second. Each attachment
  contributes its smallest learned TCP source IP, not every host in a multi-host
  app. These fixed attachments must match the world; IP addresses are not fixed.
  Reserved IPs have **[1,6)** references as well as **[15,25)** histories;
  general candidates only receive the main window. Both windows show
  data emission and receiver-switch queue offers for the same source IP; all data
  protocols from that IP are counted, not just TCP. ACKs are excluded. Source and
  receiver observations can be independently missing. Camera slots are installed
  once, not deleted/reinstalled on retries; a lost install remains missing.
- Fortnite selection detects at least nine consecutive covered quiet 100 ms
  bins, bracketed by covered ten-bin windows with at least 20 exact UDP packets
  each. It checks every 100 ms, catching pauses across second boundaries. Missing
  observations break a qualifying window; stopping without later traffic does
  not qualify. Histories use the existing logarithmic codec, with explicit
  validity and bounded retrospective delivery. Each selected attachment keeps
  a contiguous **200-bin** sample around its first qualified pause, clamped to
  [0,39); late selection uses already observed history. Exact placement and
  explicit baseline/recovery truncation are documented in FINE_SERIES_FORMAT.md.
  An independent exhaustive-window
  oracle verifies this rule, including shifted pauses and the shorter-pause negative control.
- CAPACITY, DROPS, topology/keepalive observations and LATENCY remain. Bulk old
  customer detail, ROUTES, size samples, old burst summaries and LINKS output are
  replaced in this profile. There are no dedicated pair-volume counters.

The controller samples continuously and starts network batches on staggered
2-second slots. It sends at most one bundle per callback, carrying remaining
records forward to subsequent callbacks. Reports flood with sequence deduplication
so a congested direction can be bypassed. A tested beacon-parent tree was removed:
a fast reverse-direction beacon does not establish usable forward report service.
Customer forwarding is unchanged. Delivery remains best effort; complete native
queue drain is not proof that the collector received every report.

The new export pacing layer reads the published byte rate and burst from
`InitInput.observe`. It retains **all InjectPacket copies** in FIFO order and
releases them only when the exact token bucket and callback output budget permit;
non-injection actions execute immediately. This includes alternate flood paths,
not just locally generated report bundles. Draining runs on every punt and
100 ms timer, without additional native counter or stage allocation. Tokens
charge each copy's 40-byte injected header plus payload.

The FIFO is bounded to 4,096 packets and 1 MiB of accounted entry/payload memory.
Rejected copies set Status mask 8 (bit 3); the existing tenth Status field counts
log skips plus local export-copy rejections. That combined count describes skip
events, not an inferred number of lost customer packets. All emitted actions
still respect the 4,096-byte callback limit. Queuing does not guarantee receipt
before the run ends.

The corrected **unpaced** build passed 2× baseline/heavy, retained all 32 late
pairs in both flood controls, and passed selection pressure at 63,540 log bytes.
Its identity-pressure replay nevertheless lost 65 copies to export-budget drops,
leaving Sync 22–24 s and 30 latest destination updates missing (those retained
summaries stopped at 16 s). The final paced build passes identity pressure
without those export/coverage failures, alongside the other six cases below.
The failure footprint remains in TEST_RUNS.md; Delayed-control testing is complete with explicit degraded coverage.

Cumulative summaries refresh before the end, and the collector freezes the
latest **received** view at its first callback at/after **38.5 seconds**. Earlier
row cutoffs remain earlier; a 36 s value is never relabeled 38.5 s. Reordering and
duplicates cannot replace newer cutoffs. Counter decreases produce explicit
reset markers. Basic time-series readings, repeats and fine histories remain.
Final timing bounds still pass through after freeze to cover late history bins.

The freeze is O(1). Each callback prepares at most **128 cached identities**,
groups at most 32 compatible rows and logs at most **2,400 encoded bytes**,
subject to the combined action budget. A failed write advances neither dictionary
state nor summary progress. SummaryEnd exposes total, committed and pending
identity counts, including unprepared rows. The first combined actual-WASM run
failed fuel during a monolithic freeze; incremental preparation removes that
failure in the final nine-case replay. A Sync-class mapping error found by the
independent oracle was also corrected before freezing this artifact. See
TEST_RUNS.md for the separate failed and successful artifacts.

The normal history measurement ends near 39 seconds with its callback offset.
A missed callback can recover through 39.5 seconds; missing coverage is never
relabelled as a normal cutoff. History finalization survives a skipped 39.7 s
callback. The frozen summary and histories may therefore have different cutoffs.

## Verified paced artifact

SHA256: `4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`. The rebuilt artifact matches.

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

The [compact audit manifest](../../worlds/run3-validation/results/2026-11-07-implemented.json)
and [TEST_RUNS.md](TEST_RUNS.md) preserve the evidence. The 350 native-IP limit
per switch and all bounded buffers remain unchanged; tested pressure is not a
proof for arbitrary maxima.

The **250 ms delayed-control** negative test is also completed, with **incomplete
coverage**: 19,156 B fully decoded, exit 0, empty diagnostics and no numerical
errors. Freeze tick 387 and SummaryEnd tick 399 explicitly report 1,002 total
identities, 640 written and 362 pending. The audit records 715 stale destination
coverage entries, 56 missing interfaces, eight missing status switches, all
sixteen Sync channels invalid under stale sampling and absent LATENCY. This is
a tested limit of control delays exceeding the 100 ms cadence, not a normal
release pass. No duplicate camera-install retry is introduced.

Distributed dictionary pressure logs 737 exact IPs using literal fallback beyond
512 IDs; its per-switch maximum is 273, so the 350 native-IP limit remains intact.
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

## Log priority and timestamps

Pair identities remain useful but lower priority: their **global log budget is
4,096 encoded bytes**, including pair headers and inline address definitions. Discovery still learns up to 512 pair/class identities per switch;
`PairCoverage` reports how many rows were logged and omitted. This is an explicit
inventory sample, not a claim of complete pair visibility. Of the allowance,
**512 B** is protected for UDP associations discovered at source tick >=100
(10 s). All rows may use the **3,584 B** unrestricted pool; eligible late rows
may then use the protected pool. Old delayed reports do not become late merely
because of arrival time. Headers/definitions are charged, records split to fit, and
omitted rows stay counted. This reserves output space, not guaranteed discovery.

All IP-bearing run3 reports still carry full IPv4 addresses over the network.
At the logging switch, one **2,048-entry ID-only dictionary** covers pairs,
destinations, mappings, selections and both camera windows. Pairs use three bytes
(class:2 + source ID:11 + destination ID:11); other IP fields use two-byte IDs.
New addresses get one four-byte IP definition with an implicit sequential ID
plus a three-byte tag57 frame header
per introducing write. Definitions and the referencing record commit atomically.
There are no endpoint modes or literal fallbacks. Exhaustion is explicitly
reported; existing IDs remain usable. Historical tag52/53/54 logs remain readable.
The native 350-IP counter allocation and full-IP network reports are unchanged.
See [the exact wire format](RUN3_DICTIONARY.md) and
[truth-run capacity evidence](RUN3_IP_CAPACITY.md).

Ordinary new records and history writes preserve **16 KiB** for frozen
summaries. The summary drain may consume that reserve while leaving **2 KiB**.
Small coverage/selection records have priority. LATENCY uses the existing final
flush. The collector reports skipped record counts. The independent audit checks
actual coverage as well as complete decoding and the 65,535-byte cap.

Exact cumulative record cutoffs are `tick * 100,000,000 + offset_ns`. Histories
use nominal grid labels and per-switch measured sampling-offset bounds. Missing
callbacks invalidate bins. The independent audit derives count envelopes from
those recorded timestamp bounds; it does not apply an arbitrary count tolerance.
If the bounds cannot resolve a selection decision, that ambiguity is reported.

See [RUN3_RESOURCES.md](RUN3_RESOURCES.md) for the real TinyVM/ABI budget and
[FINE_SERIES_FORMAT.md](FINE_SERIES_FORMAT.md) for history details. The exhaustive
requirements/test matrix is in [worlds/run3-validation/README.md](../../worlds/run3-validation/README.md).

## Tag 51: exact cumulative and inventory records

Header: `[51, subtype:u8, switch:u8, tick:u16le, offset_ns:ULEB64, row_count:u8]`.
Offsets must be below 100 ms. ULEB encodings must be canonical and fit u64.
Full IPs are little-endian u32; ports are little-endian u16. Exact totals never
wrap or saturate in the encoding. Each field below marked `v` is ULEB64.

| Subtype | Row | Meaning |
|---|---|---|
| 0 | src:u32, dst:u32, class:u8 | Observed directed pair/class; globally budgeted |
| 1 | dst:u32, packets:v, bytes:v | Tracked destination contribution |
| 2 | port:u16, source_packets:v, source_bytes:v, host_offer_packets:v, host_offer_bytes:v | Basic cumulative traffic |
| 3 | port:u16, nonzero_in:v, nonzero_out:v, ttl_gt64:v, ttl_gt66:v | Legacy post-decrement interface observations; decode only |
| 13 | same fields as subtype3 | Current interface observations: arrival TTL >64/>66, before this switch decrements it |
| 4 | port:u16, equal:v, below:v | Cumulative sequence observations |
| 5 | ten v fields, row_count=1 | Generation, learned IPs, learned pairs, full attempts, untracked pair packets/bytes, unknown destination packets/bytes, flags, collector skipped records |
| 6 | IP:u32, score:v | Network-only camera candidate |
| 7 | IP:u32, score:v | Immutable early reserved prefix; later general rows append; rebroadcast for delivery |
| 14 | port:u16, present:u8, optional IP:u32 | S6 p101/p102 reservations: S6 sends candidate control; collector logs final resolved/missing map once. Presence is 0 or 1. |
| 8 | four v fields, row_count=1 | Candidate/selected/rejected IP counts, collector skipped record count |
| 9 | min_offset_ns:v, max_offset_ns:v; row_count=1 | Measured sample-time bounds; inverted means unavailable |
| 10 | src:u32, port:u16 | Observed source attachment association |
| 11 | bytes:v, logged_rows:v, omitted_rows:v; row_count=1 | Global pair-inventory log coverage |
| 15 | port:u16, ingress_ACK_packets:v, host_offer_ACK_packets:v | Exact directional ACK totals |
| 16 | port:u16 | Source physical-port manifest; covered expected attachment/interface identities |
| 17 | source_subtype:u8, identity:u32, reset_tick:u16 | Observed counter decrease for that cached identity; separate lifetimes are not added |
| 19 | limit:v; row_count=1 | Collector dictionary exhausted; new-address records omitted |
| 18 | freeze_tick:v, total_identities:v, written_identities:v, pending_identities:v; row_count=1 | Collector summary completion; pending includes unprepared rows |

Status flags: bit 0 generation exhausted, bit 1 a malformed/missing snapshot was
observed, bit 2 identity capacity rejections occurred. Failed insertion attempts
are not unique missing identities and are not network drops. Cumulative retries
replace previous totals; they must not be added together.

SummaryEnd identities are destinations, basic/interface/ACK ports and reset
markers, one each. A status, whole manifest or timing report counts one identity
regardless of its field/port count. `total = written + pending`; chunks are not
counted as identities. Explicit zero values, absent rows, stale source cutoffs
and reset markers remain distinct. A completed queue does not prove never-seen
origin reports existed; manifests/status and independent coverage checks remain
necessary. Tag-50 subtypes 6/7 hold the early camera and Sync histories described
in [FINE_SERIES_FORMAT.md](FINE_SERIES_FORMAT.md).
