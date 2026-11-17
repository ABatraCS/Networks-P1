# Current A4 findings and open questions

Reviewed against local source on 2026-11-16. These are mechanics and unresolved
questions, not a recommendation to make a deal or a claim about live deployment.
The original attributed discussion, calculations, theories and measurements are
preserved in [obsolete findings](../obsolete/a4-notes/findings.md).

## Current mechanics

- Agreements open routes; `rank` selects a neighbour before the round and
  `announce` controls exports. The usual rule does not give a peer transit to
  another peer. Our switch also has the explicit exceptions in the
  [policy register](routing-policy.md).
- Policy calls are stateless and do not receive world IDs, rounds or traffic
  classes. Forwarding can choose exits to the selected neighbour; it cannot
  invent an unannounced inter-AS route. See [API sections 1–3](../docs/a4-api-guide.md).
- Home revenue depends on on-time delivery. Company contracts are split by
  squared on-time fractions; improving a sector-mate can change our share.
  Prices, targets and traffic rates come from [rules.json](../rules.json), whose
  local `provisional` field is now false.
- Tier-1 is billed in both directions. A fee for traffic already received is
  sunk; dropping it cannot refund the fee. The default source now drops Web,
  Video and Trading at a Tier-1 exit, keeping Calls; the old outbound-home-only
  proposal is historical. See [tier1.rs](../examples/a4_switch/src/tier1.rs).
- Border probes establish physical adjacency, not whether a peer will forward
  customer traffic. Internal and border failure detection are both implemented;
  the old statement that border detection is missing is obsolete. See the
  [switch README](../examples/a4_switch/README.md).
- New agreements use `SettleInput2W`, `SettleOutputW` and `agreement_program!`.
  Local scenario terms/caps must match the intended file when testing a deal.
  See [API section 4](../docs/a4-api-guide.md#4-agreement-files-round-3-onwards).
- Round 3 has heavier failures; Auction 2 adds caches and low-latency access.
  Auction 1 results are historical observations, not current item valuations.
  See the [Round 3 brief](../Round-3-update-agent-pickup.md).

## Still-open questions carried forward

These were raised in the original discussion. Retaining them does not establish
that they have been tested, approved as designs or completed.

- Distinguish poor peer service from our congestion, downstream failures and
  traffic mix using statements, meters and sampled delivery evidence.
- Compare free and paid peering using both parties' full utility, not byte
  imbalance alone. Current agreement files preserve the basic payment rules.
- Compare available far-sector routes using actual signed terms, reachable
  destinations, queueing and return paths. Old price ranges and propagation-only
  estimates remain in the archive; they are not present offers.
- Evaluate backup forwarding and recovery under the current storm scenarios,
  checking that a seller actually carries between towns and that correlated
  pass failures are accounted for.
- Diagnose missed Trading delivery from current round evidence. A historical
  topology model is not proof that a route was announced or used.
- The old DSCP/accounting concern was a local-kit observation. Its current and
  server status has not been revalidated; retain it as an investigation in the
  archive, not as an operating technique.

## Superseded material

| Historical item | Current location or status |
|---|---|
| A2 integration and standalone switch | [Archived A2 source](../obsolete/examples/our_switch/README.md); A4 source is self-contained |
| First logging workaround / formats 1–4 | [Current logging reference](log-design.md); old probes and design documents are archived |
| “Drop outbound Trading” / “implement border detection” TODOs | Implemented in current source; local build does not prove upload |
| Round 1/2 negotiation action lists | [Archive](../obsolete/README.md); active policy exceptions remain in the register |
| Auction 1 bids, valuations and one-seed experiments | [Archived hardware analysis](../obsolete/a4-notes/hardware-strategy.md) |
