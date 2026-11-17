# Round 1 burndown list

Plan disposition: [consolidated retired plans](../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Updated 2026-11-10 (Central Time). Implements the A4/A2 feature merge requested
by Karmanyaah Malhotra, with realistic tests against different local peers.

Default: `examples/a4_switch/`, built by `make program` into
`submission/switch.wasm`. Routing policy lives in its local `src/policy.rs`.
`a4_starter` is the supplied baseline; `our_switch` is the A2 reference;
`a4_tier1` is the simulator's Tier-1 program, not our submission.

## Implementation and coverage

| Done | Item | Implementation / evidence |
|---|---|---|
| [x] | Self-contained A4/A2 merge | Local policy, LSA codec, queues and forwarding modules |
| [x] | Peering and ordinary transit | Agreement-selected routes; customer > peer > provider > Tier-1; export restrictions retained |
| [x] | Transit buyer/seller tests | Actual WASM, delivery paths, provider's peer, exact/capped settlement, unsigned-link exclusion and no peer-to-peer leak |
| [x] | Heterogeneous peer tests | Supplied FIFO, our DRR, selective-export provider and blackholing provider |
| [x] | Five class queues and hardware-aware buffers | A4 DSCP classes; control/Trading/Calls drain each visit, Web/Video equal residual weight |
| [x] | Internal failure detection/recovery | Hellos, LSA flooding and route reconciliation; cadence adapts to high-degree hardware |
| [x] | Border / IXP failure detection/recovery | One-hop TTL-expiry probes through internal helpers; no peer hello dependency; silence with no helper is unknown |
| [x] | Control-plane bounds and input isolation | Injection bucket/reserves, fair probe admission, actual-ingress allowlist, metadata reset; tested under floods and many ports |
| [x] | Backup and purchased hardware coverage | Second-cable failure, pass, repair crew, seller differences, microwave/buffers and agreement gating |
| [x] | Queue tuning | Multiple cap/weight variants and demand levels; measured alternatives regressed, so retain current defaults |
| [x] | A4 redesign of source policing / green queues | Optional `source-fairness` build with behavior tests and controlled practice comparisons; default OFF |
| [x] | Final validation and artifact record | Commands, final hashes, pass counts and measured results in [VALIDATION.md](../../examples/a4_switch/VALIDATION.md) |

## Remaining manual actions

| Done | Action | Completion criterion |
|---|---|---|
| [ ] | Upload intended default WASM before cutoff | A person uploads it and verifies the website's dry run and version |
| [ ] | Verify current agreements in each world | A person confirms signed/starting agreements separately from pending offers |
| [ ] | Check current course notices / frozen values | Local `rules.json` is provisional; local files do not prove later website settings |

R34 requires manual website interaction. No upload, live dry-run acceptance or
current agreement verification is claimed by this local implementation.

## Decisions and limits

The A2 rate-request contract is absent in A4. The optional redesign uses static
source-prefix/egress allocations and weighted green queues; it is not negotiated
max-min fairness, per-IP fairness, authenticated identity or a guaranteed share.
It can waste idle capacity and remains a separate experimental artifact.
Dynamic prefix discovery is intentionally replaced by platform-supplied routes.

Border probes establish physical adjacency, not delivery promises. An advertising
blackhole can still receive transit payment. Recovery and status propagation
need working internal links and control credits; selected inter-AS routes are
not renegotiated during the round. More detail is in the
[submission README](../../examples/a4_switch/README.md).

Queue improvements are workload-dependent. Keep both utility and per-class
performance in view; a passing test or practice run is not a live-game win.
