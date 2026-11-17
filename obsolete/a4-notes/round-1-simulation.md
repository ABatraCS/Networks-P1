# Round 1 simulation reconstruction

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Created November 11, 2026. Read all three local A4 PDFs in full, `rules.json`,
the API guide, repository/submission READMEs, and decoded all four original
Round 1 switch logs. No game website interaction occurred.

**Delivered:** an executable offline reconstruction of all four worlds, with
exact observed own-switch/border/route initialization, estimated failures, and
explicit alternatives for the unseen networks. This is not an exact replay.
Use it for matched comparisons and sensitivity checks; the missing inputs below
prevent an authoritative prediction of utility or score.

Run instructions: [tools/a4_round1/README.md](../../tools/a4_round1/README.md).
Generator: [sim.py](../../tools/a4_round1/sim.py).

## Sources and recovered facts

Primary sources:

- [Assignment and rule book](../../CS356-A4-Handout-2026-11-07.pdf), including Sections 3, 8, and 12.
- [Hardware handout](../../CS356-A4-Hardware-Handout-2026-11-07.pdf), especially Tables 1–2.
- [Website guide](../../a4-website-guide.pdf), especially the Results/download descriptions.
- [Local numerical rules](../../rules.json): **still marked provisional**.
- [API guide](../../docs/a4-api-guide.md), [full-ring world](../../worlds/practice/full.toml),
  and the actual simulator implementation in `src/a4/mod.rs` and `src/world.rs`.
- Original [Round 1 downloads](../../runs/a4-r1/): four statements and four logs.
  The pre-existing [Round 1 review](../../a4-notes/round-1-review.md) was orientation; the
  reconstruction uses the original files directly.

All four logs decode successfully as diary format 5, build tag `11101941`.
They have headers from four switches per AS, records through 9502 ms, no
reported log-full/cut records, and no omitted-record rows in the decoded
coverage table. That establishes clean decoding of the retained telemetry,
not complete packet observation. The four 500 ms selfchecks in every world
say `counters_seen=0`; sampled trace replies did work.

| World | Our AS | Observed peer ASes | Other relationship | Actual utility |
|---|---:|---|---|---:|
| W1 | 5 | 3, 4, 6, 7, 8, 10 | Tier-1 | $1,502.88 |
| W2 | 29 | 3, 4, 26, 28, 30, 31, 32 | Tier-1 | $1,475.31 |
| W3 | 13 | 10, 11, 12, 15, 16, 18, 19 | Tier-1 | $1,596.11 |
| W4 | 13 | 10, 11, 12, 14, 15, 16, 18, 20 | AS 19 is our transit customer; Tier-1 | $2,275.41 |

W4 has **nine distinct non-Tier-1 neighbors total: eight peers and one
customer**. Its statement records $79.12 received from AS 19. A neighbor's
routing label does not reveal all signed settlement programs or terms.

Every logged specific AS path is a single-hop neighbor path, plus the Tier-1
default. There is no observed multi-hop customer cone to reconstruct.

### Topology and physical parameters

The PDF's conceptual seven-switch AS differs from the supplied implementation
and the live diary: the latter have four switches (`10a+1` through `10a+4`).
The reconstruction follows that implementation and the observed IDs. It keeps
32 ASes and the Tier-1 switch, 129 switches total.

The stock full-ring file includes unsigned physical neighbor links. The live
diary instead has compact port numbering for active connections. Removing
unsigned links while preserving link order reproduces the live ports exactly.
For example, W1 switch 51 ports 0–7 lead to switches
`53, 52, 1000, 32, 42, 61, 71, 81` respectively. Its AS 4 border is port 4;
the unmodified full-ring port number would be wrong.

The helper executes the actual WASM policies and simulator initialization and
compares the complete own switch list, border switch/port/AS/relationship tuples,
and offered prefix/exit/relationship/AS-path tuples against the original logs.
All tested scenarios match. The leading switch's reported 12,500-byte queue
budget also matches. Internal hello delays near 6 and 10 ms, and border RTTs
near 2 ms, support the supplied link latencies. Port capacities, unlogged
per-switch queue budgets, MEDs, and exact own-prefix attachment details remain
inherited from the kit, not recovered in full from these logs.

The default is a 10-second workload at `mb_scale=0.1`, 1000-byte packets, with
the full-ring source rates and destination lists. Offered volumes and 9.5-second
snapshots support that choice; the official run metadata is absent. Preserve
the scale: converting to unscaled real rates changes packet serialization and
burst/queue behavior, even if the reported money is rescaled.

## Outages: observation versus estimate

