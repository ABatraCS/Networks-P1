# What the implemented run3 logger can establish

**ID-only format update:** the current source uses 2,048 output IDs, explicit
atomic definitions, fixed three-byte pair rows and two-byte other IP fields.
There are no endpoint modes or literal fallbacks in new records. Existing
350-IP native counters and full-IP network reports are unchanged. The 4ebd035
replay tables below describe the prior format; see the latest TEST_RUNS entry
for the new artifact's measurements. The ID-only artifact `860629636989914bcfe996a3e81602f62529c272ce776be83f40785ad4a0d3bd`
passes seven replays (including 2× heavy/camera traffic), with 40,457–63,543 B
logs and no observation-limit/log refusal diagnostics. First-use definitions
reduce baseline pair inventory to 506 rows versus 683 under the unchanged quota;
this is a measured tradeoff, not a silent increase in the allowance.

Updated 2026-11-07 for WASM
`4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`.
The [implemented-results ledger](results/2026-11-07-implemented.json) records
source-file hashes, exact artifacts, independent numeric/coverage audits and
separately counted loss events. These are public-simulator validations, **not a
hidden truth3 run, detector claim, or egg win**.

The seven main combined replays pass the required numeric and received-coverage
checks on this artifact. This verifies that the implemented observations survive
these workloads; it does not establish any hidden mechanism or make every
possible workload observable.

| Replay | Load | Collector bytes | Result |
|---|---:|---:|---|
| Baseline | 2× | 40,285 | Audited |
| Heavy mixed traffic | 2× | 44,817 | Audited |
| Reserved-camera competition | 2× | 50,775 | Audited |
| Identity pressure | 1× | 49,415 | Audited |
| Selection pressure | 1× | 63,542 | Audited |
| Late 32-source flood | 1× | 40,475 | All 32 required pair identities received |
| Late flood with echoes | 1× | 40,859 | All 32 pairs received; 34,999 equal-sequence observations |

These passes do not mean the network lost no packets. The ledger separately
records controller-copy link/queue losses and customer losses. Complete required
collector observations can survive loss of redundant flooded copies. Boundary
and restricted-budget cases have their own results in the same ledger; do not
infer their outcome from the seven main passes.

## Coverage and interpretation shared by every lead

Basic packet/byte, interface/TTL and directional ACK counters refresh every
four seconds. Larger destination totals refresh every eight seconds. The
collector freezes its newest **received** values at its first callback at or
after 38.5 s and drains that frozen view in bounded writes. The main audited
summaries retain basic/interface/ACK cutoffs near **36 s** and destination
cutoffs near **32 s**, with their actual callback offsets. They do not represent
40 complete seconds. Identities learned after the last destination epoch may
lack a destination summary; they must not become zero-volume identities.

Rows replace older cumulative readings rather than adding them. Partial reports
retain separate identity cutoffs; reset markers prevent treating distinct counter
lifetimes as one uninterrupted total. Manifests make absent counter kinds or
ports unknown. Basic time readings, repeats and bounded fine histories remain
available separately from the frozen totals. A final destination row alone does
not reconstruct the earlier eight-second rate series.

`SummaryEnd` describes the collector's frozen cache: identities cached, written
and still pending, including unprepared rows. A history `End` describes source
production, not network delivery. The export scheduler retains report copies
until published tokens and callback space permit emission, but there is no final
per-source queue-size record or delivery acknowledgment. An empty source queue,
a production End, or zero collector-summary pending rows is not by itself proof
that every remote report arrived. The independent audit checks actual received
cutoffs and history bins. Missing histories remain missing rather than becoming
a zero tail.

Host egress counts are **offers to the host queue**, not confirmed host receipt.
Source-port histories aggregate the attachment: multiple hosts or independent
sequence streams sharing it cannot be separated afterward using an IP map.

## Timed UDP / fan-in

The current late-flood reservation retains all **32 source/destination/UDP-class
associations** in both late-flood controls, replacing the historical 0/32 result.
It therefore supplies actual logged association evidence for this fixture, rather
than inferring fan-in from unrelated source mappings and a busy destination.
The source IPs and destination are learned; synthetic fixture addresses are not
hidden-run detector keys.

