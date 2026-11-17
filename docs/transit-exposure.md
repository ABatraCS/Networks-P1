# Transit and route exposure in the local viewer

Open **Traffic 3D → Transit and route exposure**. It follows the world and
round selectors above the map. Pick a neighbour, then compare its recorded
border role with **we buy**, **we sell**, **peer**, **backup only**, or **no
ordinary link**. Click an announced destination to draw potential packets
`neighbour → us → selected AS path`.

The first table shows destinations we expose to that neighbour. The second
shows where we pass routes learned from it to our other neighbours. Both compare
the usual rule with the repository's current `policy.rs` and `policy_rules.rs`,
evaluated natively from those files. No policy is changed. An optional intended
destination list checks the team's chosen export set; the usual rule is a
baseline, not an automatically chosen strategy.

## What direction means

`[A, B, "transit"]` means A buys from B. B is A's provider; A is B's
customer. It is not a one-way packet pipe. A can send packets toward destinations
B announces, while B can send toward destinations A announces. Standard transit
charges A for both directions (R17); custom payment code can differ.

| Relationship | Under the usual rule, what we announce to them | Where their selected routes can go onward |
|---|---|---|
| We buy: they are our provider | Own and customer-learned routes | Our customers |
| We sell: they are our customer | Selected non-Tier-1 routes | All ordinary neighbours, subject to loop checks |
| Peering | Own and customer-learned routes | Our customers |
| Backup | Handled separately by the platform | Not ranked/announced |

An announcement travels opposite to the packets it invites. Advertising D to N
offers to carry `N → us → D`; it does not establish D's return path. Neither
ordinary transit nor peering automatically provides symmetric routes.

“Reciprocal transit” would mean both sides selling onward service, not just
traffic in both directions. Do not interpret opposite transit legs as a special
mutual-transit type: `A4Spec::rel` in `src/a4/mod.rs` takes the first ordinary
relationship for a pair. The viewer does not guess that order from API listings;
it uses logged border roles and marks conflicting evidence unknown.

## Evidence and limits

- Saved logs supply selected routes and border roles. Despite its name,
  `routes_offered.csv` is the diary's copy of `A4InfoW.routes`, after policy
  selection, not every alternative offered to `rank`.
- Missing routes remain unknown. Duplicate prefixes/exits are grouped; conflicting
  paths and omitted records are flagged. Own-AS reachability is identified as a
  rule-derived fact. Tier-1 and backup routes cannot be exported by this policy.
- Export results use current local source, not proof of which WASM ran in the
  selected round or what it actually announced. A source mismatch makes the
  native evaluator refuse results until rebuilt. Statement policy failures and
  unsettled routes are shown separately.
- Role comparisons hold paths fixed. Buying transit can reveal new routes and
  change ranking globally; this tool does not predict those changes or hidden
  remote policies, traffic volumes, delivery, or profit.
- Saved agreement legs resolve party aliases and distinguish signed in-term
  links from open/out-of-term files. A joint bid with `links: []` creates no
  connectivity. Declining renewal does not cancel a current term. Agreement
  context shows the API's `as_of` timestamp.
- Meter totals are observed customer Mb on that border, not per-destination
  demand or charges. Payments require separately inspecting settlement code.

Mechanics: rule book R17, R22–R25; `docs/a4-api-guide.md` §2 and §5;
`harness/common/Programmable-agreement-system-agent-pickup.md` §2.

## Build and test without a game refresh

```sh
cargo build --locked --release --no-default-features --bin a4_export_audit
cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary --bin a4_traffic
python3 -m unittest tools.traffic.test_routes tools.site.test_route_exposure
python3 tools/site/server.py --roots runs --replay-roots runs
```

`make site` also builds the evaluator. `/api/route-exposure` and its JavaScript
asset are served locally; analysis reads saved files only.
