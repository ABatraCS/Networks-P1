# Routing policy decisions

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Keep executable exceptions in
[`policy_rules.rs`](../../examples/a4_switch/src/policy_rules.rs), generic ranking
and export logic in [`policy.rs`](../../examples/a4_switch/src/policy.rs), and the
reason/evidence/deployment history here. Saved world snapshots describe observed
agreements; this file describes our intended behavior. Do not edit generated
snapshot tables to represent a policy decision or a pending agreement as signed.

## W2-EXPORT-001 — reserve 123455 connectivity for our own endpoints

Decision: 2026-11-12, requested by Karmanyaah; “own customers” means our attached
homes and companies, excluding other ASes buying transit from us.

| Field | Value |
|---|---|
| World / our seat | W2 / AS29 (JalebiStreet) |
| Neighbour | AS19 (123455), team ID 1 |
| Hardware in saved snapshot | Their ordinary cross-ring link, IXP4–IXP0, switches 191–195; our connection at hub 292 |
| Agreement evidence | Transit, YOU BUY, **signed to start R2** in the Nov 12 02:21 CT map; ledger signed Nov 12 00:05, R2–2 |
| Runtime selector | `as_id == 29`, neighbour `19` |
| Ranking | Usual ranking; AS19 routes remain eligible for our own traffic |
| Export of routes selected through AS19 | Deny to every neighbour, including transit customers |
| Export to AS19 | Our own destinations only; deny all third-party destinations |
| Other exports | Usual Gao–Rexford policy |
| Status | Locally tested; one pre-existing transit-test failure reproduced with the old policy (details below); no live deployment claimed |
| Rollback | Remove this entry from `LOCAL_ONLY_NEIGHBOURS`, rebuild and validate; a person uploads the intended artifact |

