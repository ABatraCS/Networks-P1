# Run3 changes since the combined proposal

Recorded **2026-11-07**, reconciled through the final paced implementation
(WASM SHA256 `4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`). This is the change
record for the [current design](2026-11-06-run3-egg-logging-design.md), not another
competing specification. The pre-implementation proposal is preserved at
`f2dc6e5` after the earlier merge/consolidation commits `18332b8`, `5043275` and
`c214e7f`. This record distinguishes approved scope, implemented behavior,
measured tests, and unresolved coverage.

## ID-only dictionary revision (after cca912a)

The user removed endpoint modes after noting that the old mode1 wasted a byte.
New writes now use 2,048 shared exact-IP IDs: pairs pack class:2 + source:11 +
destination:11 into three bytes; other IP fields use two-byte IDs. Both camera
windows are supported. There is no customer-prefix/host encoding or literal
fallback in new traffic records. Each new address has a four-byte IP definition
with an implicit sequential ID and a three-byte tag57 frame header, committed
atomically with its first record. This removes the redundant two-byte ID from
the prior tag54 definitions. Tags55/56 identify ID-based rows; historical
tag54 explicit definitions and tags52/53 remain read-only compatible.

At capacity, a new-address record is rejected, an explicit subtype19 marker is
attempted, and existing IDs remain usable. Failed summaries stay pending; marker
writes never falsely advance them. Definitions count against real byte quotas.
Network reports, the 350-IP native limit, timing and counters are unchanged.

Checks pass:180 run3 library,12 printer,50 independent Python,163 legacy
library and12 legacy printer tests. Tests cover all 2,048 IDs, strict definition
order, unknown references, truncation, first-write rejection, late-pair budgets,
reference-window IDs, old-format reading, and explicit exhaustion.
Pair admission uses bounded binary search rather than repeatedly re-encoding
successively smaller chunks. Runtime network decoding is separate from log
reading, so full-IP reports do not rebuild output dictionaries; received bundles
are decoded once. The writer no longer maintains an unused historical dictionary.
These changes address actual-WASM fuel failures found in identity/camera pressure.
Fresh real-WASM replay results are recorded in TEST_RUNS; prior figures below
retain their artifact-specific meaning and are not silently reused.

## Commit history

| Commit | Change | Evidence or consequence |
|---|---|---|
| `f2dc6e5` | Proposal baseline: prioritize learned destination totals and paired camera histories | Destination identity matters more than pair volume; source/receiver detail may be bounded |
| `8e082cb` | Implement the bounded run3 profile, native discovery, fine histories, controller/decoder and independent stress validation | Separate opt-in profile; integrated resource measurements replace additive estimates |
| `4705b96` | Catch phase-shifted UDP pauses; prioritize direct collector report copies; reconcile oracle/timing/delivery behavior | Nine covered quiet bins replaces a whole aligned quiet second; direct-copy priority does not guarantee delivery |
| `97a6986` | Integrate the implementation into `p3-main` while validation continues | Explicit testing checkpoint, not release approval |
| `d370a8d` | Record the completed initial 13 replay cases | Five complete, eight incomplete; received values numerically correct; export/log/control gaps retained |
| `e5db17e` | Correct TTL thresholds for the harness decrement | New subtype 13 counts arrival TTL >64/>66; legacy subtype 3 retains old semantics; real-harness boundary replay passes |
| `d1bdc3d` | Reserve S6 p101/p102 camera sources; retain six general slots | Two competing-traffic/IP-permutation replays retain both camera traces; unresolved slots are explicit |
| `e38d4d1` | Add shared output IP dictionary and raise pair allowance to 4 KiB | 512 collector IDs, full-IP network reports, literal overflow, transactional writes; 771/775 pair rows in tested workloads |
| Post-`e38d4d1` combined implementation | Directional ACK/Sync counters, shorter histories, early pins, periodic cache/freeze, late reserve and local export pacing | Nine final paced actual-WASM cases pass; exact artifacts and corrected failure chain recorded below |

## Decision and behavior changes