| World / link | Local down alarm | Local recovery | Modeled physical interval |
|---|---:|---:|---:|
| W1, 51–42 (AS 4 border) | 2700 ms | 4009 ms | 2000–4000 ms |
| W1, 51–52 (our crossing) | 3400 ms | 5011 ms | 3200–5000 ms |
| W2, 291–292 (our crossing) | 7802 ms | 9412 ms | 7600–9400 ms |
| W3, 131–161 (AS 16 border) | 2700 ms | 4009 ms | 2000–4000 ms |
| W4, own links | No local down records | — | None in the local-alarm model |

The fourth column is an estimate based on 200 ms hello / 750 ms border
timeouts, the 50 ms cadence, and approximate reply delay, rounded to 100 ms.
**Alarm durations are not physical outage durations.** Congestion can also
cause probe silence. Duplicate reports from opposite crossing ends and status
propagation are not counted as additional failures.

The `grouped` alternative adds the pass-mate's crossing (AS 6 in W1, AS 30 in
W2), and treats each border alarm as a failure of the remote peer's whole IXP
port. The original logs do not establish those causes conclusively.

There is additional evidence of remote failures in the sampled trace results:

| World | Remote ASes with sampled `link_down` drops |
|---|---|
| W1 | 3, 4 |
| W2 | 28, 30 |
| W3 | 18 |
| W4 | 12, 15, 16, 19, 20 |

Thus W4 was **not shown to be failure-free**. Only our own liveness detectors
had no down records. Samples name the dropping switch, not the failed output
port or full outage interval. The separately generated `sampled` hypothesis
adds remote crossing failures over coarse report windows. It is deliberately
low-confidence and is not selected merely because its utility looks closer.

## Validation and measured fit

Completed **20 full simulations**: 4 worlds × 2 background agreement models ×
2 local failure interpretations, plus 4 mesh-background sampled-remote scenarios.
All completed 10 simulated seconds with zero stopped programs, no failed
policies or settlements, and settled routes. All initial border/route snapshots
matched their source logs. Five regression tests check compact port numbering,
preservation of missing agreements, transit payment direction, remote-port
failure scope, and deduplication of crossing alarms.

The default candidate is rebuilt from committed revision `e69c860`, with build
tag `11101941`, without the working tree's home-Tier-1 filter. Its binary hash
is recorded. The uploaded Round 1 binary/hash is absent, so this is a source
reconstruction, not a verified bit-identical copy.

The following results use seed 0 and the supplied starter in other ASes.
"Mesh" adds peerings among all physically neighboring other ASes. "Sparse"
includes only our observed agreements. Neither assumption is asserted to be
the true external network.

| World | Actual utility | Mesh, isolated | Mesh, grouped | Mesh, sampled remote | Sparse, isolated |
|---|---:|---:|---:|---:|---:|
| W1 | $1,502.88 | $1,308.26 | $1,309.90 | $1,300.86 | $2,530.77 |
| W2 | $1,475.31 | $1,486.18 | $1,479.64 | $1,475.31 | $2,693.76 |
| W3 | $1,596.11 | $1,111.01 | $1,170.14 | $1,168.62 | $2,314.70 |
| W4 | $2,275.41 | $1,876.88 | $1,876.88 | $1,873.60 | $2,974.03 |

W4 simulations in this table intentionally use zero transit price because the
actual signed terms are missing. The separately labeled conditional results
can hold its $79.12 receipt fixed; inventing a price to force that payment would
misrepresent the evidence.

Mesh-model Tier-1 volume differs from the live statements by approximately
**+5.6%, −0.2%, +1.6%, +5.5%** in W1–W4. Default seed-0 offered class volumes
are within about 5% of each observed class, mostly much closer. The discrepancy
is larger for Calls because there are relatively few packets. A local scan of
seeds 0–32 found no seed reproducing all observed class totals; no approximate
seed was promoted to "recovered". The fast source-only calculation was checked
against the complete seed-0 run for all 32 ASes.

**Matching utility is insufficient.** W2's sampled-remote scenario differs from
actual utility by just $0.0057, but its Calls home revenue is $1,005.20 versus
$862.40 observed, and its Zoom q is 0.942 versus 0.833. Underestimated company
payments offset overestimated home revenue. This is a coincidental match, not
validation of the hidden traffic or failure schedule.

Most of the sparse-versus-mesh utility difference comes from changes in the
other ASes' competition for company contracts. The JSON comparison also reports
a diagnostic that fixes their combined q² at the value implied by the real
statement. That conditional utility is about $1,492 / $1,864 / $1,784 / $2,335
for the four mesh-isolated runs. It is useful for separating competition effects
from our delivery performance, but is not a counterfactual game result.

