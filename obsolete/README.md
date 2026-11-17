# Obsolete and historical material

Archived 2026-11-16 during the A4 Round 3 cleanup. These files are retained for
provenance, past reasoning and the final report. Their claims, prices, assumed
topologies, task status and instructions describe their original date. They are
not a current strategy or deployment record.

| Location | Contents / current replacement |
|---|---|
| [examples/our_switch](examples/our_switch/README.md) | A2 switch, design notes, tests and byte tools; current submission is [a4_switch](../examples/a4_switch/README.md) |
| `examples/hello_switch/` | A1 hello example; retained outside the active examples |
| [a4-notes/findings.md](a4-notes/findings.md) | Original attributed findings, hypotheses, recommendations, estimates and TODOs; [current findings](../a4-notes/findings.md) |
| [a4-notes/log-design.md](a4-notes/log-design.md), `logging.md`, `log-plan.md`, `log-v3-spec.md`, `diary-dry-run.md` | Historical diary designs and probe investigation; [current diary reference](../a4-notes/log-design.md) |
| [a4-notes/hardware-strategy.md](a4-notes/hardware-strategy.md), `.html`, `hardware-sims/` | Auction 1 analysis and local one-off scenarios; current mechanics are in the Round 3 brief and Auction 2 item sheet |
| [a4-notes/slowing-neighbours.md](a4-notes/slowing-neighbours.md) | Historical competitive-delivery theory |
| `a4-notes/worlds/`, `agreement-dashboard/` | Saved Round 2 snapshots and derived dashboard, removed from active site tabs |
| [a4-notes/world-2-transit-plan.md](a4-notes/world-2-transit-plan.md), [LAN Lords swap](a4-notes/lanlords-w1-route-swap.md), [routing-policy.md](a4-notes/routing-policy.md) | Negotiation and implementation history; [active policy register](../a4-notes/routing-policy.md) preserves the coded rules and unresolved status |
| `a4-notes/round-1-*.md` | Old review, checklist and ledger transcription |
| `a4-notes/website-runs/`, `diagnostics/`, `saved-pages/` | Raw historical downloads; decoder test fixtures remain under `tools/a4_replay/tests/fixtures/` |
| `docs/superpowers/plans/` | Completed tools-site implementation plan |

Original round statements/readings/logs remain in `runs/a4-r1/` and
`a4-notes/RoundLogs/` in the main tree because the current tools and tests use them.
The learning switch remains an active SDK test fixture at
`tests/fixtures/learning_switch/`, not an obsolete example.

The old settlement example crates were removed after callers migrated to
`examples/agreements/`. The simulator/SDK still support the legacy interface.
Historical scripts here use the new agreement templates where applicable; their
scenario assumptions and recorded results are still historical. Re-running one
with today's switch produces a new experiment, not the old reported result.

Round 1 reconstruction code, tests, report and generated scenario directories
were deleted on 2026-11-16. The pre-removal tree is in Git commit `5d2700c`.
Original round downloads, saved world snapshots and the
[ledger transcription data](a4-notes/worlds/ledger_links.json) remain as evidence.

Old plans are reconciled in [the retired-plan register](plans.md). Remaining
questions appear only in [the current plan](../a4-notes/plan.md); archived
checkboxes are historical and must not be treated as a live task list.