| Area | Earlier proposal or discussion | Current implemented decision |
|---|---|---|
| Combined profile | Add features to the old logger | About 7,600 timer bytes would not fit; user approved opt-in `run3` replacement with legacy build retained |
| Basic traffic | Old bulk customer/class detail and route/size telemetry | Basic source-ingress and host-offer packet/byte totals per app port every 4 s, plus final totals; aggregate all hosts on that port |
| Retained telemetry | Keep most old records after dropping LINKS output | Preserve LATENCY, CAPACITY, DROPS and topology; replace old ROUTES, size, bulk customer, burst and LINKS output in run3 |
| Destination visibility | Special one-way UDP senders and their destinations | General learned destination totals for every IP, every 8 s plus final; no assumed flood target or UDP-only selection |
| Pair volume | Prototype had 64 dedicated pair/class counter slots | Zero dedicated pair-volume counters; pair identities only; destination totals take priority |
| Discovery | Old UDP first-packet punts / prototype FIFO and publication state | Native exact table short-circuits a generation-tagged four-way pending map; no discovery punts |
| Pending capacity | 16 buckets × four ways in the isolated prototype | Eight × four = 32 pending records in the integrated profile; whole-program timer budget governs |
| Full buckets | Discussed eviction/overwrite | Preserve entries, reject new insertion, keep forwarding and explicit untracked volume |
| Generation | Pointer reset, per-record state or wider epoch proposals | Bucket-header u16 generation and occupied prefix; watermark/cursors; checked 65535 exhaustion, no wrap/reuse |
| Identity capacity | 350 IPs and 512 pairs; later discussion of 500 per switch | Keep 350 native IPs / 512 pair identities per switch; 500-ish request was corrected to 512 **shared output** IDs; no timer-sampling redesign |
| IP exhaustion interaction | Pair capacity might stop other discovery | Learn/repair destination/source identities independently of pair exhaustion; destination gets the last free IP slot |
| Sequence identity | Pair/flow-oriented repeated-sequence detection | Full-width high-water state per local app ingress port; source and destination rotation share state |
| Sequence interpretation | Repeated sequence implies echo/retransmit | Equal-highest/below-highest observations; zero is absent-or-first and skipped; resets and independent streams can confound interpretation |
| Sequence protocol split | Review suggested `(port, protocol)` | User left port-only key unchanged; document mixing instead of claiming the split exists |
| Nonzero ports | Prefer sets of port values | Approved cheaper run-wide packet counter per interface/direction, `src_port != 0 OR dst_port != 0`; no value sets |
| TTL meaning | Raw VM-visible `>64` / `>66` | Arrival thresholds use VM-visible `>=64` / `>=66`; semantics versioned with subtype 13 |
| Pause selection | One aligned quiet second | Nine consecutive covered quiet 100 ms bins between covered ten-bin windows with ≥20 exact UDP packets each; phase-independent, quiet padding allowed |
| History encoding | Raw u8 bins saturating at 255 packets | Existing logarithmic count codec; separate validity; exact counters drive selection; overflow is a lower bound |
| UDP history scope | General per-customer full-run series estimates | Twelve selected app ports per switch; contiguous 200-bin first-pause sample, retrospective placement, 20-bin round-robin chunks |
| Camera scope | Every steady TCP sender for the whole run; ACK-deficit/loss goal | Eight global IPs with [15,25); two reserved IPs also have [1,6); source emission/host-queue offers, no delivery/loss claim |
| Camera admission | Globally rank all qualifying steady TCP candidates | Reserve S6 p101 Cam-B / p102 Cam-A; six general ranked candidates; learn IPs, never hardcode them |
| Camera missing/late sources | Potential displacement or late replacement | Reserved prefix freezes at 0.5 s; six general slots append at 13 s without reordering; unresolved reservations remain empty; no late repointing |
| Camera control | Retrying selection might repair installs | Install once; duplicate selection does not append table entries; lost install remains missing until observable coverage exists |
| Observation timing | Nominal bins treated as exact synchronous cutoffs | Cumulative cutoff includes callback offset; histories carry measured offset bounds; oracle uses corresponding count envelopes |
| Reporting | Two-second batches alone could create large bursts | Absolute switch-modulo staggering; every InjectPacket copy also passes through exact export-token pacing and bounded FIFO |
| Report routing | Tested beacon-parent tree | Rejected because reverse timing can select a starved forward queue; paced flooding with deduplication and direct-neighbor copy first |
| Final snapshots | Implicit full 40 s and retry/drain assumptions | Normally 39 s; valid late final through 39.5 s carries its actual cutoff; tail and history truncation explicit |
| Summary durability | Final-only reports or extra final retries | Periodic unchanged refreshes; newest source-cutoff cache; O(1) freeze at 38.5 s; incremental preparation/drain preserves older usable rows |
| Pair log allocation | Unbounded early inventory, then 2,048 B | 4,096 encoded bytes: 3,584 unrestricted plus 512 protected for source-tick >=100 UDP; all32 late associations retained in both final controls |
| IP log representation | Full four-byte source and destination in every pair row | Shared 512-IP dictionary over all IP-bearing run3 log records; pair control byte packs class and endpoint modes |
| Dictionary overflow | A potential hard maximum of distinguishable IPs | Never evict/reuse IDs; preserve further addresses as customer/host or full-IP literals |
| Dictionary handoff | IDs could be learned before logging | Preview separately, commit only after write succeeds; strict missing-reference decoding; network reports remain full-IP |
| Dictionary performance | First preview cloned the whole map | Failed real WASM fuel checks; replace with borrowed lookup plus small per-record proposed-ID map |
| Decoder consumers | Tests/printers could decode LogWrite chunks independently | Decode in ordered context; raw network decoding remains standalone; Rust/Python support legacy and packed formats |
| Test methodology | Generator/unit success and rough combined budget | Actual TinyVM/ABI/WASM execution, frozen binaries, independent numerical and receipt coverage audits; incomplete is not pass |

