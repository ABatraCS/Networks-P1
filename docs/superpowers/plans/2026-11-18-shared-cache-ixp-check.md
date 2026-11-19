# Shared Cache IXP Check Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `tools/try-hardware.py` can place a cache or shared cache at our west or east IXP, and it refuses partners that the chosen IXP does not serve. `make cache-ixp` then compares west against east for the owner and each partner under no failure, landslide and storm, so the team picks the IXP (one file per world) on numbers.

**Architecture:** In the practice world, AS `a`'s hub `10a+1` sits at IXP `sector` and links to its sector-mates' `x1` hubs and the previous sector's `x2` hubs. Hub `10a+2` sits at IXP `sector+1 mod n`. Access switch `10a+3` hangs off `10a+1` and `10a+4` off `10a+2` (checked in `worlds/practice/full.toml` on 2026-11-18). Task 1 adds an `@west`/`@east` suffix to the cache items, with the partner check. Task 2 adds `tools/valuation/cache_ixp.py`, which builds both variants with try-hardware and runs them with the valuation sweep's runner.

**Tech Stack:** Python 3 stdlib, `unittest`; `target/release/competitive_net_sim`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, `docs/a4-auction-2-items.md` (shared cache: "serves only the parties at the IXP where it is installed"), and the Auction 2 rows in `a4-notes/round-decisions.md`.

## Global Constraints

- Depends on `docs/superpowers/plans/2026-11-18-agreement-valuation-sweep.md` Task 2 (`world_variant.run`, `write_variant`, `RunError`).
- Backward compatible: `cache` and `shared-cache=B,C` without a suffix behave exactly as today (west, switch `10a+3`), and the output matches byte for byte.
- IXPs per AS: west = `sector`, east = `(sector + 1) % n_ixps`, with `n_ixps = 1 + max(sector)` over `[[a4.as]]`. An AS at IXP `i` has `sector ∈ {i, (i − 1) % n_ixps}`.
- Cache prefix: `10.{a}.{64 + 4k + cls}.0/24`, where `k` counts the caches already on **either** of the AS's access switches (today it counts only `10a+3`). Two caches must never share a prefix.
- `try-hardware.py` stays a script (hyphenated name). Tests load it with `importlib.util.spec_from_file_location`.
- TDD; Conventional Commits wrapped at 72 columns.

## Review Focus

1. A partner in a neighbouring sector on the far side (e.g. sector 2 for an AS in sector 0 at its west IXP 0): refused, naming the partner, its sector and the two IXPs it is at.
2. A west cache plus an east cache on the same AS: distinct prefixes, and each serves only its own homes and partners.
3. The ring wraps: an AS in the last sector at its east IXP, with a sector-0 partner, is accepted.
4. A world whose hub links do not match the layout above (a hand-edited world): `ixp_hub` raises, naming the AS and what it found, instead of placing the cache on the wrong side.
5. `shared-cache=` with an empty partner list and `@east`: equivalent to `cache@east` but with the shared-cache share.

---

### Task 1: West/east placement and the partner check

**Files:**
- Modify: `tools/try-hardware.py` (`add_cache` gains `side: str = "west"`; `main` parses `item[@side][=B,C]`; docstring updated)
- Create: `tools/test_try_hardware.py`

**Interfaces:**
- Produces (in `try-hardware.py`):
  - `def sectors(text: str) -> dict[int, int]` (AS id → sector)
  - `def ixp_of(sector: int, side: str, n_ixps: int) -> int`
  - `def at_ixp(sector: int, ixp: int, n_ixps: int) -> bool`
  - `def ixp_hub(text: str, a: int, side: str) -> int`: returns `10a+1` or `10a+2` after checking that the hub's links match the IXP; raises `ValueError` otherwise
  - `def add_cache(text, a, share, serves=(), side="west")`: access switch `10a+3` (west) or `10a+4` (east); raises `ValueError` for a partner not at that IXP

