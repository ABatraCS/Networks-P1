# Run3 implementation test runs — 2026-11-07

## Implicit definition IDs (revision after 756ce25)

The tag57 writer removes the redundant u16 ID from each address definition:
`57 | count:u16 | IPv4:u32* | tag55/56 record`. Dictionary order determines each
ID. Savings are exactly **2 B per new IP**, before any additional pair rows
admitted under the unchanged 4 KiB quota. All observations, sampling windows,
cutoffs, masks, exhaustion accounting and full-IP network reports are unchanged.
Historical tag54 explicit-ID frames and tags52/53 remain readable.

Native verification passes **183 run3 library + 12 printer**, **163 legacy
library + 12 printer**, and **52 independent Python** tests. The cases include
all 2,048 IDs, old/new mixed frames, exact savings, truncation at every byte,
duplicate/reordered/unused/oversized definitions, failed writes without phantom
IDs, quota bounds and rejecting log dictionary formats in network reports.
The HTML calculator passes seven exact-size checks, including camera/reference
windows with and without their first-use definition. `git diff --check` passes.
All **seven actual-WASM replays pass** on source commit `f8b7dff` and SHA256
`f1bea42b9a45c17971c81e7cb453e2462ebbbdd7c261fd034d1ff55782f9e61f`.
The independent audits find no numerical, integrity or required-coverage errors.
Trace scans find zero controller-event, export-byte, report-size or team-log
refusals. Redundant controller packet copies still suffer link/queue losses;
this is complete required telemetry coverage, not delivery of every copy.

| Case | Load | Log bytes / 65,535 | Pair rows retained | Pair rows omitted |
|---|---:|---:|---:|---:|
| baseline | 2× | 40,264 | 632 | 258 |
| camera-pinned-competition | 2× | 50,677 | 618 | 293 |
| dictionary-distributed | 1× | 44,850 | 526 | 483 |
| heavy-mixed | 2× | 44,783 | 603 | 383 |
| identity-pressure | 1× | 49,629 | 545 | 534 |
| late-flood-echo | 1× | 40,822 | 630 | 216 |
| selection-pressure | 1× | 63,541 | 571 | 442 |

All logs decode completely. The largest leaves **1,994 B**. The baseline improves
from **506 retained / 384 omitted** to **632 / 258** under the same pair quota.
The late-flood challenge retains all **32/32** required associations. Pair
omissions remain a bounded-inventory limitation, not a claim of zero lost flows.
The distributed fixture retains its 737-IP coverage, and all required camera,
Fortnite and Sync bins pass their independent checks.

Summary writing completes at **39.2–39.5 s**, with zero pending identities in all
seven cases. Required source cutoffs are checked against the oracle: basic,
interface and ACK snapshots normally cover 36 s; destination snapshots cover
32 s. The 38.5 s freeze does not imply measurements through 40 s, and an empty
cache alone is not used as proof of source receipt.

The current rerun passed **183 run3 library + 12 printer and 52 Python tests**;
183 corrects the earlier 184-library count. The current native printer also
fully decodes the 40,264-byte baseline. The unchanged legacy suite's previous
163 library + 12 printer pass remains recorded separately.

[Exact audits, loss events and artifact hashes](../../worlds/run3-validation/results/2026-11-07-implicit-ids.json).
Local raw captures: `runs/local-run3/tag57-load2/` and `tag57-pressure/`.
Use the same seven case/load combinations as the tag54 reproduction below,
with this SHA256. No hidden truth run or claim was performed. WASMs and raw
traces remain local.


## ID-only output format (revision after cca912a)

Prior explicit-ID tested WASM:
`860629636989914bcfe996a3e81602f62529c272ce776be83f40785ad4a0d3bd`.
The new encoder removes every endpoint mode, customer/host encoding and literal
fallback from IP-bearing run3 log records. A 2,048-entry shared dictionary uses
explicit six-byte ID/IP definitions, atomically framed with their first record.
Pairs use three bytes, other supported IP fields two bytes, including both
camera windows. Native limits and full-IP network reports are unchanged.
Old mode-based logs remain readable; the new Rust printer fully decoded the
prior identity-pressure log: **49,415 / 49,415 B**. The same final Rust printer
also fully decodes the new 737-IP log: **46,036 / 46,036 B**.

