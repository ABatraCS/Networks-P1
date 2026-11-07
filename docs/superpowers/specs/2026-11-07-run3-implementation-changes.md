# Run3 changes since the combined proposal

Recorded **2026-11-07**, reconciled through **`e38d4d1`**. This is the change
record for the [current design](2026-11-06-run3-egg-logging-design.md), not another
competing specification. The pre-implementation proposal is preserved at
`f2dc6e5` after the earlier merge/consolidation commits `18332b8`, `5043275` and
`c214e7f`. This record distinguishes approved scope, implemented behavior,
measured tests, and unresolved coverage.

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
| This documentation reconciliation | Replace stale proposal alternatives, budget estimates and TODOs with the implemented contract; add truth pair-count evidence | No runtime behavior change; original proposal remains in Git |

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
| UDP history scope | General per-customer full-run series estimates | Twelve selected app ports per switch; retrospective history, 20-bin chunks and round-robin bounded draining |
| Camera scope | Every steady TCP sender for the whole run; ACK-deficit/loss goal | Eight global source IPs, [15,25) sample, source emission plus receiver host-queue offers; no delivery/loss claim |
| Camera admission | Globally rank all qualifying steady TCP candidates | Reserve S6 p101 Cam-B / p102 Cam-A; six general ranked candidates; learn IPs, never hardcode them |
| Camera missing/late sources | Potential displacement or late replacement | Missing reserved slots remain empty and logged; freeze at 13 s; one learned IP per attachment; no late repointing |
| Camera control | Retrying selection might repair installs | Install once; duplicate selection does not append table entries; lost install remains missing until observable coverage exists |
| Observation timing | Nominal bins treated as exact synchronous cutoffs | Cumulative cutoff includes callback offset; histories carry measured offset bounds; oracle uses corresponding count envelopes |
| Reporting | Two-second batches alone could create large bursts | Absolute switch-modulo staggering plus at most one local bundle per callback; retained backlog and bounded actions |
| Report routing | Tested beacon-parent tree | Rejected because reverse timing can select a starved forward queue; paced flooding with deduplication and direct-neighbor copy first |
| Final snapshots | Implicit full 40 s and retry/drain assumptions | Normally 39 s; valid late final through 39.5 s carries its actual cutoff; tail and history truncation explicit |
| Final destination retries | Added retries might fix dropped finals | Extra copies crowded drain and were removed; send once, suppress identical received finals only after successful writes; loss remains unresolved |
| Pair log allocation | Unbounded/large early inventory, then 2,048 B | 4,096 **encoded** bytes with logged/omitted counts; no guaranteed late-flow quota |
| IP log representation | Full four-byte source and destination in every pair row | Shared 512-IP dictionary over all IP-bearing run3 log records; pair control byte packs class and endpoint modes |
| Dictionary overflow | A potential hard maximum of distinguishable IPs | Never evict/reuse IDs; preserve further addresses as customer/host or full-IP literals |
| Dictionary handoff | IDs could be learned before logging | Preview separately, commit only after write succeeds; strict missing-reference decoding; network reports remain full-IP |
| Dictionary performance | First preview cloned the whole map | Failed real WASM fuel checks; replace with borrowed lookup plus small per-record proposed-ID map |
| Decoder consumers | Tests/printers could decode LogWrite chunks independently | Decode in ordered context; raw network decoding remains standalone; Rust/Python support legacy and packed formats |
| Test methodology | Generator/unit success and rough combined budget | Actual TinyVM/ABI/WASM execution, frozen binaries, independent numerical and receipt coverage audits; incomplete is not pass |

## Current measurements and corrections

- Eight stages: **53, 62, 61, 47, 59, 55, 55, 64 instructions**. One memory
  resource per stage. 1,002 counter cells; 145 register cells.
- Stressed timer input **3,841/4,096 B**; setup **1,669 B**. Collector callback
  output measured **3,978 B**, four-port sender **3,937 B**, S6 fixture **3,334 B**.
- Camera competition: **771 rows / 4,086 pair bytes**, 62 explicitly omitted
  received rows, **48,336 B total log**, complete required coverage.
- Heavy mixed: **775 rows / 4,088 pair bytes**, 133 explicitly omitted received
  rows, **53,407 B total log**, incomplete final destinations at S2 (**101/221**).
