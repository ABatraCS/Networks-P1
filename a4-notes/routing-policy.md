# Active routing-policy exceptions

Checked against [policy_rules.rs](../examples/a4_switch/src/policy_rules.rs) on
2026-11-16. This register describes source behavior. It does not confirm that
an agreement renewed or that this WASM was uploaded. The full W2 decision,
measurements and artifact history remain in the
[archived register](../obsolete/a4-notes/routing-policy.md).

| ID | Selector and behavior | Recorded status / rationale |
|---|---|---|
| W2-EXPORT-001 | Our AS29, neighbour AS19: retain its routes internally; export them to nobody, and announce only our own destinations to AS19 | User requested connectivity for our attached homes/companies, not other ASes buying transit. Nov 12 evidence concerned R2; current agreement status is unverified. |
| W1-EXPORT-001 | Our AS5: announce direct peer routes to AS1–4 to peer AS10 | Source records the forward LAN Lords swap as agreed. [Historical discussion](../obsolete/a4-notes/lanlords-w1-route-swap.md). |
| W1-EXPORT-002 | Our AS5: announce the direct peer route to AS10 to sector-0 peers AS1–4 | Source still marks this return direction **proposed, not confirmed**, although it is implemented. Do not silently turn this into a confirmed agreement. |
| MUTUAL-TRANSIT (mechanism) | `MUTUAL_TRANSIT` table, or a build with `A4_MUTUAL_TRANSIT=our_as:partner`: announce every route we use to that partner | **No partner agreed; table empty, default build unchanged.** For [mutual transit files](../examples/agreements/mutual_transit/README.md), which the game routes on the first link only. Add an entry only for a signed file, with its own ID here. |

The swap rules require a direct peer path (`as_path == [dest]`) and a peer
recipient. AS19's local-only restriction takes precedence. Ranking remains the
usual customer/peer/provider order with Tier-1 last; these are export exceptions.

## Limits and validation

- Policy input has no world or round ID. The selectors rely on our saved seat
  assignments: AS5 in W1, AS29 in W2, AS13 in both W3 and W4. They also activate
  in local tests using those AS numbers.
- Withholding an export is not a packet firewall, a backup agreement, or a
  guarantee about a neighbour's announcements and return paths.
- Policy failure falls back to the usual rule, which can lose an exception.
- Unit tests cover the rule selectors. `tests/a4_policy_exports.rs` exercises W2
  in actual WASM; `tests/a4_transit_realistic.rs` exercises W1 delivered paths.
  Test the intended current build, not an unidentified older submission binary.
- Rollback is removal of the relevant table entry plus its matching tests,
  rebuild and validation. A person handles any upload and verifies acceptance.

For a new decision, record the team's design, stable ID, selector, evidence,
local test result, rollback and separately confirmed deployment status here.
World snapshots remain historical evidence, not editable proof of an agreement.