Checks: **180 run3 library + 12 printer**, **50 independent Python**, and
**163 legacy library + 12 printer** tests pass. New cases cover all 2,048 IDs,
strict/truncated definition frames, zero/high IDs, both camera layouts,
quota/write rejection without phantom IDs, and explicit dictionary exhaustion.
The HTML byte calculator includes first-use definition costs and passes numeric
checks; its revised record view was rendered in Chrome for visual inspection.

The first new-format artifact (`7e0b690e…`) hit the 4,000,000-instruction fuel
limit in collector on_timer at **24.002 s** under identity pressure. Pair quota
admission repeatedly encoded successively smaller candidates. The final artifact
uses monotonic binary search (at most six probes for 40 rows) and passes that
same workload. A second intermediate artifact (`9be27115…`) hit the same
fuel cap at **16.002 s** in the 2× camera case. Transport decoding was rebuilding
both output dictionaries for self-contained full-IP reports. The final source
uses a dedicated full-IP network decoder, decodes received bundles only once,
and stops maintaining the historical reader dictionary in the active writer.
Both failed artifacts remain recorded separately from final replay evidence.

First-use definitions consume real quota. In the 2× baseline, total log size
rises from **40,285 to 40,457 B**, while the same pair allowance retains **506
rows instead of 683** (384 rather than 207 received rows omitted). Definitions
are charged to the record that introduces them. The fixed three-byte pair row
therefore does not imply more first-seen pairs fit. Native discovery and basic
counters continue; the bounded inventory remains explicitly incomplete.

All **seven final-artifact replays pass**, with complete numeric and required
coverage audits and zero observation-limit or team-log refusal diagnostics.
This includes both reserved camera directions/windows, all 16 Sync channels,
737 exact IPs in the distributed case, and all 32 late flood associations.

| Case | Load | Log bytes / 65,535 |
|---|---:|---:|
| baseline | 2× | 40,457 |
| camera-pinned-competition | 2× | 50,887 |
| heavy-mixed | 2× | 45,126 |
| dictionary-distributed | 1× | 46,036 |
| identity-pressure | 1× | 50,822 |
| late-flood-echo | 1× | 41,102 |
| selection-pressure | 1× | 63,543 |

Reproduce with `scripts/run3-validation.py`, using the exact WASM above:
`--run camera-pinned-competition heavy-mixed baseline --load 2`, and
`--run identity-pressure selection-pressure dictionary-distributed late-flood-echo --load 1`.
Use `scripts/run3-loss-summary.py` on each output directory to separate network
packet-copy losses from observation/export/log refusals. Final captures are in
`runs/local-run3/id-only-release-load2/` and `id-only-release-pressure/`.

[Exact audits and source/artifact hashes](../../worlds/run3-validation/results/2026-11-07-id-only.json).
The prior-artifact tables below remain historical. No hidden truth run or claim
was performed. Raw captures and WASMs remain local, not committed.


**Implemented recording revision; seven main public-simulator replays pass.**
The latest artifact includes ACK/Sync capture, 20-second Fortnite histories,
early camera references, the late-UDP pair reservation, periodic summaries and
the 38.5-second collector freeze. The table below is the current checkpoint;
older sections retain their original artifact-specific failures and limitations.
These are public-simulator models based on runs 1/2, not hidden truth 3 or claim results.

For what these recordings can establish about the remaining candidate eggs, see
[the observability review](../../worlds/run3-validation/EGG_OBSERVABILITY.md).

## Implemented revision and export pacing

Exact tested and rebuilt WASM:
`4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`.
[Machine-readable evidence](../../worlds/run3-validation/results/2026-11-07-implemented.json)
contains source-file hashes, artifact hashes, full independent audits and loss
counts. Frozen binaries, raw traces and decoded team logs remain local in
`runs/local-run3/paced-load2/` and `paced-pressure/`; generated binaries are not
committed. A repeat build in the same target path produced the same WASM hash; this
does not claim path-independent binary reproducibility.

