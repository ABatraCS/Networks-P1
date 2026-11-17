# Consolidated A4 plan

Consolidated 2026-11-16 from the old logging, site, negotiation and findings plans.
This is the single list of carried-forward work. Items below are unresolved
questions or verification tasks, not approved designs, bids or signatures.
The team's world-specific decisions remain in the harness pads.

## Verify before treating source behavior as deployed

- [ ] Identify the intended submission by hash and match it to source. The
  existing submission binary failed two current-policy transit assertions during
  cleanup; a fresh source build passed. A person separately confirms upload and
  accepted version. See [the switch README](../examples/a4_switch/README.md).
- [ ] Resolve the implemented but unconfirmed W1 return-direction swap
  (`W1-EXPORT-002`), and verify which W1/W2 agreements remain active under the
  Round 3 file system. Preserve intended behavior versus signed terms versus
  deployment status in [the policy register](routing-policy.md).
- [ ] Review current round evidence after changes: selected routes, contract
  shares, Tier-1 fees, per-party payments, failure recovery, and diary coverage.
  Retain observations and lessons for the final report. A person supplies any
  missing downloads; agents do not access the game website.

## Open analysis questions

| Work | Evidence / completion criterion | Source plan |
|---|---|---|
| Peer service and sampled measurements | Separate physical adjacency, delivery promises, downstream problems and our congestion. Compare sampled volumes with meters; quantify trace/reply-loss bias and check observed counters and run duration rather than assuming them. | [Findings](../obsolete/a4-notes/findings.md), [diary questions](../obsolete/a4-notes/log-v3-spec.md#open-questions) |
| Free versus paid peering | Compare both parties' full utility, congestion and contract shares under actual terms; byte imbalance alone is insufficient. | [Findings](../obsolete/a4-notes/findings.md#todos-in-order) |
| Far-sector routes and missing Trading delivery | Check available announcements, per-destination reach, return paths and queueing at actual prices/caps. Revalidate old latency estimates; they are not current offers. Per-class settlements remain a design question. | [Findings](../obsolete/a4-notes/findings.md), [W2 history](../obsolete/a4-notes/world-2-transit-plan.md) |
| Backup behavior under Round 3 failures | Verify the seller carries between towns, include correlated pass failures, and compare Calls delivery and full bills under storm scenarios. Historical proposed purchases/swaps are not pending instructions. | [Findings](../obsolete/a4-notes/findings.md), [Round 3 brief](../Round-3-update-agent-pickup.md) |
| Analysis completeness | Check what the current replay/Money tools cover before adding per-port utilization, delay, queue-drop, end-to-end path or round-report work. A module's existence does not prove every old requirement is complete. | [Log analysis plan](../obsolete/a4-notes/log-plan.md), [decoder](../tools/a4_replay/README.md) |
| Boundary what-if model (deferred) | Decide scope and model only after the team states a design. Validate traffic-response assumptions, available replay inputs and baseline error; separate inbound-shift scenarios. This is not a request to recreate Round 1. | [Site plan, phase 2](../obsolete/docs/superpowers/plans/2026-11-12-tools-site.md#phase-2-boundary-what-if-simulator-separate-plan) |
| Historical DSCP/accounting concern | Revalidate against current local code before making any claim; server behavior remains unknown. Retain as an investigation, not an operating technique. | [Original finding](../obsolete/a4-notes/findings.md#2026-11-09-2330-ct--packet-tags-and-scoring) |

## Retired work

Implemented scaffolding, old deadlines, A2-only designs and removed Round 1
reconstruction are reconciled in [obsolete/plans.md](../obsolete/plans.md).
Do not reopen old unchecked boxes without current evidence and an explicit task.
Source mechanics are maintained in [findings.md](findings.md); diary operation
is in [log-design.md](log-design.md).
