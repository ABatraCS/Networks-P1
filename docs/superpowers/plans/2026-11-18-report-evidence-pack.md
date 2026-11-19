# Final Report Evidence Pack Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `make report-pack` writes `a4-notes/report-evidence/round-N.md` for each round. Each file holds that round's results in all four worlds, the change against the previous round, the decisions logged for it and the evidence file paths, so the final report (due 2026-12-11 23:59 CT, 5 pages, graded on evidence and reasoning) is written from one place. It also writes `season.md` and `season.csv`.

**Architecture:** Three stdlib modules in `tools/report/`. `decisions.py` parses `a4-notes/round-decisions.md` into rounds, subsections and table rows. `results.py` reuses `tools.money.round_diff` (from the round diff plan) for the numbers and the downloaded files in `runs/` for the evidence paths. `pack.py` renders and writes the files and keeps the human-written sections intact on every rerun.

**Tech Stack:** Python 3 stdlib, `unittest`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, and the final report section of `CS356-A4-Handout-2026-11-07.pdf` (round by round, from replays and statements: what was decided and why, what the round taught, how strategy changed; graded on evidence and reasoning, never on score).

## Global Constraints

- Depends on `docs/superpowers/plans/2026-11-18-round-diff.md` (`diff_round`, `WorldDiff`, `render_world`).
- Inputs are local only: `a4-notes/round-decisions.md`, `runs/statement-*`, `runs/readings-*`, `runs/replay-*`, `runs/log-*`, `runs/state.json` (agreement file names by id). No API call.
- Generated text sits between `<!-- generated:start -->` and `<!-- generated:end -->`. Everything outside the markers is the team's and is kept byte for byte on rerun.
- New files get two empty human sections after the generated block: `## What the round taught us` and `## What we changed for the next round`.
- `season.csv` columns, exact: `round,world,utility,score,settlements_in,settlements_out,tier1_fee,value`.
- Output is evidence for the team to write from, not report prose: no generated sentences beyond table captions.
- TDD, `python3 -m unittest discover -s tools/report -t .`; Conventional Commits wrapped at 72 columns.

## Review Focus

1. A rerun after a teammate filled in the human sections: their text is unchanged, and only the generated block is replaced.
2. A round section in the log with no results yet (Round 4 before its results): the round file shows the decisions, plus `results not downloaded` in place of the tables.
3. A decision row naming several agreement ids (`#804–#812`, `#710, #880`): the range expands and each id with a file in `runs/state.json` gets its path; unknown ids are listed as `not in state.json`.
4. Table cells containing `|` inside backticks, or links: the parser does not split on them.
5. A file whose markers were deleted by hand: refuse to overwrite and name the file, rather than duplicating the generated block.

---

### Task 1: Decision log parser

**Files:**
- Create: `tools/report/__init__.py`, `tools/report/decisions.py`, `tools/report/test_decisions.py`

**Interfaces:**
- Produces:
  - `@dataclass(frozen=True) class Table: heading: str; columns: list[str]; rows: list[dict[str, str]]`
  - `@dataclass(frozen=True) class RoundLog: round: int; title: str; tables: list[Table]; notes: list[str]  # bullet lines outside tables`
  - `def parse(text: str) -> dict[int, RoundLog]`
  - `def agreement_ids(cell: str) -> list[int]` (`#804–#812` → 804..812; `#710, #880` → [710, 880])