| Case | Offered load | Log bytes / 65,535 | Required coverage | Observation / log refusals |
|---|---:|---:|---|---:|
| baseline | 2× | 40,285 | Complete | 0 / 0 |
| heavy-mixed | 2× | 44,817 | Complete | 0 / 0 |
| camera-pinned-competition | 2× | 50,775 | Complete, both reserved cameras | 0 / 0 |
| identity-pressure | 1× | 49,415 | Complete | 0 / 0 |
| selection-pressure | 1× | 63,542 | Complete | 0 / 0 |
| late-flood | 1× | 40,475 | Complete; 32/32 late source pairs | 0 / 0 |
| late-flood-echo | 1× | 40,859 | Complete; 32/32 late source pairs | 0 / 0 |

All seven simulator runs finish, traces and team logs decode completely, and
both numerical errors and mandatory-coverage gaps are empty. There are zero
controller-event-limit drops, export-budget refusals, oversized-report refusals
and team-log write refusals. The normal published limits remain 80 events/s,
64 queued events, 16,000 export B/s and an 8,000 B burst. Heavy traffic reaches
977 ingress packets in one 100 ms interval, so logarithmic bins are necessary.
Selection pressure leaves **1,993 B**; this is evidence for these bounded cases,
not a guarantee that every simultaneous maximum fits the shared log.

Each case checks 1,600 Sync class/direction bins and 80 exact covered chunk
totals. ACK totals are checked independently against packet kind and both
observation directions. Identity pressure writes all **1,351 frozen identities
by 39.5 s**, with zero pending; selection pressure checks 2,600 selected UDP
bins. The strict camera competition world places both cameras on the recorded
S6 p101/p102 attachments and verifies 50-bin reference plus 100-bin main windows
in both directions. Generic run1-derived baseline fixtures intentionally have
different attachment order and do not independently prove both reserved pins.

Basic/interface/ACK totals have source cutoff **36 s**, destinations **32 s**.
The collector's **38.5 s freeze is not a measurement cutoff**. Unobserved tails,
350-IP native capacity, discovery gaps, bounded pair omissions and missing-side
camera bins remain explicit. Pair inventory is not a complete traffic ledger.
Repeat observations remain raw equal/below-highest counts, without an echo
threshold or a claim that every repeat is a retransmission.

### Boundary controls

The same artifact additionally passes changed camera-IP bindings (**43,943 B**)
and a distributed dictionary-saturation world (**44,653 B**). The latter recovers
**737 exact logged IPs** despite the 512-ID dictionary; native observed identity
pressure remains at most 273 IPs on one switch. Literal fallback preserves
addresses rather than dropping identities after the dictionary fills.

The **250 ms delayed-control** negative case is incomplete (**19,156 B**), with
zero numerical mismatches and zero observation-limit diagnostics. The freeze
actually occurs at **38.7 s**; SummaryEnd truthfully records **1,002 identities,
640 written, 362 pending**. Source snapshots are too delayed for 100 ms Sync
bins, all 16 channels retain invalid-bin coverage, and destination/interface/
ACK coverage and LATENCY are incomplete. This is an observed operating limit,
not a successful release case or a silent-zero conversion. The 38.5 s target
does not guarantee a drain when control latency removes most remaining callbacks.

The **restricted-export** case (4,000 B/s, 2,000 B burst, two-packet report
queues) is also incomplete at **38,602 B**. It has no numerical/integrity errors,
observation-limit drops or log refusals. The collector drains its received cache
(998/998 identities, zero pending, by 39.2 s), but this does not establish receipt:
41 basic, 94 interface, 38 destination and 108 ACK entries miss required source
cutoffs; 14 source history-End markers and three valid camera sides are missing.
Pacing avoids rejected exports while retaining copies; it cannot make an
undersized transport deliver every required reading before the run ends.

Thus all **11 replays completed: nine audited passes and two explicitly
incomplete negative controls**. The boundary driver exits 1 because it does not
convert either constrained case into a success. Normal-budget release evidence
remains distinct from operation under these deliberately reduced limits.

### Packet losses remain separate from logging limits

| Case | Controller copies: link drop | Controller copies: queue full | Non-controller queue full |
|---|---:|---:|---:|
| baseline 2× | 448 | 334 | 27,171 |
| heavy-mixed 2× | 435 | 409 | 299,898 |
| camera-pinned-competition 2× | 420 | 823 | 110,238 |
| identity-pressure | 479 | 319 | 42,721 |
| selection-pressure | 461 | 303 | 41,012 |
| late-flood | 482 | 226 | 2,767 |
| late-flood-echo | 482 | 217 | 2,763 |

