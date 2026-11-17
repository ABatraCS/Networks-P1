# Team Tools Site and Money-Leak Tab: Implementation Plan

Plan disposition: [consolidated retired plans](../../../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../../README.md).

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A local website (`make site`) with one tab per team tool, whose first new tab shows, per world and round, where we lose money against par, ranked across all four worlds, with every dollar reconciled to the website statement.

**Architecture:** A stdlib Python HTTP server on 127.0.0.1 serves a tab shell; each tab is an iframe onto a page we already have or a new page. A small Python package (`tools/money/`) reads the round downloads (statements, meter readings) and returns JSON; the Money tab renders it with vanilla JS. No dependencies beyond Python 3 stdlib; tests use `unittest` (the repo has no pytest or flask).

**Tech Stack:** Python 3 stdlib (`http.server`, `json`, `csv`, `dataclasses`, `unittest`), vanilla HTML/JS/CSS.

**Spec:** this plan's "Design" section; it records the decisions made in the 2026-11-12 session.

## Design

- **Phase 1 (this plan):** site shell, existing pages as tabs, and the Money tab (Tier A: exact accounting from our own data, no inference).
- **Phase 2 (separate plan, written after Phase 1 ships):** the boundary what-if simulator, which treats everything outside our AS as recorded inputs at our border links and shows each assumption next to its number. Its open questions are listed at the end of this plan.
- **Inputs:** round directories holding files named `statement-w{W}-r{R}.json`, `readings-w{W}-r{R}.csv`, optionally `log-…`, `replay-…`. Today: `runs/a4-r1/` (W4 readings only) and `a4-notes/RoundLogs/r2/`.
- **Where data lives:** everything stays on `tools/dashboard`, the tools and the data together. Each new round's downloads go into `a4-notes/RoundLogs/rN/` and are committed on this branch, so the default roots in `make site` pick them up without any other change.
- **Facts verified on r2 data:**
  - `utility = value + Σ paid_by − Σ paid_to − tier1_fee` (`src/a4/mod.rs:756`). `paid_to` is what **we pay**.
  - `value = Σ homes + Σ companies`.
  - Readings `bytes × 8 / 1e6` = Mb. AS `100` is the Tier-1. Readings Tier-1 Mb is 1.5–2.8 Mb below statement `tier1_mb`: our injected control traffic (R20), charged but never metered.
  - Company earnings: `earned = contract × q² / (q² + S)`, with `S` = the sum of the other three ASes' q². So `S = q² × (contract/earned − 1)`. Check: W1 r2 Amazon q≈0.99, earned 50.0 = 200/4.
  - `rules.json` `classes[]` links each class to its company (`company`), price and contract.
  - Score = `100 × (utility − floor)/(par − floor)`, clamped to `scoring.score_clamp` = [-100, 200].

## Global Constraints

- Never fetch, open, or link to the game website (AGENTS.md, R34). The site reads only local files.
- Server binds `127.0.0.1` only; serves only files listed in the tab registry plus `/api/*`.
- No third-party Python packages. Run tests with `python3 -m unittest discover -s tools/money -t .` and `-s tools/site`.
- Every dollar figure comes from statement or readings fields; no estimated numbers in Phase 1.
- Small files, one purpose each; a top-of-file comment block, no other prose blocks (CLAUDE.md).
- Work on a branch `tools/dashboard`. **Ask the user before creating or pushing it.**
- Conventional Commits, wrapped at 72 columns.

## Review Focus

1. A round directory with a statement but no readings (r1 W1–W3). Expected: statement leaks shown, link table marked "no meter readings", no crash. Test: Task 1 `test_missing_readings_is_none`, Task 4 `test_summary_without_readings`.
2. Company with q = 0 or earned = 0. Expected: "others' q unknown", no ZeroDivisionError. Test: Task 3 `test_zero_q_gives_unknown_others`.
3. The same (world, round) found under two roots. Expected: error naming both paths. Test: Task 1 `test_duplicate_world_round_raises`.
4. Statement flags set (`program_failed`, `policy_failed`, `routes_unsettled`, non-empty `failed`). Expected: listed as alerts above the leaks. Test: Task 4 `test_flags_become_alerts`.
5. Statement whose lines don't sum to `utility` (format change). Expected: that world/round shows an error banner, never numbers. Test: Task 2 `test_reconcile_mismatch_raises`, Task 5 `test_round_api_reports_reconcile_error`.

