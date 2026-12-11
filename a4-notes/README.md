# A4 working notes

Current source references and unresolved questions live here. Historical plans,
old theories, snapshot dashboards and one-off experiments are in
[obsolete/](../obsolete/README.md), with their original evidence and uncertainty.

| File | Purpose |
|---|---|
| [round-decisions.md](round-decisions.md) | Running log of each round's decisions, reasons and follow-ups |
| [chat-archive/](chat-archive/README.md) | Our Discord DMs during A4 (Nov 9 – Dec 10), filtered, with the screenshots and wasm files posted there |
| [round-4-findings.md](round-4-findings.md) | Round 4 results by world, each finding labelled business or switch; scripts in [tools/replay_analysis/](../tools/replay_analysis/) |
| [money-audit-r5.md](money-audit-r5.md) | Money still on the table after Round 5, ranked by dollars per unit of effort, with the click list |
| [round-9-todo.md](round-9-todo.md) | **Start here for Round 9** (last round, cutoff Wed Dec 9, 22:00 CT): checks after the R8 results, agreements, switch, analysis |
| [round-8-log.md](round-8-log.md) | What we clicked, built and decided for Round 8 (Mon Dec 7) |
| [round-8-open-items.md](round-8-open-items.md) | Round 8: agreement state (Dec 7, 14:50 CT) and open items by severity |
| [round-8-karmanyaah.md](round-8-karmanyaah.md) | Karmanyaah's steps for the Round 8 switch build (Mon Dec 7, before 22:00 CT) |
| [round-7-findings.md](round-7-findings.md) | Round 7 results: what each agreement paid, border losses (W1 microwave inbound, W2 GPT 1, W3 Network Champions), R7 sim validation, Round 8 value of each agreement (cfsim, 6 seeds) |
| [round-7-status.md](round-7-status.md) | Round 7 handoff: to-click list before the cutoff, offers out, sim results, agents still running and their output files |
| [round-6-open-items.md](round-6-open-items.md) | Round 6: done, left before the cutoff, open decisions, and what's not yet investigated (prices, routes) |
| [routing-and-backup-options.md](routing-and-backup-options.md) | What the platform already allows: per-class link choice, splitting across backup sellers, agreement levers to cut clicks; Ed draft changes |
| [auction-3-table.md](auction-3-table.md) | Auction 3 (closes Thu Dec 3, 20:00 CT): our credits, live lots, hardware we own, what stacks |
| [credit-balances-estimate.md](credit-balances-estimate.md) | Free and held credits for every team in W1–W4 before Auction 3 closes, computed from the Auction 1–2 results pages (prices in auction-results-a1-a2.py) and live A3 holds |
| [counterfactual-sim.md](counterfactual-sim.md) | `tools/cfsim`: rebuild W1–W4 as local worlds from our downloads, run our wasm, diff variants (program, agreements, hardware); how each world was reconstructed, Round 6 validation gaps, worked W3/W1 Round 7 examples, data that would improve it |
| [tips.md](tips.md) | Reminders for later rounds (Round 9: don't pay providers to carry traffic from transit customers whose files have no on-time clause) |
| [round-6-decision-sheet.md](round-6-decision-sheet.md) | Round 6 options with numbers: peer beside transit, unpaid transit, paid files' cost vs traffic |
| [round-6-findings.md](round-6-findings.md) | Round 6 results: red flags (caps, loss inside neighbours, W4 failover) and missed opportunities, with numbers and proposed actions |
| [messages-r6.txt](messages-r6.txt) | Round 6 chat drafts (LAN Lords) |
| [shared-cache-owner-strategy.md](shared-cache-owner-strategy.md) | Owner-hosted cache strategy, both-IXP bid drafts, savings math and outreach |
| [shared-cache-traffic.md](shared-cache-traffic.md) | What traffic the shared caches send, where it enters (always west access x3), Round 4 paths per partner, and options for splitting its routes |
| [shared-cache-outreach-log.md](shared-cache-outreach-log.md) | Human-sent cache proposals, partner replies and confirmation status |
| [messages-r7.txt](messages-r7.txt) | Round 7 chat drafts (Network Champions volume rate) |
| [switch-open-decisions-r7.md](switch-open-decisions-r7.md) | Switch changes the agreements call for: tonight's build and Round 8 |
| [insight.md](insight.md) | Strategy ideas and their rule limits |
| [findings.md](findings.md) | Current mechanics and implementation status |
| [INSIGHTS.md](INSIGHTS.md) | Game facts worked out from docs and kit source (multi-party files, transit chains, backup value, reciprocal backup) |
| [routing-policy.md](routing-policy.md) | Active coded export exceptions and their agreement/deployment caveats |
| [log-design.md](log-design.md) | Current diary format and offline validation |
| [backup-transit.md](backup-transit.md) | Backup value, per-class pricing, one-way files, kit blockers (2026-11-17) |
| [round-1-review.md](round-1-review.md) | Compact historical results for the final report |
| [RoundLogs/](RoundLogs/) | Original round downloads used by analysis and regression tests |
| [microwave-map/](microwave-map/README.md) | Standalone propagation model; not a valuation or live network map |
| [tools/site](../tools/site/server.py) | `make site`: Money analysis and the microwave model |
| [harness/common/team.md](../harness/common/team.md) | Season notes; world-specific planning lives in each harness world folder |

The harness does not replace the local simulator, replay decoder, Money tools,
or original round evidence. No website reads or actions are authorized by these
notes; the root [AGENTS.md](../AGENTS.md) boundary still applies.
