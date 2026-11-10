# A4 default submission

This combines the supplied A4 template with our A2 switch from
[PR #12](https://github.com/ABatraCS/Networks-P1/pull/12). It is the starting
point for our submission; `examples/a4_starter` remains the supplied baseline.

From the repository root:

```sh
make program     # builds submission/switch.wasm for manual upload
make test        # A4 behavior tests and the original A2 switch tests
make practice    # builds prerequisites; compares starter and candidate
```

The website submission is `submission/switch.wasm`. Upload it manually and
check that the website's dry run passes before the cutoff.

## What carries over

- A4's agreement-selected routes and unchanged Gao-Rexford policy. Local
  routes take precedence; exits minimize internal hops plus the neighbour's
  MED. Backup routes carry unreachable own prefixes during a partition;
  the Tier-1 default remains available when no specific route is reachable.
- A2's fixed five-queue DRR approach, mapped to A4: control, Trading, Calls,
  Web, Video. The first three drain each visit; Web and Video split the
  remaining service equally. Queue caps derive from `input.a4.queue_bytes`,
  including buffer upgrades, rather than A2's fixed shared pool.
- A2's hello timeout, sequence-numbered LSA flooding, and route updates.
  The LSA codec is reused directly from `our_switch`. Hellos run every 50 ms;
  an internal neighbour silent for over 200 ms is down. State is refreshed
  every 500 ms and on failures/recovery, so access switches learn failures
  elsewhere in the AS. Control traffic stays on known internal links.
- A4's route-table diff helper, preserving unchanged entries and replacing
  stale routes when topology changes. Every data packet explicitly selects
  a class queue so another switch's metadata cannot choose it accidentally.

## Scope and limits

A4 supplies DSCP classes and offered routes, not A2's AIMD/rate-matching
customer contracts or requested rates. The A2 per-customer fair-rate policer
and green marker are therefore not enabled. Class queues prioritize latency;
they do not guarantee fairness between individual sources within a class.

Internal failures and recovery are detected. IXP and other border-link
failures are not detected: an external peer is not required to answer our
hello protocol. Backup sellers must actually forward traffic to the buyer's
other town; the practice backup scenario runs this program at the seller.
Routes are still limited to those selected by the platform before the round.

## Validation

`practice.py` compares AS 1 against the supplied starter in eight scenarios:
small and full rings with Tier-1 only, each healthy and with the landslide;
small-ring peerings with AS 3 and AS 4, healthy and with the landslide;
backup transit through opposite-pass AS 3 with the landslide; and full-ring
microwave hardware with a buffer upgrade and far-side peerings.

Every run checks for stopped programs, policy fallback, unsettled routes,
and settlement failures. Statements, stdout/stderr logs, generated world
files, and `summary.json` are under `target/practice/`. These use the kit's
traffic and starter neighbours; their utilities are not season scores or
predictions for the live game.

## Verified local results (2026-11-09)

All 75 tests passed: 11 A4 switch tests, 55 imported A2 tests, and 9
existing A4 hardware/settlement integration tests. The integration command was:

```sh
cargo test --release --test a4_hardware --test a4_settle
```

The final artifact also passed all 16 practice comparisons with zero stopped
programs, policy failures, unsettled routes, or settlement failures. It has
no WASM imports and exports both the switch handlers and routing policy.

| Scenario | Starter utility | Our utility | Starter home on time | Our home on time |
|---|---:|---:|---:|---:|
| practice-tier1-healthy | $-40.76 | $-11.14 | 68.2% | 67.7% |
| practice-tier1-landslide | $-197.83 | $-167.80 | 67.4% | 66.7% |
| full-tier1-healthy | $1.20 | $5.94 | 67.7% | 67.2% |
| full-tier1-landslide | $-155.99 | $-156.19 | 66.8% | 66.0% |
| practice-peers-healthy | $1246.96 | $1268.53 | 80.4% | 78.7% |
| practice-peers-landslide | $1049.15 | $1033.93 | 77.9% | 75.5% |
| practice-backup-landslide | $185.80 | $302.12 | 70.6% | 70.4% |
| full-microwave-healthy | $683.85 | $683.12 | 70.6% | 70.0% |

This is a tested starting point, not an across-the-board performance win.
Utility improved in five of eight scenarios; the largest regression was
$15.22 in the peering-plus-landslide scenario. Aggregate home on-time
delivery decreased in every scenario. Queue weights, buffer allocation,
and border failure detection remain useful areas for later work.

Artifact: 136,055 bytes. SHA-256:
`1cd61747ce19fb1860b2e3cad2cb9f8c1a7bcf0b76e52f661f10f25694a942ce`. Rebuilding after changes produces a new artifact.