---

### Task 1: Load round files and rules

**Files:**
- Create: `tools/money/__init__.py` (empty), `tools/money/inputs.py`, `tools/money/rules.py`
- Test: `tools/money/test_inputs.py`

**Interfaces:**
- Produces:
  - `@dataclass(frozen=True) RoundFiles(world: int, round: int, statement: Path, readings: Path | None)`
  - `find_rounds(roots: list[Path]) -> list[RoundFiles]`: walks each root recursively for `statement-w*-r*.json` and pairs it with the `readings-` file in the same directory if present. Sorted by (round, world). Raises `ValueError` on a duplicate (world, round), naming both paths.
  - `@dataclass(frozen=True) Reading(src: int, src_team: str, dst: int, dst_team: str, epoch: int, class_name: str, mb: float, on_time_mb: float, late_mb: float, lost_mb: float, returned_mb: float)`. Byte columns × 8 / 1e6.
  - `load_statement(path: Path) -> dict`, `load_readings(path: Path | None) -> list[Reading] | None`
  - `@dataclass(frozen=True) ClassRule(name: str, company: str, home_price_per_mb: float, contract: float, target_ms: int)`
  - `@dataclass(frozen=True) Rules(classes: dict[str, ClassRule], by_company: dict[str, ClassRule], tier1_fee_per_mb: float, score_clamp: tuple[float, float])`
  - `load_rules(path: Path) -> Rules`

- [ ] **Step 1: Write failing tests** in `test_inputs.py`. Fixtures are written into a `tempfile.TemporaryDirectory`, except for one test that reads the real r2 files:
  - `test_finds_r2_worlds`: `find_rounds([ROOT/"a4-notes/RoundLogs"])` gives 4 entries, worlds 1–4, round 2, all with readings.
  - `test_missing_readings_is_none`: a temp dir with only `statement-w1-r1.json` gives `readings is None`, and `load_readings(None) is None`.
  - `test_duplicate_world_round_raises`: two roots each holding `statement-w1-r2.json` raise `ValueError` mentioning both paths.
  - `test_reading_units`: a CSV row with `bytes=700000` gives `mb == 5.6`.
  - `test_rules_company_map`: `load_rules(ROOT/"rules.json").by_company["Jane Street"].name == "Trading"`, contract 800; `tier1_fee_per_mb == 1.5`; `score_clamp == (-100, 200)`.
- [ ] **Step 2: Run tests and confirm they fail.** `python3 -m unittest tools.money.test_inputs -v` should fail with ImportError.
- [ ] **Step 3: Implement** `inputs.py` and `rules.py` with the signatures above. Use a regex on the file name, `^statement-w(\d+)-r(\d+)\.json$`.
- [ ] **Step 4: Run tests and confirm they pass.**
- [ ] **Step 5: Commit** `feat(money): Load round statements, readings and rules`

### Task 2: Utility lines that reconcile to the statement

**Files:**
- Create: `tools/money/ledger.py`
- Test: `tools/money/test_ledger.py`

**Interfaces:**
- Consumes: `load_statement`, `Rules`
- Produces:
  - `@dataclass(frozen=True) Line(category: str, item: str, dollars: float)`. Categories: `home`, `company`, `settlement_in`, `settlement_out`, `tier1`. Costs are negative.
  - `utility_lines(statement: dict) -> list[Line]`: one line per home class, company, `paid_by` AS (in), `paid_to` AS (out, negative), and Tier-1 fee (negative).
  - `class ReconcileError(ValueError)`
  - `reconcile(lines: list[Line], statement: dict, tolerance: float = 0.01) -> None`: raises if `|Σ dollars − utility| > tolerance`.
  - `score(statement: dict, rules: Rules) -> float`

