# Round 1 burndown list

Updated 2026-11-10 (Central Time). Tracks the A4 starter / A2 feature integration
and remaining Round 1 preparation discussed with Karmanyaah Malhotra.

Our submission is `examples/a4_switch/`, built by `make program` into
`submission/switch.wasm`. Edit its local `src/policy.rs` for routing policy.
`a4_starter` is the supplied comparison baseline; `our_switch` is the A2
reference; `a4_tier1` is the simulator's Tier-1 program, not our submission.

## Completed integration

| Done | Feature | Current implementation / evidence |
|---|---|---|
| [x] | Self-contained submission source | Local policy and LSA modules; no imports from the two reference examples |
| [x] | A4 topology and own-prefix forwarding | Uses platform-supplied `input.a4` topology, prefixes and selected routes |
| [x] | Peering and ordinary transit policy | Customer > peer > provider > Tier-1; exports own/customer routes broadly and other eligible routes only to transit customers |
| [x] | Exit selection | Internal hop distance plus neighbour MED; Tier-1 default where no specific route applies |
| [x] | Five DRR queues | Control, Trading, Calls drain each visit; Web and Video share remaining service equally; not strict preemptive priority |
| [x] | A4 packet classification | Explicit queue selection from DSCP, replacing A2 sender-law/small-versus-big classes |
| [x] | Hardware-aware buffer allocation | Queue caps derive from the switch's A4 byte budget |
| [x] | Internal failure detection/recovery | 50 ms hellos; silent for over 200 ms means down; recovery restores routes |
| [x] | Internal LSA propagation | Sequence-numbered flooding and periodic refresh; no discovery across AS borders |
| [x] | Backup transit forwarding | Backup routes and MED support forwarding between a buyer's separated towns |
| [x] | Build and unit validation after consolidation | `make test`: 66 passed; `make program`: successful |

Ordinary transit needs an active signed agreement and matching payment terms;
no additional switch implementation is needed to enable it. The platform never
exports Tier-1-learned routes to transit customers.

## Remaining work, in priority order

| Done | Priority | Task | Completion criterion |
|---|---|---|---|
| [ ] | Before upload | Run practice against the consolidated artifact | Healthy and landslide runs complete with no stopped programs or policy/settlement failures; retain results and artifact hash |
| [ ] | Before cutoff | Manually upload the intended WASM and verify acceptance | Website identifies the intended version and its dry run passed; local build success alone is insufficient |
| [ ] | Before cutoff | Manually verify agreement status in each world | Confirm signed/starting agreements and distinguish pending offers; the earlier screenshot is not a live status check |
| [ ] | Next validation | Add ordinary-transit buyer and seller practice cases | Verify route exports, forwarding, and settlement direction/amount; cover customer traffic toward a provider's peer |
| [ ] | Next implementation | Detect IXP / external border failures | Fail over and recover without assuming another team's switch speaks our hello protocol |
| [ ] | Next tuning | Tune queue weights and buffer caps | Compare utility and per-class delivery under healthy, overloaded and failure scenarios; preserve control liveness |
| [ ] | Broader coverage | Expand backup and hardware scenarios | Exercise more failure combinations, seller behavior, and purchased hardware configurations |

The implementation/tuning items are improvements, not prerequisites for the
existing peering/transit code to run. Keep a passing submission available while
testing changes. Website actions are manual under R34.

## Optional A2 features requiring redesign

| Feature | Why it is not copied directly | Work needed before enabling |
|---|---|---|
| Per-customer/per-port fair-rate policing | A4 does not provide A2 customer rate requests/contracts | Define A4 source identities, allocation objective, and measurement/control mechanism; test utility impact |
| Green guaranteed-share marking | Its guarantee depends on A2's calculated customer shares | Design and validate the policer first; preserve A4 class semantics |
| Dynamic customer-prefix discovery | A4 already supplies prefixes and inter-AS routes | No port planned; use platform data |

## Validation boundary

The earlier integrated artifact passed 16 practice runs across eight scenarios
and 75 tests including hardware/settlement integration tests. Queue changes
improved utility in five of eight scenarios but reduced aggregate home on-time
delivery in all eight. See the [submission README](../examples/a4_switch/README.md)
for the measured results. Those practice results predate source consolidation;
the consolidated build has passed the 66 switch tests but has not yet rerun the
practice suite. No live upload or dry-run acceptance has been verified here.

Local `rules.json` remains marked provisional. Check current course notices and
website values manually rather than treating this note as the frozen rule book.