Evidence: [baseline comparisons](../../target/round1-reconstruction/comparison.json),
[sampled-remote comparisons](../../target/round1-reconstruction-sampled/comparison.json),
[baseline manifest](../../target/round1-reconstruction/manifest.json),
[decoded evidence](../../target/round1-reconstruction/evidence.json),
[traffic seed check](../../target/round1-reconstruction/traffic-seed-check.json).
These result snapshots are archived in Git at the user's request, together with
the local downloads and historical WASMs. Build caches remain ignored. The
source tools reproduce the experiments from those downloads.

## What is missing, and why it matters

| Missing input | What the current files do provide | Consequence / useful next input |
|---|---|---|
| **Official failure list** with exact link/port/pass IDs and down/up times | Own alarms and sampled remote drop-switch IDs | Largest improvement to failure fidelity. A person can download the Round 1 failure list for each world. Alarm onset is delayed; sample disappearance does not prove recovery. |
| **Round 1 replay** | Sampled delivery/drop summaries and coarse delay bins | Needed for exact observed packet timestamps, paths, topology/link events, queue drops, and failure localization. The own-AS replay still will not expose every remote internal detail. |
| **Border meter readings and per-agreement statements** | Aggregate Tier-1 Mb and AS-level net payments | Needed for five-second, per-neighbor/direction/class loads and outcomes, transit volume, returned traffic, settlement checks. The sampling CSV's extrapolated volume is not a meter reading. |
| **Cutoff agreement snapshot**, including other teams' publicly visible deals and our signed terms | Our effective neighbor relationships and selected one-hop routes | Needed to reconstruct the background network and W4 pricing/cap/refund/program. A zero net payment does not prove a particular zero-price contract. Current agreements can differ from Round 1's. |
| **Exact uploaded switch WASM / hash**, and upload build record | Diary build tag 11101941 and committed source | Needed to identify our true baseline and resolve differences in queueing, logging, failover, or filtering. A build tag is not an integrity hash. |
| **Frozen rules / run configuration / simulator version** | Provisional rules plus local kit and observed buffer/latency evidence | Needed to confirm duration, mb_scale, capacities, targets, pricing, internal layout and harness behavior. A person can provide a downloaded frozen rules copy and course notices. |
| **Traffic seed or original source trace** and exact source configuration | Aggregate offered/on-time class volumes; sampled outcomes | Needed for packet-for-packet repeatability. W3 and W4 have identical offered totals at the same AS, suggesting a shared traffic draw/configuration, but not proving a seed or all source traces. |
| **Other teams' internal programs/policies/queues and exact routes** | Only our selected routes and behavior visible through traces | Fundamentally unavailable under ordinary observation; use sensitivity models. Do not obtain or share other teams' switch programs. Public agreements and permissible own-border evidence can constrain behavior without recovering their code. |
| **Other sector-mates' individual company q values** | Our q and payment imply the aggregate of their q² under the stated formula | Individual rivals and their response to our changes remain unknown. This is why one can match packet delivery yet miss company revenue badly. |
| **Exact per-port counters, occupancies, and complete packet samples** | `counters_seen=0` at the selfchecks; queue-drop deltas and sampled traces | Cannot infer full traffic matrices, queue schedules, or occupancy/burst distributions. Trace samples are not independent full-traffic counters and can observe a packet from multiple switches. |
| **Floor/par reference configurations** | Their scalar utilities are in each real statement | Cannot reproduce the official normalization under a changed synthetic world. Compare utility/components; do not reuse live floor/par as a claimed synthetic score. |

The first practical additions are the **four failure lists, four replays,
border meters, and our Round 1 signed-agreement details and WASM**. These must be
downloaded by a person and placed locally. Even with them, other teams' hidden
behavior remains a modeling uncertainty.

One subtle limit: the local statement implementation computes offered traffic
by spreading each source's generated count fractionally over its destination
list, while delivered counts use actual packets. W4 Calls on-time Mb (29.28)
slightly exceeds offered Mb (29.22); that is consistent with this accounting
method and should not be "fixed" by changing the traffic rates to fit a ratio.

## Using the environment responsibly

Compare baseline and candidate with the same seed, world, failure interpretation,
and external program/agreements. Inspect home revenue, company q, Tier-1 Mb,
and settlement terms separately. Keep at least the sparse/mesh sensitivity and
multiple seeds for a substantive optimization. The close local W2 total is
specifically not evidence that the hidden world has been recovered.
