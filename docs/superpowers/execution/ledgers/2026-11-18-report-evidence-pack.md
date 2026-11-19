# SDD ledger — plan: docs/superpowers/plans/2026-11-18-report-evidence-pack.md

Spec: the final report section of CS356-A4-Handout-2026-11-07.pdf (controller has read it).

## Preflight (2026-11-18)

| Plan claim | Checked | Result |
|---|---|---|
| Log has `## Round N (cutoff …)` sections | grep | Rounds 4 and 3 only (no 1–2 sections); Round 4 title `Round 4 (cutoff 2026-11-20T04:00Z)` |
| Subsections | grep | R4: `Auction 2`, `Carried forward from Round 3`; R3: `Agreements`, `Switch`, `Principles decided this round` |
| Pipes inside backticks | grep | 5 lines have a backticked `|` |
| Id ranges | grep | `#804–#812` uses an en dash |
| runs/ evidence names | ls | `statement-wW-rR.json` (12), `readings-wW-rR.csv` (12), `log-wW-r1.log` (4), `replay-w4-r1.simlog` (1) |
| state.json `agreement_files` | python | list of `{id, world, status, file, proposer, parties}` |
| `a4-notes/README.md` | git diff | has a teammate's uncommitted 1-line change |
| Plan 5 `WorldDiff.now` | Plan 5 ledger R-A | `None` exactly when `error` is set |

## Rulings

- Ruling: Task 3 must NOT edit or commit `a4-notes/README.md`; the index line goes in the task report and the final message to the user — the file has a teammate's uncommitted edit and house rules forbid staging others' changes — cost if wrong: user adds one line by hand
- Ruling: generated `a4-notes/report-evidence/*` files are not committed by Task 3 (code only; written paths listed in the commit body) — plan says "list the written files", not commit them, and they derive from local runs/ data — cost if wrong: user commits them
- Ruling: `season_rows` and the round block treat a `WorldDiff` with `now is None` as "results not downloaded" for that world and emit no CSV row for it — Plan 5 R-A — cost if wrong: a crash on partial downloads
- Ruling: rounds with results but no log section (1, 2) get a file with `log=None`: Decisions shows `no decisions logged` — plan's CLI writes "one file per round found in the log or in runs/" — cost if wrong: wording only
- Note (Plan 5 final, 4477d505): `WorldDiff` now has defaulted `previous_error` and `season_errors`; a world with earlier rounds but no statement for round N comes back with `error = "no statement for round N"` and `now is None` (R-A still holds); `world` is required. Carry to Plan 8 Task dispatches.
- Plan 8 Task 1: dispatched (BASE 94178208; sonnet)
- Ruling: Task 1's tracked fixture is cut from `git show HEAD:a4-notes/round-decisions.md` (committed text: R4 Auction 2 + Carried forward; R3 Agreements/Switch/Principles; 5 backticked `|` lines), not the working copy — the working copy holds a teammate's uncommitted Round 4 Agreements edit that we must not publish in a commit — cost if wrong: fixture lacks the R4 Agreements table (not needed by any Task 1 test)
- Plan 8 Task 1: implementer running (sonnet); only committer