- [ ] **Step 1: Write failing tests:**
  - `test_r2_all_worlds_reconcile`: for each r2 statement, `reconcile(utility_lines(s), s)` does not raise.
  - `test_w3_r2_lines`: W3 r2 has the line `("settlement_out", "18", -74.48)` and the line `("tier1", "Tier-1 fee", -897.41808)` (assertAlmostEqual, 4 places).
  - `test_reconcile_mismatch_raises`: a copy of the W3 statement with `utility` +1.0 raises `ReconcileError`.
  - `test_score_w3_r2`: `score` gives 63.4 (1 decimal place). Also a clamp case: utility far above par gives 200.
- [ ] **Step 2: Run tests and confirm they fail.**
- [ ] **Step 3: Implement** `ledger.py`.
- [ ] **Step 4: Run tests and confirm they pass.**
- [ ] **Step 5: Commit** `feat(money): Break utility into statement lines and reconcile`

### Task 3: Leaks: what we lost, with the evidence

**Files:**
- Create: `tools/money/leaks.py`, `tools/money/company_share.py`, `tools/money/links.py`
- Test: `tools/money/test_leaks.py`, `tools/money/test_company_share.py`, `tools/money/test_links.py`

**Interfaces:**
- Consumes: `Reading`, `Rules`, statement dict
- Produces:
  - `@dataclass(frozen=True) Leak(category: str, item: str, dollars: float, evidence: str)`. `dollars` is a positive amount lost. `evidence` is a short string naming the fields and values it came from.
  - `company_share.others_q2(contract: float, earned: float, q: float) -> float | None`: `None` when q == 0 or earned == 0.
  - `company_share.gain_for_dq(contract: float, q: float, others: float, dq: float = 0.1) -> float`: earnings at `min(q+dq, 1)` minus earnings at q.
  - `leaks.home_leaks(statement, rules) -> list[Leak]`: `(offered_mb − on_time_mb) × home_price_per_mb` per class. Skip Trading (price 0).
  - `leaks.company_leaks(statement, rules) -> list[Leak]`: `dollars = contract/4 − earned`, floored at 0. The evidence includes our q, the others' average q (`sqrt(S/3)`) or "unknown", and `gain_for_dq`.
  - `leaks.fee_leaks(statement, readings: list[Reading] | None, rules) -> list[Leak]`: the Tier-1 fee, settlements we paid (one per AS), and control traffic `(tier1_mb − metered Tier-1 Mb) × fee` when readings exist.
  - `@dataclass(frozen=True) LinkRow(neighbour: int, team: str, direction: str, class_name: str, mb: float, on_time_mb: float, late_mb: float, lost_mb: float, returned_mb: float, missed_dollars: float)`. `direction` is `"in"` or `"out"`. `missed_dollars = (late_mb + lost_mb) × home_price_per_mb`.
  - `links.link_table(readings: list[Reading], as_id: int, rules) -> list[LinkRow]`: summed over epochs, sorted by `missed_dollars` descending.

- [ ] **Step 1: Write failing tests:**
  - `test_w3_calls_leak`: W3 r2 Calls leak gives `dollars ≈ 234.5`, from (29.02 − 22.32) × 35.
  - `test_amazon_equal_split_has_no_leak`: W1 r2 Amazon leak `dollars < 0.5`.
  - `test_others_q2_inverts_formula`: for q=0.6, S=1.2, contract=800, earned = 800·0.36/1.56, `others_q2` returns 1.2 (6 places).
  - `test_zero_q_gives_unknown_others`: `others_q2(800, 0.0, 0.0) is None`, and the matching company leak's evidence contains `"unknown"`.
  - `test_gain_for_dq_caps_at_one`: q=0.95 with dq=0.1 equals the gain at q=1.0.
  - `test_control_traffic_w3`: dollars between 3.0 and 5.0, from (598.28 − 595.52) × 1.5.
  - `test_link_table_directions`: for W3 r2, rows to AS 18 exist with direction `"out"`, and every row has `mb ≥ on_time_mb + late_mb + lost_mb − 1e-9`.