- [ ] **Step 1: Write the failing tests** on a fixture cut from the real log (the Round 4 Auction 2 table, Round 3 Agreements and Switch tables, and the "Principles decided this round" bullets):
  - `rounds_keyed_by_number`: keys `{3, 4}`; Round 4's title contains `2026-11-20T04:00Z`.
  - `tables_keep_subsection_heading`: Round 3 has tables headed `Agreements` and `Switch`, with columns from the header row.
  - `pipes_inside_backticks_do_not_split`: a cell `` `a|b` `` survives whole.
  - `bullets_become_notes`: the Principles bullets are in `notes`, and a wrapped bullet is joined into one line.
  - `id_range_expands`: `#804–#812` → 9 ids; `#806, #811` → `[806, 811]`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.report.test_decisions -v`.
- [ ] **Step 3: Implement.** Split cells on `|` only outside backticks.
- [ ] **Step 4: Run, expect PASS**; then parse the real `a4-notes/round-decisions.md` and check that the row counts match the file by eye.
- [ ] **Step 5: Commit** — `feat(report): Parse the round decision log`

### Task 2: Results and evidence paths

**Files:**
- Create: `tools/report/results.py`, `tools/report/test_results.py`

**Interfaces:**
- Consumes: `round_diff.diff_round`, `round_diff.WorldDiff`; `agreement_ids`.
- Produces:
  - `@dataclass(frozen=True) class Evidence: world: int; statement: Path | None; readings: Path | None; replay: Path | None; log: Path | None`
  - `def evidence(round_n: int, runs: Path) -> list[Evidence]` (worlds 1–4, each path or None)
  - `def agreement_files(ids: list[int], state: dict) -> dict[int, str | None]` (id → `agreement_files[].file`, else None)
  - `def season_rows(rounds: list[int], runs: Path, rules) -> list[dict]` (the `season.csv` columns)

- [ ] **Step 1: Write the failing tests:**
  - `evidence_finds_downloaded_files`: a temp `runs/` with `statement-w4-r1.json` and `replay-w4-r1.simlog` → W4 has both; W1 has `None` everywhere.
  - `agreement_files_maps_known_ids`: state `agreement_files [{"id": 876, "file": "w4_transit.wasm"}]` → `{876: "w4_transit.wasm", 999: None}`.
  - `season_rows_columns_exact`: the keys equal the Global Constraints column list, in order.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(report): Collect round results and evidence paths`

### Task 3: Pack writer and CLI

**Files:**
- Create: `tools/report/pack.py`, `tools/report/test_pack.py`
- Modify: `Makefile` (target `report-pack`: `python3 -m tools.report.pack`)
- Modify: `a4-notes/README.md` (one index line for `a4-notes/report-evidence/`)

**Interfaces:**
- Consumes: Tasks 1–2; `round_diff.render_world` for the per-world tables (demote its `##` heading to `####`).
- Produces:
  - `def generated_block(round_n: int, log: RoundLog | None, diffs: list[WorldDiff], ev: list[Evidence], files: dict[int, str | None]) -> str`
  - `def merge(existing: str | None, block: str, round_n: int) -> str`: a new file gets the title, the block and the two human headings; an existing file gets only its marked block replaced. `ValueError` if the markers are missing.
  - CLI `python3 -m tools.report.pack [--log a4-notes/round-decisions.md] [--runs runs] [--out a4-notes/report-evidence] [--rules rules.json]`: one file per round found in the log or in `runs/`, plus `season.md` and `season.csv`. It prints each path written.

Generated block order: `### Results` (the round diff tables) → `### Decisions` (the log's tables, re-emitted) → `### Evidence` (per world: statement, readings, replay and log paths, then the agreement files named in decision rows).

- [ ] **Step 1: Write the failing tests:**
  - `new_file_has_human_sections`: `merge(None, …)` contains both headings after `<!-- generated:end -->`.
  - `rerun_keeps_human_text`: existing text with `## What the round taught us\nStorms cost W2 $40.` → it survives, and the block is replaced.
  - `missing_markers_refused`: `ValueError` naming the round.
  - `round_without_results_says_so`: no statements for round 4 → the block contains `results not downloaded`.
  - `cli_writes_season_csv`: header line equals the column list.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then `make report-pack` on the real files. Check `round-3.md` against `runs/statement-w*-r3.json`, add the index line to `a4-notes/README.md`, and list the written files in the commit body.
- [ ] **Step 5: Commit** — `feat(report): Write per-round evidence pack for the final report`
