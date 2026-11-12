# Queue and mixed-peer benchmark

`queue_bench.py` runs actual switch WASMs through the unmodified local A4
simulator. This is a workload/strategy benchmark, not a guarantee about hidden
rounds or an assertion that our queues always beat FIFO.

Build simulator, starter, Tier-1, peering, backup and transit binaries first:

```sh
make practice-programs
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path examples/settlements/transit/Cargo.toml
python3 examples/a4_switch/queue_bench.py
```

The default sweep compares `submission/switch.wasm` against the supplied
starter in eight scenarios at 0.5x, 1x, 1.5x and 2x demand: 64 runs. Each uses
the full 10-second practice world. It takes several minutes. Results, exact
worlds, full statements, run diagnostics and hashed WASM snapshots go under
`examples/a4_switch/target/queue-bench/`, which is ignored by Git.

Use `--baseline OLD.wasm --candidate NEW.wasm --peer FIXED_PEER.wasm` for a
controlled change. The peer binary stays fixed between baseline and candidate:
only AS 1 changes. By default the peer binary is the candidate snapshot. AS 2
and AS 4 use the supplied FIFO starter; AS 3 uses the selected fixed peer. The
starter does not implement our hello protocol. This is synthetic heterogeneous
competition, not a claim about particular classmates' implementations.

| Scenario | What it exercises |
|---|---|
| `tier1` | No agreements; congestion and paid Tier-1 traffic |
| `tier1-landslide` | Same, with the supplied crossing outage |
| `mixed-peers` | AS 1 peers with FIFO AS 2/4 and the selected AS 3 |
| `mixed-peers-landslide` | Same neighbors, with a crossing outage |
| `transit-buyer` | AS 1 buys from AS 3; provider peers with FIFO AS 5 |
| `transit-seller` | FIFO AS 2 buys from AS 1; seller peers with AS 3 and FIFO AS 5 |
| `backup-mixed-landslide` | Mixed peerings plus opposite-pass AS 3 backup |
| `calls-heavy-mixed-peers` | Double every Calls source's offered rate; other traffic unchanged |

Select cases, loads and independent traffic seeds:

```sh
python3 examples/a4_switch/queue_bench.py --cases mixed-peers,transit-seller --loads 1,2 --seeds 0,17 --out examples/a4_switch/target/queue-check
```

Checks cover simulator exit, zero stopped programs, settled routes, no policy
fallback/settlement failure, finite nonnegative traffic volumes, and reciprocal
settlement accounting. Summary rows retain utility, Tier-1 cost, homes/company
revenues, each company's q, and offered/on-time volumes by class. Packet loss
or a lower utility is a result to inspect, not automatically a test failure.
The A4 statement estimates destination offered traffic using uniform splitting;
random destinations mean q or on-time/offered can slightly exceed one. The
benchmark intentionally does not reject those legitimate estimator outcomes.

## Queue-only tuning

`--tune` builds three temporary source copies under the output directory, with
only queue caps/weights changed. Their normal 12,500-byte-port settings are:

| Variant | Control/Trading/Calls/Web/Video caps (packets) | Web/Video weights |
|---|---|---|
| Existing defaults | 1 / 2 / 2 / 3 / 3 | 1 / 1 |
| `balanced12` | 1 / 1 / 2 / 4 / 4 | 1 / 1 |
| `calls12` | 1 / 1 / 3 / 3 / 4 | 1 / 1 |
| `video12` | 1 / 1 / 2 / 3 / 5 | 1 / 2 |

All first-three queue weights remain `u32::MAX`; extra buffer capacity in
the experimental variants is divided between Web and Video. These temporary
variants assume normal A4 buffers (at least 12,500 bytes), retain the source's
`specs(queue_bytes: u64)` interface, and are experiments, not submissions.
The helper copies source and preserves Cargo.lock dependencies. `--source DIR`
can point to a saved source snapshot when testing an older binary.

## Measured queue-only screen, 2026-11-10

The pre-border-failover switch snapshot was
`5f52672b167a2b6710888f271f1f6ba1f369f5bb092b9f6e268c687c3234c52b`.
That same snapshot ran at AS 3 in all comparisons. Seed 0, load 1, 10 seconds:

| Scenario | Existing defaults | balanced12 | calls12 | video12 |
|---|---:|---:|---:|---:|
| Tier-1 | -0.48 | -6.10 | -5.48 | -15.08 |
| Mixed peers | 1838.98 | 1831.14 | 1832.38 | 1829.54 |
| Mixed peers + landslide | 1535.14 | 1528.17 | 1529.38 | 1522.49 |
| Transit seller | 1438.18 | 1429.90 | 1430.17 | 1426.11 |

All 20 runs completed without program/policy/settlement failures (the unchanged
candidate was also rerun as a deterministic control). Zoom q was unchanged by
these cap/weight variants. Filling the spare buffer slot or favoring Video did
not improve utility in this screen, so it does not justify changing defaults.
Results are saved in `target/queue-screen/summary.json` with full statements.
An independent seed-17 comparison retained the same direction: existing
defaults beat `balanced12` by $4.96 in mixed peering and $8.03 as transit seller
(four more successful runs, `target/queue-seed17/summary.json`).

The separate load sweep compares the old integrated switch with FIFO while
holding the same mixed peers fixed. It includes regressions: at load 2, Tier-1
utility was 313.28 for FIFO versus 173.18 for the old integrated switch, and
mixed-peering utility was 3037.10 versus 2843.30. Conversely, load 1.5 transit
seller utility improved from 1742.05 to 1798.47. Keep these tradeoffs visible;
successful execution alone is not evidence of superior scheduling.
All 48 load-sweep runs completed: across 24 paired conditions the old integrated
switch won 9, tied 1 and lost 14, with mean utility difference -$43.65. These
measure the pre-border-failover artifact, not later submission changes.

A2's original per-customer green guarantee depends on known requested rates.
A4 does not supply those contracts. Any source policer needs an explicit new
allocation policy and its own controlled congestion/fairness experiments;
these results do not validate an unchanged A2 policer or a guaranteed share.

Final default and experimental fairness comparisons are recorded in
[VALIDATION.md](VALIDATION.md), with exact artifact hashes and measured utility.
