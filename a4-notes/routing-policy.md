# Active routing-policy exceptions

Checked against [policy_rules.rs](../examples/a4_switch/src/policy_rules.rs) on
2026-11-16. This register describes source behavior. It does not confirm that
an agreement renewed or that this WASM was uploaded. The full W2 decision,
measurements and artifact history remain in the
[archived register](../obsolete/a4-notes/routing-policy.md).

| ID | Selector and behavior | Recorded status / rationale |
|---|---|---|
| W2-EXPORT-001 | Our AS29, neighbour AS19 (`PAID_PROVIDERS`, $0.85/Mb): retain its routes internally; export them to nobody, and announce only our own destinations to AS19; except signed buyers paying >= $0.85 (SIGNED-TRANSIT) | User requested connectivity for our attached homes/companies, not other ASes buying transit. Nov 12 evidence concerned R2; current agreement status is unverified. |
| W2-EXPORT-002 | Our AS29, neighbour AS14 (RedBull, microwave cross-ring provider, file #498): same restriction as W2-EXPORT-001, and `never_resold` (no signed buyer either) | [user] 2026-11-17: we pay $0.85/Mb, so no customer's traffic may reach RedBull through us. Added before any W2 customer exists, so no effect on Round 3; deploy for Round 4. |
| W1-EXPORT-001 | Our AS5: announce direct peer routes to AS1–4 to peer AS10 | Source records the forward LAN Lords swap as agreed. [Historical discussion](../obsolete/a4-notes/lanlords-w1-route-swap.md). |
| W1-EXPORT-002 | Our AS5: announce the direct peer route to AS10 to sector-0 peers AS1–4 | Source still marks this return direction **proposed, not confirmed**, although it is implemented. Do not silently turn this into a confirmed agreement. |
| SIGNED-TRANSIT | Every seat: each sell file listed in `examples/a4_switch/signed.txt` (resolved by `build.rs` via `submission/sell/README.md`). Listed buyer = customer whatever its label (rank and exports); provider routes to it, and its routes to a provider, only if its price >= that provider's `cost_micros` in `PAID_PROVIDERS`, never for `never_resold` (RedBull) or a provider with no row. Cost rows: W2 AS19 $0.85, W2 AS14 $0.85 (never resold), W1 AS27 Network Champions $0.80 (not local-only; $0.80 assumed), W2 AS1 GPT 1 $0.65 (commented, enable if #1273 is signed) | [user] 2026-11-19: buyers with a peer file beside transit are labelled peer but billed; never advertise unprofitable transit, equal is fine; RedBull never resold. **List empty in source**: no behaviour change until a person adds a signed file. W3/W4 lines are refused unless the same AS's team in the other world is listed too or `shared-seat-ok` is written. |
| W4-EXPORT-001 | Our AS13: announce direct peer routes to AS9–12 and AS14–16 to peer AS18 (Rapid Otters) | **Round 3 only.** Rapid Otters buys transit from us in file #876 (signed by both, read 2026-11-18 02:31Z; $0.50/Mb on time, cap $300, Round 3 only; it replaced our withdrawn #873), beside signed peering #636 (Rounds 3–5). If the platform routes the pair as peers, this gives them the routes they pay for. The policy cannot see the round: **delete both W4 entries before the Round 4 cutoff unless a transit file with Rapid Otters is in force for that round**, or they and our peers get transit unpaid. Also fires in W3 (AS18 = Lucky Comets) if W3 peering #809 is signed. |
| W4-EXPORT-002 | Our AS13: announce the direct peer route to AS18 to peers AS9–12 and AS14–16 | Return direction promised in our chat to Rapid Otters (2026-11-17 19:46 CT). Round 3 only; same conditions and removal as W4-EXPORT-001. |

The swap rules require a direct peer path (`as_path == [dest]`) and a peer
recipient. The AS19 and AS14 local-only restrictions take precedence. Ranking remains the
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