## Historical dictionary-checkpoint measurements and corrections

- Eight stages: **53, 62, 61, 47, 59, 55, 55, 64 instructions**. One memory
  resource per stage. 1,002 counter cells; 145 register cells.
- Stressed timer input **3,841/4,096 B**; setup **1,669 B**. Collector callback
  output measured **3,978 B**, four-port sender **3,937 B**, S6 fixture **3,334 B**.
- Camera competition: **771 rows / 4,086 pair bytes**, 62 explicitly omitted
  received rows, **48,336 B total log**, complete required coverage.
- Heavy mixed: **775 rows / 4,088 pair bytes**, 133 explicitly omitted received
  rows, **53,407 B total log**, incomplete final destinations at S2 (**101/221**).
- Both dictionary-checkpoint replays have no numerical mismatches or execution failures.
  The failed clone-based preview is recorded in TEST_RUNS, not treated as a pass.
- Before dictionary compression, the same camera workload logged **210 rows /
  2,044 B**, with a **50,942 B** log. The current format stores 561 more rows
  while reducing the whole log by 2,606 B.
- Historical checkpoint tests: **149 run3 library**, **12 printer**, **41 independent Python**,
  **146 legacy library** passing; suites overlap. Older replay passes are tied
  to their own artifacts and do not imply the whole matrix passed on `e38d4d1`.
- This reconciliation also corrects the fine-series documentation's tag-51
  header ordering: `offset_ns` precedes `row_count`, matching both decoders.
  Camera logs may use packed tag 53; the unchanged network representation is tag 50.

See [TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md),
[resource measurements](../../../examples/our_logger/RUN3_RESOURCES.md),
[dictionary format](../../../examples/our_logger/RUN3_DICTIONARY.md), and
[fine-series format](../../../examples/our_logger/FINE_SERIES_FORMAT.md).
The historical dictionary-checkpoint WASM is
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
Generated WASMs and large traces stay local; source and compact audits are committed.

## Truth-run capacity findings

The user's requested independent pair-count investigation found **535** directed
IP pairs in run1 and **596** in run2, including **50/46** self/startup pairs.
Excluding those leaves **485/550** nonself pairs. There were no duplicate or
cross-switch replicated PAIRS rows in either recorded inventory. The old format
omits class and skips ACKs, so those totals cannot be equated to complete new
`(switch, src, dst, class)` demand. Both discovery mechanisms operate at host
ingress; do not multiply the totals by route length.

Truth IP lower bounds are **368/399 globally**, with maxima **248/290 at S7**
and **221/230 at S2**. Old hash/punt/report omissions prevent these counts from
being upper bounds. The historical 771/775-row model capacity exceeds the old recorded
pair counts but does not prove full truth coverage. The final implementation
now explicitly reserves late-flow output space within the same 4 KiB cap. [Pair analysis](../../../examples/our_logger/RUN3_PAIR_CAPACITY.md) and
[IP analysis](../../../examples/our_logger/RUN3_IP_CAPACITY.md) retain the evidence.

