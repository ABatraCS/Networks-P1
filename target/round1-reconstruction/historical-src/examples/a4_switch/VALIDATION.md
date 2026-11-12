# Local validation — 2026-11-10

All results below are local simulator evidence. No live upload, website dry run,
agreement status or hidden-round score was verified. Three parallel test agents
covered transit/ingress guards, failures/fairness, and queue/control stress.

## Final artifacts

- `submission/switch.wasm`: 199,139 bytes; SHA-256
  `75e0adca18ebc3bacd798518750ebbd062ad30ddefe3fa6d5afe9945722ec27e`.
- `submission/switch-fairness-experimental.wasm`: 237,628 bytes; SHA-256
  `ffeb307f3b4285c52b577946060d4ff247d6a67b08ff5aa5215ad3ef8f67d46a`.

The default uses four pipeline stages. The optional fairness build uses eight;
its largest stage has 56 instructions. Both were loaded and executed by the
simulator/TinyVM tests. Compiled artifacts and raw simulation output stay ignored.

## Tests

| Suite | Passed | Evidence / command |
|---|---:|---|
| Default A4 native | 22 | `make test` (includes border state and budget regression tests) |
| Original A2 native | 55 | `make test` |
| Actual-WASM transit | 4 | `--test a4_transit_realistic` |
| Actual-WASM failures/hardware scenarios | 5 | `--test a4_failures_realistic` |
| Default emitted pipeline guards | 4 | `--test a4_probe_guard` |
| Actual-WASM controller stress | 3 | `--test a4_border_stress` |
| Existing hardware + settlement integration | 9 | `--test a4_hardware --test a4_settle` |
| Experimental native | 25 | Includes the 22 default cases plus 3 fairness cases |
| Experimental emitted pipeline fairness | 4 | `--test a4_fairness` |
| Experimental pipeline guards | 4 | Same ingress/probe suite against experimental artifact |

The default therefore passed 77 native tests plus 25 integration/pipeline/controller
tests. Experimental counts overlap default behavior and are not additional unique
test designs. Reproduce with `make test`, `make test-realistic`, `make test-fairness`.
Final runs used frozen/overridden artifact paths to avoid rebuild races.

Transit evidence is under repository `target/a4-transit-realistic/31-1794295325965131287/`:
selected routes, packet paths, worlds, statements, settlement inputs and candidate
bytes. Buyer/seller tests cover correct/capped charges, unsigned ports, no peer
route leak, a provider's peer, selective export and a blackhole that still bills.

Failure tests verify actual delivery and route replacement/restoration with FIFO
and DRR peers; quiet IXP outages remove all AppTick events to prove detection does
not depend on customer traffic. They also cover pass/second-cable failure, repair,
different backup sellers, microwave hardware and agreement gating.

Stress callbacks test the 8 KB burst + 8 KB/s injection bound and retention of
route/timer actions under status floods. Other cases cover 129 probe targets and
24-port hello service. A native regression repeatedly admits only one of eight
scheduled probes across 128 jobs: each receives service, and bookkeeping remains
bounded. Callback stress is not a claim about end-to-end physical delivery.

## Controlled default change comparison

Fixed pre-change DRR peer, seed 0, ten-second worlds; only AS 1 changes from
pre-border build `5f52672b167a2b6710888f271f1f6ba1f369f5bb092b9f6e268c687c3234c52b`
to the final default above. All 16 runs passed execution/accounting checks.

| Scenario | Load | Before utility | Final utility |
|---|---:|---:|---:|
| mixed-peers | 1 | $1838.98 | $1838.98 |
| mixed-peers | 2 | $2843.30 | $2843.30 |
| mixed-peers-landslide | 1 | $1535.14 | $1535.14 |
| mixed-peers-landslide | 2 | $2390.32 | $2390.32 |
| transit-buyer | 1 | $988.91 | $988.91 |
| transit-buyer | 2 | $1404.41 | $1404.41 |
| transit-seller | 1 | $1438.18 | $1438.18 |
| transit-seller | 2 | $2230.44 | $2230.44 |

Utilities matched in these eight paired conditions. This does not prove zero
overhead in all worlds; the targeted outage tests, rather than this comparison,
establish the new failure behavior. Full evidence and hashed snapshots:
`target/final-change-bench/` inside this example.

## Experimental fairness decision

Fixed final-default DRR peer, seed 0, ten seconds. All eight runs completed with
no program/policy/settlement failures, but the strategy reduced utility in every
paired condition. Keep `source-fairness` **OFF** in the default submission.

| Scenario | Load | Default utility | Fairness utility | Difference |
|---|---:|---:|---:|---:|
| mixed-peers | 1 | $1838.98 | $1385.02 | $-453.97 |
| mixed-peers | 2 | $2843.30 | $2499.10 | $-344.20 |
| transit-seller | 1 | $1438.18 | $973.70 | $-464.48 |
| transit-seller | 2 | $2230.44 | $1837.26 | $-393.18 |

Zoom q was unchanged in all four pairs. Static prefix shares can discard useful
bulk traffic and leave idle allocations unused; these results do not establish
A2-style guaranteed service. Full per-class/company metrics and snapshots:
`target/final-fairness-bench/` inside this example.

The earlier 72 distinct queue/traffic experiments (plus four deterministic
candidate repeats) are recorded in [queue_bench.md](queue_bench.md). They use
the pre-border artifact and support retaining the default queue caps/weights.
They include losses against FIFO, not a universal improvement claim.

## Final starter comparison

`python3 examples/a4_switch/practice.py` completed all 16 runs with zero stopped
programs, policy failures, unsettled routes or settlement failures.

| Scenario | Starter utility | Final utility | Starter home on time | Final home on time |
|---|---:|---:|---:|---:|
| practice-tier1-healthy | $-40.76 | $-11.14 | 68.2% | 67.7% |
| practice-tier1-landslide | $-197.83 | $-167.80 | 67.4% | 66.7% |
| full-tier1-healthy | $1.20 | $5.94 | 67.7% | 67.2% |
| full-tier1-landslide | $-155.99 | $-156.19 | 66.8% | 66.0% |
| practice-peers-healthy | $1246.96 | $1268.53 | 80.4% | 78.7% |
| practice-peers-landslide | $1049.15 | $1033.93 | 77.9% | 75.5% |
| practice-backup-landslide | $185.80 | $302.39 | 70.6% | 70.4% |
| full-microwave-healthy | $683.85 | $683.12 | 70.6% | 70.0% |

The final default improves utility in five of eight scenarios but reduces
aggregate home on-time delivery in all eight. This is a tested starting point,
not an across-the-board scheduling win. Evidence: `target/practice/` inside this
example, including `artifact.json`, statements, world files and logs.