These count simulator packet-copy events, including redundant report/control
copies, not unique lost measurements. The evidence JSON preserves TTL and
other application link drops separately. Required coverage still passes because
copies and cumulative refreshes repair losses in these cases.

### Checks and failures found before the final artifact

- **177 run3 library tests and 12 printer tests pass**; **48 independent Python
  oracle tests pass**; the legacy build still passes **163 library + 12 printer**.
- Native input is **3,985 / 4,096 B**, using 1,050 counter cells. All eight stages
  satisfy the one-memory-resource rule and 64-instruction ceiling. Combined
  native/controller tests include actual serialized callbacks, all 16 Sync
  columns, missing snapshots, early camera installation, generation exhaustion,
  bounded drain, dictionary-safe retry and late pair admission.
- Artifact `1fb6b720…` exhausted collector fuel while grouping the entire summary
  at freeze. Freeze is now O(1); each callback prepares at most 128 identities.
- Artifact `ee922ec8…` rotated Sync classes incorrectly. The independent packet
  oracle caught this; a timer-to-wire-to-log regression now verifies all 16
  port/direction/class columns and their exact totals.
- Artifact `d163d3a3…` lost 65 exports in identity pressure, leaving 30 stale
  destination readings and an entire Sync [22,24) chunk missing. The final
  implementation retains every report copy in a bounded FIFO, funds it from the
  actual published export bucket, and fits it into the 4,096-byte callback.
  Tests compare pacing directly to the simulator's `ExportBucket`; controls,
  timers and log writes proceed immediately. Overflow/unfundable copies are
  counted explicitly rather than silently discarded.

Reproduce the normal matrix with the recorded binaries:

```sh
python3 scripts/run3-validation.py --output runs/local-run3/paced-load2 \
  --run baseline heavy-mixed camera-pinned-competition --load 2 \
  --program PATH_TO_TESTED_WASM --sim PATH_TO_SIM --dump-tool PATH_TO_DUMP --timeout 300
python3 scripts/run3-validation.py --output runs/local-run3/paced-pressure \
  --run identity-pressure selection-pressure late-flood late-flood-echo --load 1 \
  --program PATH_TO_TESTED_WASM --sim PATH_TO_SIM --dump-tool PATH_TO_DUMP --timeout 300
python3 scripts/run3-loss-summary.py runs/local-run3/paced-load2
python3 scripts/run3-loss-summary.py runs/local-run3/paced-pressure
```

The standalone [format and space explainer](../../docs/run3-logger-explainer/index.html)
visualizes native slots, network envelopes, export pacing, log records and shared
quotas. It is offline HTML with no external assets.

## 2× offered-load check (2026-11-07)

Four new real-WASM replays use the unchanged dictionary build
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
**Two have complete required coverage; two are incomplete.** No numerical audit
mismatches, execution diagnostics, oversized-report refusals or team-log write
refusals were observed. All four logs decode completely and retain LATENCY.
The pending ACK/Sync capture, shortened Fortnite history, early camera reference,
late-pair reservation and 38.5 s collector freeze are **not in this binary**.

| Case at 2× | Log bytes | Controller event-limit losses | Export-budget refusals | Required coverage |
|---|---:|---:|---:|---|
| baseline | 46,655 | 0 | 5 | Complete |
| heavy-mixed | 51,438 | 0 | 17 | S2 final destinations: 101/221 |
| camera-pinned-competition | 55,519 | 0 | 12 | Complete, including both reserved cameras in both directions |
| report-pressure | 46,477 | 0 | 300 | Missing/stale basic, interface, destination and camera observations |

Normal-budget cases keep 80 events/s, backlog 64, 16,000 export B/s and an
8,000 B export burst. All their export refusals occur in second 39. The separate
report-pressure control lowers export capacity to 4,000 B/s, burst to 2,000 B,
and report queues to two packets; it loses exports throughout the run. It is
an intentionally tighter-budget control, not the normal 2× configuration.
The heavy replay reaches 977 source-ingress packets in a 100 ms interval.

The 80-event/s limiter is not rejecting events in these captures. End-of-run
export pressure still loses required data even with log space remaining. In the
restricted case, S6 basic counters never advance beyond the startup reading;
interface records are missing from S0/S1/S6/S8/S11; two selected camera source
emission series have no valid bins. A smaller file is not evidence of success.
The final-second destination gap alone is less severe than those whole-series
losses, and remains separate from the approved tolerance for the final tail.