- Both current replays have no numerical mismatches or execution failures.
  The failed clone-based preview is recorded in TEST_RUNS, not treated as a pass.
- Before dictionary compression, the same camera workload logged **210 rows /
  2,044 B**, with a **50,942 B** log. The current format stores 561 more rows
  while reducing the whole log by 2,606 B.
- Current tests: **149 run3 library**, **12 printer**, **41 independent Python**,
  **146 legacy library** passing; suites overlap. Older replay passes are tied
  to their own artifacts and do not imply the whole matrix passed on `e38d4d1`.
- This reconciliation also corrects the fine-series documentation's tag-51
  header ordering: `offset_ns` precedes `row_count`, matching both decoders.
  Camera logs may use packed tag 53; the unchanged network representation is tag 50.

See [TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md),
[resource measurements](../../../examples/our_logger/RUN3_RESOURCES.md),
[dictionary format](../../../examples/our_logger/RUN3_DICTIONARY.md), and
[fine-series format](../../../examples/our_logger/FINE_SERIES_FORMAT.md).
The exact tested WASM is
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
being upper bounds. The current 771/775-row capacity exceeds the old recorded
pair counts but does not prove full truth coverage or reserve space for late
floods. [Pair analysis](../../../examples/our_logger/RUN3_PAIR_CAPACITY.md) and
[IP analysis](../../../examples/our_logger/RUN3_IP_CAPACITY.md) retain the evidence.

## Still open

1. Fix final-report export loss under heavy load; extra log room does not recover
   a report that never reaches the collector.
2. Revalidate global log allocation under identity/selection pressure with the
   final dictionary binary. Earlier missing final/basic/history records remain
   open until a current rerun establishes coverage.
3. Preserve or safely improve missing camera/control-side observations; naive
   install-only retry is not a solution.
4. Implement the approved 512-byte late-UDP reservation within the 4 KiB
   pair cap; specify admission and test competition. It is not a discovery-
   completeness guarantee.
5. Run the required release matrix on one exact final artifact and preserve it.
   No new hidden truth run or claim was performed as part of these changes.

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

The current production WASM is byte-identical to the dictionary checkpoint.
[TEST_RUNS.md](../../../examples/our_logger/TEST_RUNS.md) records new results,
including missing late pairs rather than treating valid decoding as completeness.

## Approved periodic-summary revision (pending implementation)

The user accepts losing the final second or two, but not whole-run TTL/nonzero-
port measurements whose only report is sent at the end. The design now specifies
4 s cumulative summary refreshes, initially 8 s destination refreshes, unchanged-
value resends, and collector aggregation keyed by identity and source cutoff.
The collector freezes its summary view at **38.5 s**, then writes bounded chunks
before 40 s; earlier cutoffs remain explicit. Time histories remain time histories.

This replaces exact-final-update delivery as the target. Validation must cover
lost/reordered refreshes, partial chunks, reset/zero/missing semantics, freeze
boundaries and the combined drain budget. No logger code, wire format, existing
measurements or test outcomes changed in this documentation update.

## Approved Sync burst capture (pending implementation)

The user requested a burst or two of Sync at 100 ms within a ten-second sample,
including ACKs and protocol distribution. The design now specifies both source-
attachment directions, separate TCP-data/UDP-data/ACK/other packet histories,
exact covered class totals, and locally compressed chunks in existing batches.
The initial [18,28) sample targets the observed burst timing; attachment bindings
and phase controls must be verified. Generic ACK logging is not restored by this
scoped proposal. Additional native counters and the complete output budget still
need implementation and measurement; no logger code changed here.

## Approved follow-up choices (pending implementation)

The user selected general ACK totals in both attachment directions, a 20-second
Fortnite history for savings, a five-second early reference for the two reserved
cameras, and a late-flood pair reservation. The design records the reference as
[1,6), compared with [20,25), and reserves 512 encoded bytes within the existing
4 KiB pair budget. Existing port/TTL counters remain the chosen representation.
These are documentation decisions; the tested runtime and resource totals have
not changed. Early camera binding, exact history placement and late admission
must be implemented and validated, not inferred from old replay results.

Echo thresholds remain the user's decision. The memo now gives actual per-window
ranges and the effects of 25%, 40% and 45% equal-repeat thresholds, evaluated in
four-second windows with a minimum-volume gate. Severe loss and delayed ACKs
prevent a universal echo/retransmission separator in these measurements.