## Current implemented and verified revision

The final paced artifact is
`4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`;
a rebuild matched it. Native allocation is eight stages with instruction counts
64, 61, 62, 64, 59, 64, 63, 64; **1,050 counter cells**, 145 registers,
**3,985 / 4,096 B** stressed timer input and **1,834 B** setup.

Implemented together:

- General directional ACK totals every four seconds and Sync at **S1 p101/p102**,
  **[18,28)**, two directions/four exclusive classes. Native and wire class order
  is 0 other, 1 TCP data, 2 UDP data, 3 ACK. RLE/packed 20-bin chunks include exact
  covered totals; worst complete payload allocation is **3,440 B**.
- Fortnite's deterministic contiguous **200-bin** sample around its first
  qualified pause, plus two reserved-IP **[1,6)** camera references. Reserved
  identities freeze at 0.5 s; general candidates append at 13 s without moving
  existing slots. Missing observations remain explicit.
- Cumulative refreshes (four seconds; destinations eight), newest-source-cutoff
  aggregation and **38.5 s constant-time freeze**. Preparation handles at most
  **128 identities per callback**; logging drains at most **2,400 B** under the
  combined action cap. SummaryEnd counts identities, including unprepared ones,
  not chunks. Ordinary records preserve 16 KiB; summary drain leaves 2 KiB.
- A 512-byte late-UDP reserve inside the 4 KiB pair budget, with late rows able
  to use the unrestricted 3,584-byte pool first.
- Exact local export pacing from `InitInput.observe`: all InjectPacket copies,
  including alternate flood paths, retained FIFO within 4,096-packet / 1 MiB
  bounds. Every punt and timer can drain within tokens and callback capacity.
  Status mask 8 and the existing skip count expose queue admission rejections.

| Final paced case | Load | Fully decoded log bytes |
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

All nine audits have simulator exit 0, complete trace/log decode, empty
diagnostics, no integrity or numerical errors, no missing required coverage,
and no missing challenge conditions. Both late controls retain **32/32** pairs;
equal-sequence counts are 0 and 34,999, reported as raw observations. See the
[compact implemented audit manifest](../../../worlds/run3-validation/results/2026-11-07-implemented.json)
and [TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md).

### Corrected failure chain retained for provenance

1. The first combined actual-WASM build exhausted collector fuel at **38.502 s**
   while materializing the whole frozen map. Freeze now performs O(1) bookkeeping;
   bounded later preparation/drain passes the final replays.
2. Independent numeric checks caught a controller-only **Sync class permutation**.
   The native and wire class orders now match; the discarded failing capture is
   not counted as a pass. The final artifact verifies 1,600 bins and 80 exact
   covered-total chunks per complete Sync sample.
3. The corrected **unpaced** identity-pressure build had **65 export-budget
   drops**, missing Sync 22–24 s and leaving 30 destination rows at 16 s. Exact
   token pacing repairs those tested gaps; final identity pressure has no export
   diagnostics or missing coverage. Earlier successful unpaced results remain
   tied to their own artifact rather than being reattributed to the final binary.

### Completed boundary checks on the same artifact

Camera-address permutation passes at **43,943 B**. Distributed dictionary
pressure passes at **44,653 B**, retaining **737 exact IPs** although the output
dictionary holds only 512 IDs. Exact literals preserve overflow identities;
its maximum per-switch observation is **273**, within the native 350-IP bound.

The **250 ms delayed-control negative test was performed; coverage is
incomplete**, not a normal release pass: **19,156 B**, full decode, exit 0, empty
diagnostics, no numerical errors and no panic/fuel failure. Actual freeze tick
is **387**; SummaryEnd at **399** records **1,002 total identities, 640 written,
362 pending**. Coverage includes 715 stale-destination entries, 56 missing
interfaces, eight missing status switches, sixteen wholly invalid Sync channels
under stale sampling and absent LATENCY. This demonstrates explicit degradation
when control delay exceeds the 100 ms cadence. No duplicate-install retry or
new sampling design was introduced.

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

## Validated limits and scope