Bounded pair inventory is not complete discovery: respectively **114, 192, 120,
151 received pair rows** were explicitly omitted by its 4 KiB quota. Complete
required coverage above does not mean all pairs were saved or the last second
was observed; normal final cutoffs remain 39 s.

### Packet-copy drops versus missing measurements

| Case | Controller-injected copies: link down | Controller-injected copies: queue full | Non-controller queue drops |
|---|---:|---:|---:|
| baseline | 432 | 299 | 27,171 |
| heavy-mixed | 417 | 347 | 299,897 |
| camera-pinned-competition | 406 | 772 | 110,240 |
| report-pressure | 359 | 320 | 299,897 |

These are simulator `PacketDropped` events, not unique lost measurements or
unique application packets. Controller-injected traffic is identified by the
simulator's bit-63 report ID; it includes report/control copies. Redundancy and
later cumulative reports can preserve a measurement despite a dropped copy.
Non-controller traffic includes customer data/ACKs and must not be conflated
with logging events. TTL and additional link-drop counts are retained in the
[evidence JSON](../../worlds/run3-validation/results/2026-11-07-load2.json).

Reproduce from the repository/worktree root (substitute the recorded artifacts):

```sh
python3 scripts/run3-validation.py --output runs/local-run3/load2-review \
  --run baseline heavy-mixed camera-pinned-competition report-pressure \
  --program /tmp/run3-wasm-target/wasm32-unknown-unknown/release/our_logger.wasm \
  --sim /tmp/run3-sim-target/release/competitive_net_sim \
  --dump-tool /tmp/run3-sim-target/release/simlog_dump --load 2 --timeout 300
python3 scripts/run3-loss-summary.py runs/local-run3/load2-review
```

The validation command exits 1 because two coverage audits are incomplete;
all four simulator invocations succeeded. The compact evidence records exact
world, WASM, simulator, decoder, audit and team-log hashes. Frozen binaries and
raw traces remain local under `runs/local-run3/load2-review/`; they are not
committed. No hidden truth run or claim was made.

## Focused decision controls

Eight isolated Vault-like TCP controls ran on the unchanged dictionary WASM.
Seven pass the broad audit; the5-packet/s loss control remains pending solely
because the generic audit expects a camera series although no camera qualifies.
All eight have zero numerical/integrity errors and complete required coverage
according to the coverage audit. See [DECISIONS.md](../../worlds/run3-validation/DECISIONS.md)
for scope, exact counters, adversarial counterexamples and raw-audit provenance.
These are mechanism controls, not a completed release stress matrix.

The existing resource test also measures hypothetical added packet counters:
32 extra yields3,937 B;48 yields3,985 B;96 exceeds the4,096 B input limit at4,129 B.
This tests serialization only, not an implemented ACK/Sync pipeline or stage fit.

## Additional stress and negative-control tests

This follow-up adds **three native regressions, four independent Python tests,
and three actual WASM replays**. Current suites pass: **152 run3 library**, **12
printer**, and **45 Python** tests. The unchanged legacy results above remain
historical; that build was not rerun for these test-only edits. Rebuilding the
production WASM still yields
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.

New regressions check:

- Rejected pair-quota writes cannot define dictionary IDs used by subsequent
  destination records.
- A failed collector final write can be retried under a new report envelope;
  IDs and final-content deduplication commit only after the successful write.
  The test restores log capacity artificially to exercise that transaction;
  production does not reclaim log space or implement this source retry.
- The simulator's actual export bucket can reject every final report copy even
  while the sender queue is empty. This characterizes the existing no-ACK gap,
  not successful transport.
- Duplicated pairs, duplicate final destination rows and older snapshots cannot
  disguise missing identities. Scenario fixtures must actually generate all
  32 late sources and the requested echo; dictionary pressure must exceed 512
  distinct logged addresses without exceeding 350 observed endpoints per switch.

| New replay | Log bytes | Pair rows / bytes | Required observation | Result |
|---|---:|---:|---|---|
| late-flood | 46,181 | 760 / 4,092 | 32 sources begin at 15 s | INCOMPLETE: 0/32 late pairs saved |
| late-flood-echo | 46,527 | 760 / 4,092 | Same sources; 34,999 equal-sequence observations | INCOMPLETE: 0/32 late pairs saved |
| dictionary-distributed | 54,457 | 738 / 4,094 | 737 exact logged IPs; maximum 273 observed per switch | Dictionary challenge passes; overall INCOMPLETE final coverage |