- [ ] **Step 2: Run tests and confirm they fail.**
- [ ] **Step 3: Implement** the three modules.
- [ ] **Step 4: Run tests and confirm they pass.**
- [ ] **Step 5: Commit** `feat(money): Rank home, company, fee and per-link losses`

### Task 4: Round summary and season table

**Files:**
- Create: `tools/money/summary.py`
- Test: `tools/money/test_summary.py`

**Interfaces:**
- Consumes: everything above
- Produces:
  - `round_summary(files: RoundFiles, rules: Rules) -> dict`, JSON-ready, with these keys: `world`, `round`, `as_id`, `utility`, `floor`, `par`, `score`, `gap_to_par`, `alerts: list[str]`, `lines: list[Line as dict]`, `leaks: list[Leak as dict]` (sorted by dollars, descending), `links: list[LinkRow as dict] | None`. On `ReconcileError` it returns `{"world", "round", "error": str}` only.
  - `season(files: list[RoundFiles], rules) -> dict`: `{"rounds": [round_summary…], "top_leaks": [{world, round, category, item, dollars, evidence}…]}`. `top_leaks` covers the latest round only, across all worlds, sorted by dollars.

- [ ] **Step 1: Write failing tests:**
  - `test_summary_w3_r2_gap`: `gap_to_par ≈ 1105.3`; `score ≈ 63.4`; the first leak is the Tier-1 fee (897.4).
  - `test_summary_without_readings`: a temp copy of `runs/a4-r1/statement-w1-r1.json` gives `links is None` and a non-empty `leaks`.
  - `test_flags_become_alerts`: a statement with `program_failed: "trap"` and `failed: {"18": 1}` gives 2 alerts.
  - `test_season_top_leaks_latest_round_only`: with r1 and r2 roots, every `top_leaks` entry has `round == 2`.
- [ ] **Step 2: Run tests and confirm they fail.**
- [ ] **Step 3: Implement** `summary.py`.
- [ ] **Step 4: Run tests and confirm they pass.**
- [ ] **Step 5: Commit** `feat(money): Summarise each round and rank leaks across worlds`

### Task 5: Site server, tab shell and existing tabs

**Files:**
- Create: `tools/site/server.py`, `tools/site/tabs.py`, `tools/site/shell.html`
- Modify: `Makefile` (add a `site` target and a `test-site` target)
- Test: `tools/site/test_server.py`

**Interfaces:**
- Consumes: `find_rounds`, `load_rules`, `season`
- Produces:
  - `tabs.TABS: list[tuple[str, str, Path]]` as (slug, label, file). Initial entries:
    - `money` → `tools/site/money.html`
    - `agreements` → `a4-notes/agreement-dashboard/page.html`
    - `microwave` → `a4-notes/microwave-map/page.html`
    - `hardware` → `a4-notes/hardware-strategy.html`
  - Routes:
    - `GET /`: the shell.
    - `GET /tab/<slug>`: that tab's file; 404 for anything else.
    - `GET /api/season`: `season()` JSON, recomputed on every request so new downloads show without a restart.
  - `make_server(port: int, roots: list[Path]) -> ThreadingHTTPServer`, bound to 127.0.0.1.
  - `make site`: `python3 tools/site/server.py --port 8356 --roots runs/a4-r1 a4-notes/RoundLogs`
- Shell: a tab bar across the top and one full-height iframe. The selected tab is kept in `location.hash` so a reload stays on the same tab.

