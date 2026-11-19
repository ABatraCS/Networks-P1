# Agreement Valuation Sweep Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `make value-agreement WASM=f.wasm IDS=3,5 AS=3 PARTNER=5` runs the practice world with and without an agreement, under no failure, landslide and storm at load 1× and 2×. It prints the change in utility for our stand-in AS and for the partner in each scenario, so an offer is valued before anyone signs it.

**Architecture:** The kit's world file overrides the wasm's embedded terms (`docs/a4-api-guide.md` §5), so the block must carry the deal's own numbers. Task 1 adds `--world-block` to the settle-check binary from the settle-check plan, which prints a `[[a4.agreement]]` block from the wasm's `na.deal`. Task 2 is `tools/valuation/world_variant.py`: it writes a variant of a world file beside the original and runs `competitive_net_sim run-a4 … --json`. Task 3 is `tools/valuation/sweep.py`: the scenario grid, the delta table and the CLI.

**Tech Stack:** Rust (`a4_settle_check`), Python 3 stdlib, `unittest`; `target/release/competitive_net_sim`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, `docs/a4-api-guide.md` §5 ("Trying an agreement locally"), and the valuation method in `Round-3-update-agent-pickup.md`.

## Global Constraints

- Depends on `docs/superpowers/plans/2026-11-18-settle-check.md` (the `a4_settle_check` binary, `load_deal`).
- The practice world is a stand-in: print `practice world <path>: AS ids are stand-ins, not game seats` above every table.
- Variant files go beside the input (program paths in a world file are relative to its folder) as `.sweep-<tag>.toml`, and are deleted in a `finally`, even on error or Ctrl-C.
- `run-a4 --json` writes a JSON **list** of statements (`src/main.rs`, `a4::statement`); read `as_id` and `utility` from each.
- Scenarios: failures `none`, `worlds/practice/failures/landslide.toml`, `worlds/practice/failures/storm.toml` × `--load-scale` `1.0`, `2.0`. That makes 12 runs at about 5 s each on `full.toml`. Runs are sequential: no parallel simulator processes.
- Dollars print with 2 decimals. Δ = with − without.
- TDD, `python3 -m unittest discover -s tools/valuation -t .`; Conventional Commits wrapped at 72 columns.

## Review Focus

1. The input world already holds an `[[a4.agreement]]` between the same two ASes: refuse with a message naming the pair, because two files on one pair double-bill (Round 3 principle).
2. A simulator run that exits non-zero: that scenario's row shows `run failed: <last stderr line>`, the others still run, and the exit is 1 at the end.
3. `--as` or `--partner` missing from the run's statements: error naming the AS and the world file.
4. A world path with spaces or outside the repo: variants still land beside it, and program paths still resolve.
5. A leftover `.sweep-*.toml` from a killed run: the next run overwrites it, never appends.

---

### Task 1: World-file block from a deal

**Files:**
- Modify: `src/a4/settle_check.rs` (add `world_block`)
- Modify: `src/bin/a4_settle_check.rs` (`--world-block IDS --program-path P`: print the block and exit without reading readings)
- Modify: `tests/a4_settle_check.rs`

**Interfaces:**
- Consumes: `load_deal`, `Deal::agreement(&ids)` (its `caps`, links and terms in dollars).
- Produces: `pub fn world_block(deal: &Deal, ids: &[u32], program_path: &str) -> String`

Output shape (from `docs/a4-api-guide.md` §5):

```toml
[[a4.agreement]]
parties = [3, 5]
links = [[3, 5, "transit"]]
program = "<program_path>"
terms = { price = 0.3, min_on_time = 0.9, refund = 10 }
caps = [60, 60]
```

- [ ] **Step 1: Write the failing tests:**
  - `world_block_for_transit_template`: the transit wasm with ids `[3, 5]` → contains `parties = [3, 5]`, `links = [[3, 5, "transit"]]`, `price = 0.3`, `refund = 10` and `caps = [60, 60]`.
  - `world_block_rejects_wrong_party_count`: ids `[3]` → error naming 2 parties.
  - `cli_world_block_needs_no_readings`: `--wasm <transit> --world-block 3,5 --program-path x.wasm` with an empty `--runs` dir → exit 0, stdout starts with `[[a4.agreement]]`.