This remains bounded discovery and inventory. There are 350 IP identities and
512 directed pair/class identities per switch, an eight-bucket discovery buffer,
and a 4,096-byte global pair-log allowance containing a reserved 512-byte
late-UDP pool. Pair omissions and capacity rejections are explicit. Passing the
32-source control does not guarantee arbitrary fan-in or a complete connection
inventory under every collision/load pattern.

Every learned destination has independent packet/byte counters, with destination
admission taking priority over pair inventory. Counts begin at effective identity
installation; earlier packets remain unknown-destination volume. Missing early
attribution is not network loss. Basic four-second readings can bracket a large
traffic change, but cannot recover exact subsecond onset/cessation or establish
a UDP DDoS mechanism without the relevant class-bearing associations.

## Vault / repeated sequences

The late-flood echo control yields **34,999 equal-to-highest** observations; its
matched no-echo control yields zero. The logger keeps raw equal-to-highest and
below-highest counts per physical app ingress. It does **not** implement an echo
threshold or use one to suppress observations.

These counters exclude ACKs and internal traffic, skip ambiguous sequence zero,
and span changing endpoints on the same attachment. They are not an inventory
of every duplicated sequence number and do not separate protocols or independent
streams sharing a port. Basic totals include ACKs and other eligible traffic,
so an equal-repeat/basic-packet ratio is not automatically a TCP echo fraction.

The [historical TCP controls](DECISIONS.md) show why repeats alone cannot prove
an echo: ordinary loss/retransmission can create repeats, while delayed ACKs can
change an echo's observed fraction. The new general ACK totals add directional
context, not causal proof of retransmission, duplication or a hidden Vault egg.
The historical seq0 lead also remains outside the nonzero-sequence counter's
coverage. A mixed-stream or responsive-loss control is still useful when turning
an observation into a detector hypothesis.

## Fortnite / pause and recovery

The implemented selection uses the approved quiet-then-recovered UDP rule and
retains **200 bins of 100 ms: twenty seconds per selected app attachment**.
Sample placement follows the qualifying quiet interval and its observed
recovery, including late selection; at most twelve ports per switch are retained.
Logarithmic bins preserve count ranges and explicit missing validity, not exact
per-bin counts.

The selection-pressure replay exercises the cap and received twenty-second
samples. Native/controller tests cover shifted boundaries, near misses and a
late twelve-source selection. A missing snapshot remains missing bins plus
`INCOMPLETE`; a fully produced bounded sample is not labeled truncated merely
because selection occurred late. The ledger separately lists cases where the
independent oracle cannot certify qualification from sampling-time bounds; an
unknown qualification is not a verified negative.

The retained history can show a quiet interval, restart excess and bounded
cycle-volume comparisons for an isolated source. **Pause selection is not proof
of catch-up or recovered missing volume.** Ordinary on/off traffic, an unrelated
burst, duplication, or another host on the attachment can create similar shapes.
The app name “Fortnite player” in an approximation does not make its generator a
faithful model of the hidden lead. A causal claim still needs matched catch-up
and non-recovery controls, using count bounds and actual coverage.

## Cam-A / Cam-B

The two explicit S6 attachments, **p101 and p102**, have reserved source-IP slots.
Their IPs are learned from observed TCP-data identity evidence; no camera prefix
is hardcoded. General candidates cannot displace them. The current strict
competition replay requires both reserved cameras despite busier candidates.

Each reserved IP has a **[1,6) five-second reference** and a **[15,25) ten-second
sample**, both at 100 ms. Emission at source-host ingress is compared with
source-IP-keyed offers at the peer's host egress. The competition pass includes
all fifty valid reference bins and all hundred main-window bins for both cameras
in both observation directions. The logs also retain source selection status,
exact basic totals and one-second shared-link drop context.

These observations support comparing the early reference with a later window,
checking whether source emission continues, and locating a receiver-offer
deficit. They do not assign shared-link drops to an individual camera, observe
actual host receipt, or prove that a sender ignores loss. No per-camera ACK or
queue-occupancy history was added: general ACK counters are per attachment.
Two separated short windows also do not independently establish a nineteen-second
per-IP recurrence. Responsive/nonresponsive controls and phase variation remain
necessary for that causal claim. The prior C11/C12 no-win results are not undone
by improved measurement.

## Sync / class and ACK timing