- [ ] **Step 1: Write failing tests**, each starting the server on port 0 in a thread:
  - `test_root_serves_shell`: 200; the body contains every tab label.
  - `test_tab_serves_registered_file`: `/tab/microwave` returns 200, and the body equals the file's bytes.
  - `test_unknown_and_traversal_are_404`: `/tab/nope`, `/tab/../rules.json`, `/rules.json` → 404.
  - `test_season_api`: with root `a4-notes/RoundLogs` only, `/api/season` → 200 JSON with exactly 4 entries, all round 2.
  - `test_round_api_reports_reconcile_error`: a temp root with a corrupt statement → that entry has `"error"`; the response is still 200.
  - `test_binds_localhost`: `server.server_address[0] == "127.0.0.1"`.
- [ ] **Step 2: Run tests and confirm they fail.** `python3 -m unittest discover -s tools/site -t . -v`
- [ ] **Step 3: Implement** `tabs.py`, `server.py` (a `BaseHTTPRequestHandler` that maps the URL to a slug via a dict lookup; never joins request paths onto the filesystem), `shell.html`, and the Makefile targets.
- [ ] **Step 4: Run tests and confirm they pass.** Then run `make site`, open `http://127.0.0.1:8356`, and check that the three existing tabs render as they did standalone. The microwave map loads `ties.mjs` relative to itself; if it breaks, register `/tab/microwave/ties.mjs` as an extra file in `TABS`. Don't edit the page.
- [ ] **Step 5: Commit** `feat(site): Serve team tools as tabs on localhost`

### Task 6: Money tab page

**Files:**
- Create: `tools/site/money.html` (self-contained HTML, CSS and JS)
- Test: `tools/site/test_money_page.py` (structure only; the numbers are tested in Tasks 2–4)

**Interfaces:**
- Consumes: `GET /api/season`
- Layout, top to bottom:
  1. **Season table:** worlds as rows, rounds as columns, cells show score; errors show as a red "reconcile failed" cell.
  2. **Top leaks:** latest round, all worlds, ranked by $. Columns: world, category, item, $, evidence.
  3. **World drill-down:** selected by clicking a world:
     - alerts;
     - utility lines as a horizontal waterfall, par → utility (gap to par);
     - leaks;
     - link table, with a sortable `missed_dollars` column, or "no meter readings".
- Read the `dataviz` skill before building the waterfall and table styling.

- [ ] **Step 1: Write failing tests:** `test_page_has_sections` checks that the elements with ids `season`, `top-leaks`, `drilldown` exist. `test_page_uses_only_local_urls` checks that the page contains no `http://` or `https://` URLs.
- [ ] **Step 2: Run tests and confirm they fail.**
- [ ] **Step 3: Implement** `money.html`.
- [ ] **Step 4: Run tests and confirm they pass.** Then run `make site` and check by hand: W3 r2 shows score 63.4, gap $1105, Tier-1 fee $897 at the top of its leaks, and Calls ≈ $234.5.
- [ ] **Step 5: Commit** `feat(site): Add Money tab ranking leaks across worlds`
- [ ] **Step 6:** Add a row for the site to the `a4-notes/README.md` table, plus a line on `make site` in `README.md`. Commit with `docs(site): Document make site and the Money tab`.

---

## Phase 2: boundary what-if simulator (separate plan)

Write this plan once Phase 1 has shipped. It needs answers to these questions first, each one a short spike:

1. **Does traffic react to delivery?** Run the practice world with heavy drops and see whether generated volume changes. The boundary model assumes it doesn't.
2. **Engine choice:**
   - **(a)** Epoch-level fluid model in Python: Mb per link/class/epoch, link capacities, recorded outside delivery. Good enough for agreement and hardware what-ifs.
   - **(b)** Packet-level stubs for outside ASes inside the Rust simulator, for switch-program what-ifs.

   Go/no-go test for each: rebuild r2 with no changes and reproduce each statement's utility within a stated error.
3. **Tier-1 Mb by remote AS from real replays:** confirm `tools/a4_replay`'s `tier1_map` runs on `replay-w*-r2.simlog`. That's the input for valuing an agreement with AS X.
4. **Inbound shift assumption for new agreements:** default to the usual rule (R22); always also show the "no inbound shift" result as the lower end of the range.
