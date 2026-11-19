# Plan execution status — 2026-11-19

The eight plans in `docs/superpowers/plans/` are being executed on branch
`abatra/tooling-plans` with superpowers:subagent-driven-development. Work
stopped when the subagents hit the 5-hour usage limit. This file says
where each plan stands and what to do next.

## How to resume

- Process: superpowers:subagent-driven-development. Sonnet for
  implementers and task reviewers; Opus for each plan's final review.
- **One committing agent at a time.** Read-only reviewers may run next to
  it.
- Give every implementer [house-rules.md](house-rules.md) and every task
  reviewer [reviewer-instructions.md](reviewer-instructions.md).
- Ledgers live in `.superpowers/sdd/<plan>/progress.md`, which is
  gitignored. Copies are in [ledgers/](ledgers/). If a ledger is missing,
  run the skill's `scripts/sdd-workspace <plan file>`, then copy the
  ledger back as `progress.md`.
- Regenerate a task brief with the skill's
  `scripts/task-brief <plan file> <N>`.
- Reviewers must check that no test reads a gitignored path: `/runs/*`,
  `target/`, `*.wasm`, or `/examples/agreements/` apart from its tracked
  files.
- Known failure from before this work:
  `tools.site.test_route_exposure…test_saved_route_endpoint_and_real_browser_panel_logic`.

## Where each plan stands

Plans run in the order 3 → 4 → 1 → 5 → 6 → 7 → 2 → 8.

| Plan | State | Commits | Next |
|---|---|---|---|
| 3 Cross-world rule audit | Done; final review fixed | 4f192abe db8b6234 f9ac690d a3bd0c23 49d50418 ab4fb744 | — |
| 4 Renewal calendar | Done; final review fixed | ec9fada7 e08f7709 247f7b54 f455107b | — |
| 1 Settle check | Done; final review fixed | e2725d8a ed7be9c0 5d9d5197 60565de3 | — |
| 5 Round diff | Done; final review fixed | 5f218fdb 992f5f9f 4477d505 | — |
| 6 Valuation sweep | Tasks 1–3 done | 9954a174 884fdb90 cba629d0 | Final review (not done; see below) |
| 7 Shared cache IXP check | Tasks 1–2 done; final review **found a Critical** | 3fb56972 9aee3b27 | Fix wave |
| 2 Agreement generator | Tasks 1–2 done | 43e395e4 94178208 | Task 3, then final review |
| 8 Report evidence pack | Task 1 committed, **unreviewed** | 42777bc4 | Task 1 review, Tasks 2–3, final review |

The rulings for Plans 3, 4, 1 and 5 are in
[rulings-completed-plans.md](rulings-completed-plans.md). The rulings for
the other plans are in their ledgers.

## Next steps, in order

1. **Plan 7 fix wave.** Dispatch one fixer with the whole findings list
   in
   [ledgers/2026-11-18-shared-cache-ixp-check-final-review.md](ledgers/2026-11-18-shared-cache-ixp-check-final-review.md).
   - C1: the baseline and both variants have no owner–partner peering,
     so cache traffic goes out the owner's Tier-1 link. Add zero-payment
     peering blocks for each owner–partner pair.
   - I1: the landslide and storm failures never touch the owner or its
     partners. Generate failures of the owner's IXP ports and crossing.
   - I2: the test checks for a `.sweep-*` file in `worlds/practice/`, and
     `.sweep-*` is not gitignored.
   - I3: no test checks that a cache's `to` list holds the partner homes,
     or that `@east` reaches the variant.
   - Choose which of the minors M1–M13 to include.

   After the fix wave, run one scoped re-review (sonnet) over the fix
   range. Then rerun the real comparison. The +120.08 owner gain in the
   9aee3b27 commit body is wrong.
2. **Plan 8 Task 1 review** (sonnet), over 94178208..42777bc4. This can
   run during step 1.
   - The implementer stopped before writing its report and before the
     Step 4 check against the real log.
   - The committed log parses: Round 3 has Agreements (13 rows) and
     Switch (7); Round 4 has Auction 2 (5).
   - The working-copy log fails at line 32 with "table has no separator
     row": rows after a blank line have no header.
   - Decide between treating such rows as a continuation of the table
     and removing the blank line from the log.
3. **Plan 6 final review** (opus, read-only, can run at any time).
   - The first attempt stopped before writing anything.
   - Rebuild its diff with `git show --stat -U10 9954a174 884fdb90 cba629d0`.
     The settle_check files also carry Plan 1 commits.
   - The reviewer should judge the deferred minors, especially this one:
     the Task 3 pair refusal checks {seat, partner}, but the ruling says
     it should check `--ids`.
4. **Plan 2 Task 3**: build, copy and the CLI. Its rulings are in the
   ledger: the cap-warning regex, `--locked` only when a `Cargo.lock`
   exists, and the regression spec kept in a temp directory.
5. **Plan 8 Tasks 2–3.** These rulings are in the ledger:
   - do not edit `a4-notes/README.md`;
   - do not commit generated files;
   - a world with `now is None` gets no CSV row.
6. **Final reviews for Plans 2 and 8**, each followed by one fix wave.
7. **superpowers:finishing-a-development-branch.**

## Open items for the team (not code)

These come from tool runs on 2026-11-18. Check each one on the website
before acting; a person makes every click.

- The Round 4 cutoff is 2026-11-20T04:00Z (22:00 CT on 2026-11-19, per
  notice 651). Before it:
  - W1-EXPORT-001/002 rely on LAN Lords' old-form #613, which never
    renews, so delete them.
  - W4-EXPORT-001/002 rely on #876, which was declined, so delete them.
  - Deleting them means a switch-program change and a resubmission.
  - The renewal of #434 is still open.
- The Calls on-time share is above 100% in three statements: W2 R3
  100.6%, W4 R1 100.2% and W4 R2 100.9%. This may be worth an R30 bug
  report; the deadline is the second cutoff after that round's results.
- The wasm for #876 is not on disk.
- `a4-notes/README.md` needs index lines for `make settle-check`,
  `make value-agreement`, `make cache-ixp` and `make report-pack`. They
  were not added because that file has uncommitted edits.
- Three uncommitted `a4-notes/` files were left out of this commit:
  `README.md`, `round-decisions.md` and `auction-2-results.md`.