The implemented bounded capture selects **S1 p101 and p102**, whose Sync return
attachments appear in the recorded topology/route evidence. It records both
app-to-switch ingress and switch-to-app offers over **[18,28)**: one hundred
100 ms bins per channel. Source IP associations are learned rather than inferred
from fixed customer prefixes.

All sixteen channels are distinct: two ports × two directions × four mutually
exclusive classes. The wire/native class order is **other, TCP data, UDP data,
ACK**. ACK packet kind takes precedence over protocol; reports, keepalives and
zero-byte startup announcements are excluded from Sync capture. Existing basic
packet totals retain their original semantics, including eligible announcements.

Each twenty-bin chunk carries an exact total over its covered deltas as well as
compressed bins and validity. The seven combined passes each audit all **1,600
Sync bins and eighty exact-total chunks**. A controller regression uses sixteen
distinct rates to catch class/direction/port permutations; a prior class-order
bug is historical, not the result of the final artifact.

This resolves the earlier four-second aliasing problem for bursts inside the
sample. It can distinguish a short burst from a smooth equal-average stream and
show returned ACK timing at the same attachment. The chosen window is an
observed-timing assumption: a shifted burst outside it is not captured, and a
burst crossing its edge is partial. Periodicity or a delayed start alone still
does not establish a new hidden mechanism or a relationship to a known flap.

## General ACKs, Steam, TTL and transport ports

- **ACKs:** exact cumulative ACK packet totals are implemented at every local
  app attachment, separately for ingress and offered host egress, with periodic
  refresh and frozen source cutoffs. These are not per-IP or per-camera ACK
  series. Missing reports remain unknown. An ACK imbalance can reflect generator
  semantics, unnumbered replies, loss, delay or attribution; it is not an egg or
  packet-loss measurement by itself.
- **Steam:** retained basic time readings show coarse sustained changes. They
  do not restore the removed per-second route/load detail or guarantee precise
  burst edges. The baseline's named constant-rate Steam app still does not
  validate a particular historical Steam burst merely because aggregate load
  resembles that truth run.
- **High TTL:** periodic interface totals count observed arrival TTL >64 and
  >66, excluding internal traffic and packets that never reach the pipeline.
  They flag an attachment/interface without preserving exact TTL values or
  identifying a particular host within a shared attachment.
- **Nonzero ports:** per-interface ingress/egress counters count each eligible
  packet once when either transport port is nonzero. Physical port zero is valid;
  absent harness egress is distinct. The counters do not preserve port values or
  identify which field was nonzero. Native positive/boundary tests establish
  those semantics; all-zero rows in a workload are not a positive service-port
  experiment. Read zeros only within a reported cutoff and valid coverage.

## Historical evidence and claim boundaries

The previous review used logger `e38d4d1`, test checkpoint `1f070c1` and WASM
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
Its [collector-only extraction](results/2026-11-07-egg-observability.json) remains
historical evidence. In particular, its missing late pairs, 390-bin Fortnite
histories, absent general ACK/Sync recording and final-only interface failures
must not be presented as the current profile. Conversely, its exact numerical
tables cannot be relabeled as measurements of the new artifact.

The current [submission ledger](../../submissions/SUBMITTED.md) records no wins
for C7, C11, C12 or C15; C15's detector identity is not established by its reply.
This implementation work made no claim and did not resolve which remaining
leads correspond to hidden eggs. Current claim totals belong in that ledger and
[EGGS_LEFT](../../submissions/EGGS_LEFT.md), not in a frozen observability memo.

Before spending a truth run or claim, choose the behavioral distinction and its
strongest ordinary alternative, verify that the retained windows/counters can
separate them, and inspect the actual collector coverage. Passing controlled
models validates the recording; it does not convert their labels into hidden
egg evidence.

## Supporting records

- [Exact implemented results and source/artifact hashes](results/2026-11-07-implemented.json)
- [Test ledger](../../examples/our_logger/TEST_RUNS.md)
- [Current logging design](../../docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md)
- [Current log format](../../examples/our_logger/RUN3.md)
- [Historical recording-decision controls](DECISIONS.md)
- [Historical candidate evidence](../../submissions/egg-hunt-nov6/CANDIDATES.md)
- [Egg-hunting playbook](../../docs/egg-hunting-playbook.md)