- [ ] **Step 1: Write the failing tests** on `worlds/practice/full.toml` (AS 1 is sector 0; AS 5 sector 1; AS 29 and 32 sector 7; 8 IXPs):
  - `default_output_unchanged`: `add_cache(text, 1, 0.5)` equals the output before this change (save it as a fixture first).
  - `east_cache_goes_on_10a_plus_4`: `side="east"` → a new `[[app]]` with `switch = 14`.
  - `west_partner_from_previous_sector_ok`: AS 1 west (IXP 0) serving 29 → accepted.
  - `west_refuses_next_sector_partner`: AS 1 west serving 5 → `ValueError` containing `5`, `sector 1` and `IXPs 1 and 2`.
  - `east_accepts_next_sector_partner`: AS 1 east (IXP 1) serving 5 → accepted.
  - `ring_wraps`: AS 29 east (IXP 0) serving 1 → accepted.
  - `west_and_east_prefixes_differ`: west then east on AS 1 → two distinct `10.1.*` cache prefixes.
  - `ixp_hub_checks_links`: on a copy with link `11–292` removed, `ixp_hub(text, 1, "west")` raises naming AS 1.
  - `cli_parses_side_and_partners`: `shared-cache@east=5` via `main` with `sys.argv` patched → the output file has `switch = 14`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.test_try_hardware -v`.
- [ ] **Step 3: Implement.** For west, `ixp_hub` checks that hub `10a+1` links to the `x1` hubs of its sector-mates and the `x2` hubs of the previous sector's ASes. For east, it checks that `10a+2` links to its sector-mates' `x2` hubs and the next sector's `x1` hubs.
- [ ] **Step 4: Run, expect PASS**; then the existing hardware tests (`cargo test --locked --test a4_hardware`).
- [ ] **Step 5: Commit** — `feat(hardware): Place caches at the west or east IXP and check partners`

### Task 2: West vs east comparison

**Files:**
- Create: `tools/valuation/cache_ixp.py`, `tools/valuation/test_cache_ixp.py`
- Modify: `Makefile` (target `cache-ixp`: `python3 -m tools.valuation.cache_ixp $(ARGS)`)

**Interfaces:**
- Consumes: `world_variant.write_variant`, `world_variant.run`, `RunError`; `try-hardware.py` via subprocess (`python3 tools/try-hardware.py IN OUT --as A ITEM`).
- Produces:
  - `@dataclass(frozen=True) class CacheRow: failure: str; side: str; utility: dict[int, float]  # owner + partners; error: str | None`
  - `def compare(world: Path, *, owner: int, west_partners: list[int], east_partners: list[int], program: Path, sim: Path, runner=run, build=build_variant) -> list[CacheRow]`
  - `def render(rows: list[CacheRow], owner: int) -> str`: per failure, one row per side, Δ vs a no-cache baseline per AS, and a `served` column
  - CLI `python3 -m tools.valuation.cache_ixp --as A --west B,C --east D,E [--world worlds/practice/full.toml] [--program submission/switch.wasm]`

- [ ] **Step 1: Write the failing tests** with fake `runner` and `build`:
  - `baseline_west_east_per_failure`: 3 failures × (baseline, west, east) = 9 runs requested, in that order.
  - `delta_vs_baseline_per_as`: baseline `{1: 100, 29: 80}`, west `{1: 120, 29: 95}` → Δ `+20.00` and `+15.00`.
  - `partner_not_served_marked`: AS 5 is listed east only → its west cell shows `not served`.
  - `bad_partner_refused_before_any_run`: `--west 5` for AS 1 → exit 1 with try-hardware's message, and the runner is never called.
  - `variants_cleaned_up`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then one real comparison that mirrors W2: owner AS 29 (sector 7), west IXP 7 partners from sectors 6–7, east IXP 0 partners from sectors 7 and 0. Paste the table into the commit body, and note that practice seats are stand-ins.
- [ ] **Step 5: Commit** — `feat(valuation): Compare shared cache placement at west and east IXPs`
