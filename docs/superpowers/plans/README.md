# Tooling plans (2026-11-18)

Eight implementation plans for team tools. Each tool is offline: it reads
files in the repo or saved by `make site` / `pad.py refresh` and never acts
on the website (R34, `AGENTS.md`).

| # | Plan | Make target | Depends on | Priority |
|---|---|---|---|---|
| 3 | [Cross-world rule audit](2026-11-18-cross-world-rule-audit.md) | `rule-audit` | — | **Now**: W4-EXPORT-001/002 lose #876 at the Round 4 cutoff (2026-11-20T04:00Z) |
| 4 | [Renewal and dependency calendar](2026-11-18-renewal-calendar.md) | `renewals` | 3 (Tasks 2–3) | **Now**: same deadline |
| 1 | [Settlement check CLI](2026-11-18-settle-check.md) | `settle-check` | — | Before signing the next file (R18) |
| 2 | [Agreement generator](2026-11-18-agreement-generator.md) | `agreement` | 1 (optional cap check) | Next file we write |
| 5 | [Round diff](2026-11-18-round-diff.md) | `round-diff` | — | Before Round 4 results |
| 6 | [Agreement valuation sweep](2026-11-18-agreement-valuation-sweep.md) | `value-agreement` | 1 | Before the next offer |
| 7 | [Shared cache IXP check](2026-11-18-shared-cache-ixp-check.md) | `cache-ixp` | 6 (Task 2) | Before the cache is installed |
| 8 | [Final report evidence pack](2026-11-18-report-evidence-pack.md) | `report-pack` | 5 | Before 2026-12-11 23:59 CT |

Suggested order: 3 → 4 → 1 → 5 → 6 → 7 → 2 → 8.

Execute each with `superpowers:subagent-driven-development` or
`superpowers:executing-plans`, on its own `abatra/<name>` branch.