All three decode completely with **zero numerical errors and no execution
failures**. Both late-flood worlds satisfy the existing required counter/history
coverage; the new stronger late-inventory check is what makes them incomplete.
Their coverage markers report 86 omitted received pair rows. This demonstrates
that the larger dictionary-compressed quota still gives no protection to late
pairs. It does not mean destination volume is missing.

The distributed case reports 269 omitted received pair rows. S1's latest basic
cutoff is 36 s, final interface/timing/history-end records are absent, and only
68/136 destination rows accompany its latest 32 s status. S2 has 21/221 final
destinations. These gaps remain unknown despite correct received values and a
log below the global cap. The harness exits nonzero for incomplete coverage;
none of these three replays is recorded as a full pass.

[Full audits](../../worlds/run3-validation/results/2026-11-07-expanded-challenges.json)
include world, simulator, decoder, team-log and frozen program hashes. Reproduce:

```sh
make run3-validation RUN3_CASES="late-flood late-flood-echo dictionary-distributed"
```

Raw captures stay local under `runs/local-run3/expanded-challenges/`. These are
controlled public-model tests, not new truth runs or claims.

## Collector dictionary follow-up (testing)

The user approved a 4,096-byte pair-log allowance and about 500 shared output
identities, then clarified that this is **not** 500 counters per switch. The
implementation retains the 350-IP native limit and 100 ms timer layout, and uses
a 512-IP collector-only dictionary across IP-bearing run3 log records. Network
reports keep full IPs. Dictionary overflow uses exact literals; skipped log
writes never create IDs. The pair allowance charges actual compressed bytes.

