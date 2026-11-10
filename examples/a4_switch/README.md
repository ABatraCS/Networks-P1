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
  The LSA codec was copied from `our_switch`. Hellos run every 50 ms;
  an internal neighbour silent for over 200 ms is down. State is refreshed
  every 500 ms and on failures/recovery, so access switches learn failures
  elsewhere in the AS. Control traffic stays on known internal links.
- A4's route-table diff helper, preserving unchanged entries and replacing
  stale routes when topology changes. Every data packet explicitly selects
  a class queue so another switch's metadata cannot choose it accidentally.

## Feature integration and remaining work

`a4_switch/src/` contains the complete submission implementation, including
local `policy.rs` and `lsa.rs` copies. It no longer imports source files from
the two reference examples. `a4_starter` stays the supplied comparison baseline;
`our_switch` stays the A2 reference. Build the integrated program with `make program`.

| Feature | Integration in `a4_switch` | Remaining work |
|---|---|---|
| A4 topology, own prefixes, offered routes | Integrated in `lib.rs` / `router.rs` | None for the basic merge |
| Peering and transit ranking/export | Integrated in local `policy.rs` | Add ordinary-transit buyer/seller practice cases; peering and backup already have cases |
| Forwarding and exit selection | Integrated; internal distance plus MED | Optional congestion/cost-aware exit strategy |
| Five DRR queues | A2 mechanism adapted to control, Trading, Calls, Web, Video | Tune against A4 utility; not strict preemptive priority |
| Packet classification | A4 DSCP replaces A2 sender-law/small-versus-big classification | No direct A2 classification port needed |
| Buffer allocation | Derived from the switch's A4 byte budget | Evaluate class caps under heavy load and hardware upgrades |
| Hello detection and recovery | Integrated for internal links | None for the basic internal-link merge |
| Sequence-numbered LSA flooding | Integrated; local A2 codec, internal links only | None for the basic merge |
| Backup transit failover | Integrated with backup routes and MED | More failure combinations and third-party seller behavior |
| Hardware-supplied topology/buffers | Read from A4 init; microwave/buffer practice case exists | Broaden hardware scenario coverage |
| A2 per-customer/per-port fair-rate policer | Not enabled | Requires A4 source identities and a new allocation objective; A2 customer asks are absent |
| A2 green guaranteed-share marking | Not enabled | Depends on the redesigned policer; cannot copy A2 guarantees unchanged |
| A2 dynamic customer-prefix discovery | Replaced by platform-supplied A4 prefixes | None; do not rediscover or export arbitrary prefixes |
| IXP / external border failure detection | Missing | Design detection that does not assume peers speak our hello protocol |

The remaining behavior changes are separate from consolidating the source.
Priority: ordinary-transit validation, then border failover, then queue tuning.
Per-source policing is an optional strategy change, not a prerequisite for
peering or transit support.

Consolidation checked on 2026-11-10: `make test` passed all 66 switch tests
and `make program` rebuilt `submission/switch.wasm`. Policy and LSA behavior
were preserved; only module locations changed. Practice results below refer
to the earlier artifact, not a fresh practice run of this build.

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