Sources: [W2 snapshot](worlds/world-2.md), [W2 link conversion](worlds/world-2-links.md),
[seat index](worlds/seat-index.md),
[API section 2](../../docs/a4-api-guide.md#2-your-routing-policy-in-switchwasm),
and handout rules R22–R23. The local `rules.json` remains provisional.

### How this works

Our homes and companies do not receive inter-AS announcements. `rank` chooses
one neighbour per destination AS, and the platform supplies those routes to our
switches. `announce` controls what other ASes can learn through us. A route can
therefore be usable internally without being exported.

For example, if 123455 announces AS20 to us, we may select `[19, 20]` and use it
for our own traffic. A transit customer of ours does not learn `[29, 19, 20]`.
We still announce our own AS29 destinations to 123455 for incoming traffic.
We also withhold our transit customers' destinations from 123455: otherwise
the usual policy would attract third-party traffic in the reverse direction.

With the Nov 12 02:21 CT W2 agreement set (peers and transit providers AS19/AS14,
no transit customers), usual policy
already has this behavior once the provider agreement is active. The explicit
exception preserves the intent if we later sell transit. It does not activate
an agreement, force selection over a preferred peer/customer route, or guarantee
which remote destinations 123455 announces.

### Limits

- Policy calls have **no world ID, round, hardware map or prices**. AS29 uniquely
  identifies our W2 seat among our current four seats (5, 29, 13, 13), but this
  is a team deployment convention, not universal world detection. A local test
  running this WASM as AS29 also activates it. W3 and W4 both use AS13, so future
  conflicting rules for those worlds cannot blindly use the same technique.
- Match the selected **next-hop neighbour**, not every occurrence of AS19 in an
  AS path. Physical use of someone else's cross-ring cable is not exposed to
  policy calls. This reserves our direct AS19 connection; it does not identify
  every remote path that might use their hardware.
- The restriction concerns route exports. It is not a packet firewall against
  a neighbour sending traffic for an unannounced destination (forbidden by R23),
  nor does it configure backup agreements, which bypass ordinary policy calls.
- We cannot select one neighbour for our homes and a different neighbour for
  transit to the same destination: `rank` is destination-based. Withholding an
  export does not cause an alternate route to be advertised to that customer.
- A policy failure invokes the platform's usual policy for the entire AS and
  round. That fallback would lose this restriction if transit customers exist;
  check the dry-run/round statement's policy status.
- Our own blocks must remain advertised for return traffic. Remote ASes decide
  their own return paths; this change cannot force them to use 123455.

### Validation and artifact record

Validated 2026-11-12 against source base
`39ed45d8f1b522c7426423cb52fe3f5ab8be21cd` plus this policy change.

- `make test`: 111 A4 and 55 A2 native tests passed. The new tests exercise
  export relationships, both transit directions, own routes, other seats
  (including AS13/W4), other neighbours and unchanged ranking.
- `make program`: built `submission/switch.wasm`, 284,502 bytes;
  SHA-256 `c2896b4fda834f75da22647c28b18a3e5989ebec24caa3f32e1c2c7cfc33a96e`.
- `cargo test --locked --release --test a4_policy_exports`: passed. Uses the
  actual WASM and a full-ring fixture with AS19's ordinary cross-ring link and
  a synthetic AS30 transit customer. Routes settle without policy fallback;
  our route inputs remain identical to usual policy, both transit directions
  through AS19 disappear, unrelated transit survives, and an unsigned provider
  agreement creates no usable route. This verifies route computation, not a
  live traffic/utility gain.
- `make practice`: all 16 runs completed without stopped programs or
  policy/settlement failures. These AS1 scenarios exercise general switch
  behavior; the dedicated AS29 test exercises the exception.
- `cargo test --locked --release --test a4_transit_realistic`: 3 passed,
  **1 failed** at `selective_provider_withholds_its_peer_and_buyer_uses_tier1`
  (`tests/a4_transit_realistic.rs:423`). The test expects delivered home traffic
  on `[1, Tier-1, 5]`, conflicting with the existing home-Tier-1 filter. Rebuilt
  the same source with `policy.rs` restored to the base revision in an isolated
  temporary crate: the same assertion fails. No unrelated test or forwarding
  behavior was changed to hide that failure.

Local evidence (ignored build outputs, not included in the PR) is under
`target/a4-policy-validation/W2-EXPORT-001-_4fz0t3k/`: `manifest.json` records
source hashes, `integration.log` the WASM/transit tests, `baseline-test.log`
the old-policy control, and `practice.log` the practice results. The directory
also retains both tested WASMs and the practice summary. Reproduce with the
commands above; the PR contains source and tests, not generated binaries.

**Manual deployment: not confirmed.** The Nov 12 02:21 CT saved map confirms
the AS19 provider agreement is signed to start R2; the ledger records R2–2 at
$0.85/Mb, cap $800, refund $10 below 70% on time. This supersedes the earlier
pending-offer status and the chat quote of three rounds. Neither source proves
that this policy WASM was uploaded. A person must upload the intended WASM and
record its accepted dry run/version separately. No website was accessed.
A local build or GitHub PR is not game deployment.

## Adding another decision

1. Give it a stable ID, such as `W2-EXPORT-002`; record its intended behavior,
   our/remote AS seats, snapshot evidence, activation assumptions and rollback.
2. Add the smallest executable rule to `policy_rules.rs`. Do not mix agreement
   prices, pending signatures or inferred hardware availability into code as facts.
3. Test the intended route and a near miss (other world/seat, another neighbour,
   own destinations and both transit directions). Test settled routes using the
   actual WASM when changing `rank` or `announce`.
4. Build and run the relevant checks. Record the artifact hash and results under
   that decision. Keep statuses distinct: proposed, implemented, locally tested,
   manually uploaded/accepted, observed in a round.
5. After a round, link the statement/meters/logs and record what actually happened.
   Git history tracks edits; the stable ID connects intent, code, tests and evidence.