1. **Delayed-control and restricted-export testing are complete with explicit
   degraded coverage** on this same frozen artifact. Missing observations remain
   explicit; stronger recovery is outside the approved implementation. Repeated
   table appends are not a safe repair, and drained collector state does not
   establish complete report receipt.
2. Arbitrary workload maxima are not proven. Native identity allocation remains
   **350 IPs per switch**; the output dictionary remains 512 with exact literal
   fallback. The largest final tested log is 63,542 / 65,535 B, not a universal
   bound. A native 5,250-identity summary test deliberately ends with explicit
   pending identities, although the 700-identity case drains completely.
3. Public-world success is not hidden truth or egg acceptance. No hidden truth
   run or claim was performed as part of these changes.

Port-only sequence mixing, coarse 4/8 s volume reporting, one camera source per
reserved attachment and the unobserved tail remain visible limitations. The
retracted 500-counter-per-switch proposal is not an open implementation task.

## Additional coverage tests (2026-11-07)

Test-only follow-up adds a late 32-source UDP flood, its numbered-echo control,
and distributed collector dictionary pressure. New native regressions check
pair-quota rejection followed by dictionary use, final-write retry/deduplication,
and the actual simulator export bucket rejecting every final report copy despite
an empty sender queue. The last test documents the transport limitation; it does
not establish successful delivery. Independent audit mutation tests reject
missing identities hidden by duplicates or older destination snapshots.

At this historical test-only checkpoint, the WASM was byte-identical to the dictionary build.
[TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) records new results,
including missing late pairs rather than treating valid decoding as completeness.

## Historical approval: periodic-summary revision (now implemented)

The user accepts losing the final second or two, but not whole-run TTL/nonzero-
port measurements whose only report is sent at the end. The design now specifies
4 s cumulative summary refreshes, initially 8 s destination refreshes, unchanged-
value resends, and collector aggregation keyed by identity and source cutoff.
The collector freezes its summary view at **38.5 s**, then writes bounded chunks
before 40 s; earlier cutoffs remain explicit. Time histories remain time histories.

This approval replaced exact-final-update delivery as the target. Its validation requirements covered
lost/reordered refreshes, partial chunks, reset/zero/missing semantics, freeze
boundaries and the combined drain budget. At that documentation-only checkpoint
no runtime changed; the implemented/verified section above records the subsequent work.

## Historical approval: Sync burst capture (now implemented)

The user requested a burst or two of Sync at 100 ms within a ten-second sample,
including ACKs and protocol distribution. The design now specifies both source-
attachment directions, separate TCP-data/UDP-data/ACK/other packet histories,
exact covered class totals, and locally compressed chunks in existing batches.
The initial [18,28) sample targets the observed burst timing. That scoped
approval did not itself restore general ACK logging; the follow-up approval did.
The implemented section above records verified S1 p101/p102 bindings, additional
counters, independent class checks and the complete wire allocation.

## Historical approval: follow-up choices (now implemented)

The user selected general ACK totals in both attachment directions, a 20-second
Fortnite history for savings, a five-second early reference for the two reserved
cameras, and a late-flood pair reservation. The design records the reference as
[1,6), compared with [20,25), and reserves 512 encoded bytes within the existing
4 KiB pair budget. Existing port/TTL counters remain the chosen representation.
These began as documentation decisions. Early binding, exact sample placement
and late admission are now implemented and verified on the final artifact above;
the earlier checkpoint measurements remain historical.

The earlier memo compared 25%, 40% and 45% equal-repeat thresholds as exploratory
controls. The user subsequently requested **raw numbers only**. No numerical
threshold or echo classification is part of this logger, and no threshold
choice remains pending.

## Tag57 validation on f8b7dff

Seven current-artifact replays pass, including 2× baseline, heavy mixed traffic
and pinned-camera competition. Logs occupy 40,264–63,541 B. The same 4 KiB pair
quota now retains 632 baseline rows (258 omitted), versus 506 (384 omitted).
All 32 required late-flood associations survive. No observation-budget or log
refusal occurs; redundant report copies still suffer network drops. Required
summary cutoffs are complete and writing ends by 39.2–39.5 s with zero pending
identities. Full evidence is in the latest TEST_RUNS entry and implicit-IDs JSON.
The Fortnite decision was reconfirmed: 20 seconds around a qualifying pause,
100 ms bins, existing selection cap, and no extra punts.
