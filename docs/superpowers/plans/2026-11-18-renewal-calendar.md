# Renewal and Dependency Calendar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `make renewals` prints, per world, every agreement's term, whether it renews or ends, the cutoff by which a person must decline it, and recent decline notices. It also lists which switch rules lose their agreement next round, so nothing like "Rapid Otters declined #876" goes unnoticed.

**Architecture:** One stdlib Python module, `tools/site/renewals.py`, reads the saved `runs/state.json` (`agreement_files`, `agreements`, `race_control`, `next_round`, `worlds[*].map`) and `rules.json` `schedule`. It reuses `tools/site/agreements_in_force.py` and the `a4_export_audit --rules` dump from the cross-world rule audit plan. It is a report only: it never calls the API and never changes anything.

**Tech Stack:** Python 3 stdlib, `unittest`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, R19 (terms, renewal, declining before the cutoff), and the "Revisit" columns in `a4-notes/round-decisions.md`.

## Global Constraints

- Depends on `docs/superpowers/plans/2026-11-18-cross-world-rule-audit.md` Tasks 2–3 (`a4_export_audit --rules`, `agreements_in_force.py`).
- Offline: input is the saved `runs/state.json`; the first output line is its `as_of`. A person checks the website before acting (AGENTS.md).
- Cutoff times: use `state.next_round.cutoff` for round `next_round.n`, because the API reflects moved cutoffs (2026-11-20T04:00Z vs rules.json's 2026-11-19T10:00 CT). Use `rules.json` `schedule.round_cutoffs` (Central Time) for later rounds, marked `(rules.json)`.
- Times print as UTC `YYYY-MM-DD HH:MMZ` plus Central in parentheses.
- TDD, `python3 -m unittest discover -s tools/site -t .`; Conventional Commits wrapped at 72 columns.

## Review Focus

1. An agreement already past its term and not renewed (`in_force[1] < next_round.n - 1`, declined): listed under `ended`, not as an upcoming decision.
2. An old-form agreement (`agreements` list) with `ends_before` set: shown ending before that round even when `declined` is false.
3. `race_control` notices about agreements in other worlds, or about files we proposed but nobody signed: shown, grouped by world; the parser does not assume one text format beyond the `No. <id>` and `World <n>` tokens.
4. A round beyond the 9 in `round_cutoffs`: the cutoff shows `after season`, no IndexError.
5. Files with status `open`, `withdrawn` or `lapsed`: kept out of the renewal table and counted in a one-line footer per world.

---

### Task 1: Renewal rows

**Files:**
- Create: `tools/site/renewals.py`, `tools/site/test_renewals.py`

**Interfaces:**
- Consumes: `agreements_in_force.team_at`.
- Produces:
  - `@dataclass(frozen=True) class Renewal: world: int; id: int; form: str  # "file" | "old"; teams: list[str]; labels: list[str]; first: int; last: int; outcome: str  # "renews" | "ends" | "ended"; decide_by: str  # cutoff text; declined_by: str | None`
  - `def cutoff_text(round_n: int, state: dict, rules: dict) -> str`
  - `def renewals(state: dict, rules: dict) -> list[Renewal]`

Outcome for a signed file: `ends` if `renewal_declined_by` is set and `in_force[1] >= next_round.n - 1`; `ended` if it is set and `in_force[1] < next_round.n - 1`; otherwise `renews`. `decide_by` = `cutoff_text(in_force[1] + 1)`, the cutoff the new term would start at (R19). Old-form agreements use the same logic with `rounds` and `declined`, plus `ends_before`.

- [ ] **Step 1: Write the failing tests** with fixtures shaped like `runs/state.json`:
  - `declined_876_ends_after_round_3`: `in_force [3,3]`, declined by Rapid Otters, `next_round {n:4, cutoff:"2026-11-20T04:00:00Z"}` → `outcome "ends"`, `declined_by "Rapid Otters"`, `decide_by` starts with `2026-11-20 04:00Z`.
  - `undeclined_498_renews_at_round_5_cutoff`: `in_force [3,4]` → `renews`, `decide_by` contains `2026-11-30` and `(rules.json)`.
  - `old_form_634_with_ends_before`: `ends_before 4` → `ends`.
  - `past_declined_is_ended`: `in_force [1,2]`, declined, next round 4 → `ended`.
  - `round_10_cutoff_is_after_season`.
  - `open_and_withdrawn_files_excluded`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.site.test_renewals -v`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(site): Compute agreement renewal outcomes and decide-by cutoffs`

### Task 2: Notices, rule dependencies and CLI

**Files:**
- Modify: `tools/site/renewals.py`, `tools/site/test_renewals.py`
- Modify: `Makefile` (target `renewals`: build `a4_export_audit`, then `python3 -m tools.site.renewals`)

**Interfaces:**
- Consumes: `agreements_in_force.in_force`; the rule dump (`id`, `world`, `partner_as`, `partner_team`, `needs_label`).
- Produces:
  - `def notices(state: dict) -> dict[int | None, list[str]]`: `race_control` texts mentioning `renew`, `declin` or `withdraw`, keyed by the `World <n>` in the text (`None` if absent), each prefixed with its `at`.
  - `def rule_dependencies(rules: list[dict], state: dict) -> list[tuple[str, int, str]]`: `(rule id, world, "ok: #<ids>" | "DELETE BEFORE <cutoff>")` for round `next_round.n`, in each rule's own world.
  - CLI `python3 -m tools.site.renewals [--state runs/state.json] [--rules rules.json]`: prints `as_of`, then per world the renewal table, the notices and the footer, then the rule-dependency table. Exits 1 if any rule says `DELETE BEFORE`.

- [ ] **Step 1: Write the failing tests:**
  - `notice_for_876_lands_in_world_4`: the real n=1366 text → under key 4.
  - `w4_export_rules_must_go_when_876_declined`: rules W4-EXPORT-001/002 (`partner_team "Rapid Otters"`, `needs_label "transit"`) plus the #876 fixture → both `DELETE BEFORE 2026-11-20 04:00Z …`.
  - `w2_export_002_ok_while_498_in_force`: → `ok: #498`.
  - `cli_exits_1_when_a_rule_must_go` and `cli_first_line_is_as_of`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then run `make renewals` on the real `runs/state.json` and check it against the "Carried forward from Round 3" list in `a4-notes/round-decisions.md`. Each item there that the tool can see should appear. Note any it misses in the commit body.
- [ ] **Step 5: Commit** — `feat(site): Add renewal and rule-dependency calendar`
