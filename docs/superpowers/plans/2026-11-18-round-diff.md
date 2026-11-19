# Round Diff Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When a round's results come out, `make round-diff R=3` prints one Markdown page. It shows, per world, what changed against the previous round (utility, value, settlements, Tier-1 fee, score, on-time by class, failure flags) and every partner's dollars against its metered Mb. Any partner whose payments look far from the traffic they metered is flagged for an R33 review.

**Architecture:** One module, `tools/money/round_diff.py`, built on the existing `tools/money` pieces: `inputs.find_rounds`/`load_statement`/`load_readings`, `ledger.utility_lines`/`reconcile`/`score`, `links.link_table`, `rules.load_rules`. It works on statements and readings a person already downloaded into `runs/` and returns plain dataclasses. A separate `render` turns them into Markdown, so the report evidence pack plan can reuse the data.

**Tech Stack:** Python 3 stdlib, `unittest`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, R8 (utility), R11 (Tier-1 fee), R12 (score), R30 (statements) and R33 (payments far from the traffic's value).

## Global Constraints

- Inputs: `runs/statement-wW-rR.json` and `runs/readings-wW-rR.csv` only. No API call; `tools/money/fetch.py` stays the only downloader, run by a person through `make site`.
- Mb are megabits (`inputs.MB_PER_BYTE = 8 / 1e6`); dollars print with 2 decimals, Mb with 1.
- Statement keys `paid_by` / `paid_to` are AS ids as strings: `paid_by` is money received, `paid_to` money paid.
- The R33 flag is a prompt for a person to check, never a verdict: print `review (R33)` and the reason.
- TDD, `python3 -m unittest discover -s tools/money -t .`; Conventional Commits wrapped at 72 columns.

## Review Focus

1. Round 1 (no previous round), or a world whose previous round is missing: deltas print `—`, no crash.
2. A partner in `paid_by`/`paid_to` with no readings row (paid but no metered traffic, e.g. a backup fee): shown with 0.0 Mb and flagged.
3. Readings missing for a round (`RoundFiles.readings is None`): the partner table says `no readings` and the money columns still print from the statement.
4. A statement that fails `ledger.reconcile`: that world prints the error line and the other worlds still render; exit 1 at the end.
5. A partner that appears in both `paid_by` and `paid_to` (two agreements in opposite directions): net and gross both shown.

---

### Task 1: World deltas and partner rows

**Files:**
- Create: `tools/money/round_diff.py`, `tools/money/test_round_diff.py`

**Interfaces:**
- Consumes: `inputs.RoundFiles`, `inputs.load_statement`, `inputs.load_readings`, `ledger.utility_lines`, `ledger.reconcile`, `ledger.score`, `links.link_table`, `rules.Rules`.
- Produces:
  - `@dataclass(frozen=True) class WorldRound: world: int; round: int; utility: float; value: float; settlements_in: float; settlements_out: float; tier1_fee: float; score: float; on_time_share: dict[str, float]  # class -> on_time_mb / offered_mb; flags: list[str]`
  - `@dataclass(frozen=True) class PartnerRow: world: int; as_id: int; team: str; received: float; paid: float; mb_in: float; mb_out: float; review: str | None`
  - `def world_round(files: RoundFiles, rules: Rules) -> WorldRound`
  - `def partner_rows(files: RoundFiles, rules: Rules) -> list[PartnerRow] | None` (None when readings are missing)
  - `def r33_reason(row: PartnerRow, rules: Rules) -> str | None`

`flags` reuses the alert strings that `summary._alerts` builds (`program_failed`, `policy_failed`, `routes_unsettled`, `failed[...]`). Import it rather than copying it; making it public as `summary.alerts` is allowed.

`r33_reason`: let `money = received + paid` and `mb = mb_in + mb_out`. It returns `"$X with no metered traffic"` if `money > 0` and `mb == 0`. It returns `"$Y/Mb above the Tier-1 fee $F/Mb"` if `money / mb > rules.tier1_fee_per_mb`. Otherwise `None`.

- [ ] **Step 1: Write the failing tests** using the real `runs/statement-w4-r3.json` shape (copied into a fixture in `tmp` with the readings rows the test needs):
  - `world_round_matches_statement`: `utility`, `tier1_fee` and `settlements_in == sum(paid_by.values())` equal the statement's.
  - `on_time_share_per_class`: `on_time_mb {"Web": 365.2}` and `offered_mb {"Web": 515.4095}` → `0.7086` (±1e-4).
  - `partner_rows_join_money_and_meters`: `paid_by {"18": 79.88}`, plus readings with 100 Mb out to AS18 and 60 Mb in → row `received 79.88, mb_out 100.0, mb_in 60.0, review None` (0.50 $/Mb < 1.5).
  - `paid_partner_without_traffic_is_flagged`: `paid_to {"22": 10.0}` with no AS22 readings → `review` contains `no metered traffic`.
  - `price_above_tier1_fee_is_flagged`: $40 on 10 Mb → `review` contains `4.00/Mb`.
  - `missing_readings_returns_none`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.money.test_round_diff -v`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then the whole `tools/money` suite.
- [ ] **Step 5: Commit** — `feat(money): Add per-world round figures and partner money rows`

### Task 2: Diff, Markdown and CLI

**Files:**
- Modify: `tools/money/round_diff.py`, `tools/money/test_round_diff.py`
- Modify: `Makefile` (target `round-diff`: `python3 -m tools.money.round_diff --round $(R)`; add to `.PHONY`)

**Interfaces:**
- Produces:
  - `@dataclass(frozen=True) class WorldDiff: now: WorldRound; before: WorldRound | None; partners: list[PartnerRow] | None; error: str | None`
  - `def diff_round(round_n: int, roots: list[Path], rules: Rules) -> list[WorldDiff]` (one per world that has a statement for `round_n`)
  - `def render_world(diff: WorldDiff) -> str`: one `## World W` section (used by the report evidence pack plan)
  - `def render(diffs: list[WorldDiff], round_n: int) -> str`: the title, `render_world` for each world, then the season table
  - CLI `python3 -m tools.money.round_diff --round N [--roots runs] [--rules rules.json] [--out FILE]`: prints the Markdown (or writes it to `--out`). Exits 1 if any world has an `error`.

Layout: `# Round N vs Round N-1`. Then one `## World W` section: a two-row table (`now`, `Δ`) with columns utility, value, in, out, Tier-1 fee and score, then on-time share by class with Δ in percentage points, then the flags, then the partner table (AS, team, received, paid, Mb in, Mb out, $/Mb, review). After all worlds comes a closing `## Season so far` table: score per world per round and the total.

- [ ] **Step 1: Write the failing tests:**
  - `delta_against_previous_round`: W4 R2 utility 300, R3 utility 420 → the Δ row shows `+120.00`.
  - `round_1_has_no_delta`: the Δ cells are `—`.
  - `reconcile_error_isolated`: one world's statement with `utility` off by 5 → that section shows the error; the others render; the CLI exits 1.
  - `partner_in_both_directions_shows_net`: `paid_by {"19": 30}`, `paid_to {"19": 10}` → one row with received 30.00, paid 10.00.
  - `season_table_sums_scores`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then run `make round-diff R=3` on the real `runs/`. Check W4 R3 against the statement by hand (`paid_by` 9, 16, 18, 19) and paste the W4 section into the commit body.
- [ ] **Step 5: Commit** — `feat(money): Add round-over-round diff report`