- [ ] **Step 2: Run, expect FAIL** — `cargo test --locked --test a4_settle_check world_block`.
- [ ] **Step 3: Implement.** Terms print with Rust's shortest float form (`0.3`, `10`).
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(settle-check): Print a practice-world agreement block from a deal`

### Task 2: World variants and simulator runs

**Files:**
- Create: `tools/valuation/__init__.py`, `tools/valuation/world_variant.py`, `tools/valuation/test_world_variant.py`

**Interfaces:**
- Produces:
  - `def agreement_pairs(world_text: str) -> set[frozenset[int]]`
  - `def with_block(world_text: str, block: str) -> str` (appends; raises `ValueError` naming the pair if it is already in `agreement_pairs`)
  - `def write_variant(world: Path, text: str, tag: str) -> Path` → `world.parent / f".sweep-{tag}.toml"`, overwritten
  - `def run(world: Path, *, program: Path, seat: int, failures: Path | None, load_scale: float, sim: Path) -> dict[int, float]`: utility by `as_id`; raises `RunError(last_stderr_line)` on non-zero exit
  - `def utilities(statements: list[dict]) -> dict[int, float]`

- [ ] **Step 1: Write the failing tests:**
  - `agreement_pairs_reads_existing_blocks`: a text with `parties = [1, 3]` → `{frozenset({1, 3})}`.
  - `with_block_refuses_existing_pair`: the message contains `1` and `3`.
  - `write_variant_overwrites`: write twice → the second content only.
  - `utilities_from_statement_list`: `[{"as_id": 3, "utility": 12.5}, {"as_id": 5, "utility": -1}]` → `{3: 12.5, 5: -1}`.
  - `run_practice_world` (skip unless `target/release/competitive_net_sim` exists): `worlds/practice/practice.toml`, `submission/switch.wasm` at seat 1, no failures → a dict containing key 1.
  - `run_error_carries_stderr`: a nonexistent world → `RunError`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.valuation.test_world_variant -v`.
- [ ] **Step 3: Implement.** `run` writes `--json` to a `tempfile.NamedTemporaryFile` and passes `--failures` only when given.
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(valuation): Write practice-world variants and run the kit simulator`

### Task 3: Sweep, table and CLI

**Files:**
- Create: `tools/valuation/sweep.py`, `tools/valuation/test_sweep.py`
- Modify: `Makefile` (target `value-agreement`: build `competitive_net_sim` and `a4_settle_check`, then `python3 -m tools.valuation.sweep`)

**Interfaces:**
- Consumes: Task 1's CLI (subprocess), Task 2's functions.
- Produces:
  - `@dataclass(frozen=True) class Scenario: failure: str  # "none" | "landslide" | "storm"; load: float`
  - `SCENARIOS: tuple[Scenario, ...]` (the 6 combinations in Global Constraints order)
  - `@dataclass(frozen=True) class Outcome: scenario: Scenario; ours: float | None; partner: float | None; error: str | None` (Δ values)
  - `def sweep(world: Path, block: str, *, program: Path, seat: int, partner: int, sim: Path, runner=run) -> list[Outcome]`
  - `def render(outcomes: list[Outcome], world: Path, seat: int, partner: int) -> str`
  - CLI `python3 -m tools.valuation.sweep --wasm F --ids A,B --as S --partner P [--world worlds/practice/full.toml] [--program submission/switch.wasm]`

- [ ] **Step 1: Write the failing tests** with a fake `runner` (a dict from `(tag, failure, load)` to utilities; no simulator):
  - `delta_is_with_minus_without`: without `{3: 100, 5: 50}`, with `{3: 130, 5: 40}` → `ours 30.0`, `partner -10.0`.
  - `failed_run_isolated`: the runner raises `RunError("boom")` for storm 2.0 → that outcome has `error == "boom"`; the other 5 have values.
  - `variants_deleted_after_error`: after a raising runner, no `.sweep-*.toml` is left in the world's folder.
  - `table_has_stand_in_warning_and_six_rows`.
  - `missing_seat_named`: the runner returns `{5: 1}` with `seat=3` → the error mentions `AS 3`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.** Render the rows as failure, load, Δ ours, Δ partner, then a mean row.
- [ ] **Step 4: Run, expect PASS**; then one real sweep. Take the W4 #876 transit wasm if it is on disk, else `examples/agreements/transit`. Stand-in seats: we are AS 1, the partner is a neighbour AS with an IXP in common in `full.toml`. Paste the table into the commit body.
- [ ] **Step 5: Commit** — `feat(valuation): Sweep an agreement across failures and load`