- Tested WASM SHA256: `d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
- Native run3 library: 149 passed; printer: 12 passed; independent Python:
  41 passed. Legacy default-library: 146 passed; legacy printer: 12 passed.
- Regressions cover full IP zero, mixed customer/full literals, sharing across
  all supported records, IDs 255/256/511, more than 512 addresses, malformed and
  truncated references, skipped writes, and the 4 KiB encoded pair allowance.
- Mixed callback maximum: 3,978 B collector; 3,937 B four-port sender; 3,334 B S6.
  The stressed timer input remains 3,841/4,096 B.
- Truth-run exact-IP lower bounds and source hashes are recorded in
  [RUN3_IP_CAPACITY.md](RUN3_IP_CAPACITY.md). S7 peaks at 248/290 observed IPs;
  global distinct unions are 368/399. Old logging omissions prevent treating
  these as complete hidden-traffic bounds.

The first implementation (`b93c1d135c2c26b0c7dac089829ba4d5d9288bda06b355680dd4a4b1c637fae2`)
failed real WASM fuel checks: S7 stopped in `on_timer` at 8.002 s in the camera
competition case (9,008 B log), and in `on_punt` at 2.4 s in heavy-mixed (5,990 B).
It cloned the whole dictionary for each preview, including irrelevant records.
The replacement previews against a borrowed dictionary plus only newly proposed
IDs. These failed captures remain local in `runs/local-run3/run3-dictionary/`;
they are not successful validation results.

Final replay results with the optimized dictionary:

| Case | Total log | Pair rows / encoded bytes | Explicit pair omissions | Outcome |
|---|---:|---:|---:|---|
| camera-pinned-competition | 48,336 B | 771 / 4,086 B | 62 | PASS: all required coverage |
| heavy-mixed | 53,407 B | 775 / 4,088 B | 133 | INCOMPLETE: S2 final destinations 101/221 |

Both decode completely with no numerical mismatches or execution failures.
The camera workload previously retained 210 pairs in 2,044 B and occupied
50,942 B overall: shared compression now saves 2,606 B across the complete log
while retaining 561 more pair rows. Pair omissions above count received rows
refused by the inventory quota, not all pairs absent from the hidden traffic.
The heavy replay's final destination gap is unchanged; this is not a truth-run
readiness claim. No claims or hidden truth runs were submitted.

[Full audits and artifact hashes](../../worlds/run3-validation/results/2026-11-07-dictionary.json).
Reproduce with `make run3-validation RUN3_CASES="camera-pinned-competition heavy-mixed"`.
Local frozen artifacts are under `runs/local-run3/run3-dictionary-v2/`.
A final rebuild matched the SHA256 of the tested WASM exactly.

## Exact camera attachment follow-up

Two existing slots are reserved for S6 p101 (Cam-B) and p102 (Cam-A), with six
remaining general slots. Source IPs are learned at runtime; reservations bypass
steady-TCP qualification and traffic ranking. Missing attachment discovery stays
explicitly missing. The sample still freezes at 13 s for the [15,25) window.

- WASM SHA256: `039638f4c8f6c15489c0a8b2586ef20a7593cd2f5471fd4fc61f98629f9289d4`.
- Native run3 library: **144 passed**; printer: **12 passed**; independent Python:
  **39 passed**. Tests cover competing scores, IP/arrival-order permutations,
  ACK-only sources, wrong-switch controls, missing/late attachments, malformed
  reservation wire records, and a missing-bin negative control.
- Mixed callback maxima remain 3,966 B collector and 3,937 B four-port sender;
  the additional S6 reservation-producer fixture reaches 3,334 B. No native
  stages, instructions, camera entries or counter cells were added.
- **camera-pinned-competition: PASS**, 50,942 B log. Ten extra 500-packet/s TCP
  sources outrank both cameras; selection retains both cameras plus six competitors.
- **camera-pinned-addresses: PASS**, 50,999 B log. The same assertion holds after
  changing IP prefixes. Both replays have zero numerical errors and no required
  coverage gaps. Each camera has all 100 distinct source-emission bins on S6 and
  all 100 receiver-side host-offer bins on S7. These are offers, not proven host
  delivery, and numerical checks respect recorded sampling-time offsets.
- [Full audits and explicit per-camera coverage](../../worlds/run3-validation/results/2026-11-07-camera-pins.json).
- Reproduce: `make run3-validation RUN3_CASES="camera-pinned-competition camera-pinned-addresses"`.
  Local frozen artifacts and detailed traces are in `runs/local-run3/run3-camera-pins/`.

These controlled replays fix and test camera selection under competing candidates;
they do not resolve the earlier heavy-load final-report gaps below. The old
inferred baseline uses a different S6 app order, so only the two new fixtures
explicitly match the recorded run2 camera attachments.

## TTL correction follow-up

The user requested arrival TTL thresholds on 2026-11-07. The corrected program
uses VM-visible TTL >=64/>=66, since the harness already decremented it. New
interface records use subtype13; subtype3 remains decodable with its original
post-decrement semantics. Repeat-detection keys are unchanged.

- New WASM SHA256: `d89edaa60d28b870214322c479f4cc9cf38d76e4ed11d9ad2edc5e46a3c1745f`.
- Native run3 library: 141 passed; printer: 12 passed; independent Python: 36 passed.
- Real-harness `ttl-boundaries` replay: **PASS**, 49,323 B log, 102 interface-TTL
  observations checked, zero numerical errors and no required coverage gaps.
- Arrival TTL 64 increments neither bucket; 65/66 increment only >64; 67/255 increment
  both. The source fixtures each emit 391 packets by the final observed cutoff.
- [Full follow-up audit](../../worlds/run3-validation/results/2026-11-07-ttl-arrival.json).
- Reproduce with `make run3-validation RUN3_CASES=ttl-boundaries`.

This focused follow-up does not resolve the historical heavy-load coverage gaps
below. The earlier 13-case artifact and results are preserved separately.

## Artifact and checks

- Implementation source: `4705b96`; initial main testing checkpoint: `97a6986`.
- WASM SHA256: `c92f356468ed7305654388529e0a4e74e9c54f082e0409697860ce72a7c5b859`.
- Build: `make logger-run3` (opt-in `run3` Cargo feature).
- Native suites: 140 run3 library tests, 12 printer tests, 34 independent Python
  tests, and 146 legacy default-library tests passed. These suites overlap;
  their counts are not a count of distinct new tests.
- Stressed timer input: 3,841/4,096 B. Combined callback maxima: 3,966 B collector,
  3,937 B four-port sender. Full setup: 1,669 B. These are measured envelopes,
  not bounds for arbitrary counter growth.
- The native final-drain fixture emits all 350 destination rows, End and LATENCY.
  Replay separately checks whether the collector actually received them.

[Machine-readable results](../../worlds/run3-validation/results/2026-11-07.json)
contain each world's hash, simulator/decoder/harness/program/team-log hashes,
all missing-coverage details, checked record counts and instrumentation drops.
All records use the final `quiet9` selection oracle. Baseline/network captures
were re-audited with artifact checks; their previous audit hashes are preserved.

## Completed replays

| Case | Load | Log bytes | Coverage result | Remaining gap |
|---|---:|---:|---|---|
| baseline | 1× | 48,514 | PASS | none |
| addresses-2 | 1× | 48,518 | PASS | none |
| wire-loss | 1× | 48,086 | PASS | none |
| late-stop | 1× | 48,514 | PASS | none |
| healthy-links | 1× | 47,054 | PASS | none |
| heavy-mixed | 1× | 56,345 | INCOMPLETE | S2 final destinations: 101/221 |
| identity-pressure | 1× | 63,658 | INCOMPLETE | final basics/interfaces/destinations; one history chunk |
| selection-pressure | 1× | 63,800 | INCOMPLETE | final totals, histories and camera coverage |
| pause-boundary | 3× | 60,719 | INCOMPLETE | S2 final destinations: 101/221 |
| pause-qualified | 3× | 60,723 | INCOMPLETE | S2 final destinations: 101/221 |
| short-pause | 3× | 56,896 | INCOMPLETE | S2 final destinations: 101/221 |
| report-pressure | 1× | 51,006 | INCOMPLETE | final totals, some camera directions |
| delayed-control | 1× | 31,178 | INCOMPLETE | final totals and history End records |

All 13 logs decode completely, stay below 65,535 B, retain LATENCY, omit obsolete
LINKS, and have no reported fuel/trap/ABI execution failures or numerical oracle
mismatches. Coverage gaps remain distinct from those checks.

## What the stress tests established

- The shifted-pause 3× case qualifies under the new rule and checks all 390 UDP
  history bins plus 1,600 selected camera observations. The ordinary heavy case
  also checks 390 UDP bins and 1,600 camera observations.
- The 800 ms short-pause 3× control does **not** qualify. Its negative selection
  check is unambiguous; its final destination gap still makes the run incomplete.
- Identity pressure reaches the 350-IP limit and keeps unknown volume explicit.
  All received totals match, but final recording coverage is incomplete.
- Thirteen qualifying UDP attachments exercise the 12-series per-switch cap.
  This workload also exposes global log pressure; the cap is not a guarantee
  that every selected series fits the 65,535 B team log.
- 4 KB/s exports with two-report queues and 250 ms controller delay are deliberate
  degradation controls. Their incomplete coverage is recorded, not relabeled as
  successful delivery.

## Unresolved before a truth run

1. **Final-report export loss.** In mixed heavy traffic S2 delivers 101 of 221
   final destination rows. Trace events show all copies of a source bundle can
   exceed the export budget. Prioritizing the direct collector copy helps when
   some tokens remain; it does not defer a bundle when no copy can be funded.
   Final scheduling or a bounded budget-aware outbound queue still needs work.
2. **Global log saturation.** Identity/selection pressure approaches the cap and
   loses required final/basic/camera/history coverage. Adjust global allocation
   and reserved space while preserving explicit omissions.
3. **Delayed/lost control coverage.** Some camera sides and history windows remain
   unknown under delayed or lost installation/snapshot events. Do not interpret
   a missing side as zero traffic or infer per-camera drops from link totals.

## Reproduction and local evidence

Use `make run3-unit`. Run `make run3-validation RUN3_CASES="baseline heavy-mixed identity-pressure"`
and `make run3-validation RUN3_CASES="pause-boundary pause-qualified short-pause" RUN3_LOAD=3`.
The replay command exits nonzero for incomplete coverage as well as numerical
failures. `scripts/run3-validation.py --audit-only --output <capture-dir> --run <cases>`
refreshes completed captures with the current oracle after checking their hashes.

Local detailed audits/traces are under `runs/local-run3/run3-root-v10/`,
`run3-heavy-final/`, `run3-pause-final/` and `run3-degradation-final/` in the
implementation worktree. Generated WASMs and large packet traces remain local.
