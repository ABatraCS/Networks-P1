# Agreement Generator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `python3 -m tools.agreements.new spec.json` turns a short JSON spec into a buildable agreement crate, builds it, writes the flat `.rs`/`.wasm` copies, and refuses specs that fail lints, so each new file takes one command instead of a hand-copied crate.

**Architecture:** A stdlib Python package `tools/agreements/`. `spec.py` loads and lints the spec against `runs/state.json` and the chosen settle template. `render.py` writes `Cargo.toml` and `src/lib.rs`. `build.py` runs cargo and copies the outputs. `new.py` is the CLI. The settle bodies are template files copied once from the existing crates. After the build, the generator runs the Plan 1 binary (`a4_settle_check`) on the latest readings to print the contract and check the cap.

**Tech Stack:** Python 3 stdlib, `unittest`; cargo with `wasm32-unknown-unknown`; the `agreement_program!` macro in `switch_program_sdk`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, and how the shared-cache crates were built by hand on 2026-11-18 (`examples/agreements/shared_cache/`).

## Global Constraints

- Generates files only. It never uploads, offers or signs anything (R34); the person does that on the website.
- Crate path: `examples/agreements/<group>/<name>/`; package name `<group>_<name>`, lowercased, non-alphanumerics → `_`.
- `Cargo.toml` starts with an empty `[workspace]` table (the root workspace otherwise claims the crate). Copy the rest of the layout from `examples/agreements/shared_cache/w2_west_ixp7/Cargo.toml`. The SDK path is `os.path.relpath` from the crate to `switch_program_sdk`.
- Build: `CARGO_TARGET_DIR=<repo>/target cargo build --release --target wasm32-unknown-unknown` in the crate. Copies go to `<group>/<name>.wasm` and `<group>/<name>.rs`.
- `/examples/agreements/` is gitignored. The tool prints the `git add -f <crate>/Cargo.toml <crate>/Cargo.lock <crate>/src/lib.rs` line and does not run git.
- Every number read from `runs/state.json` is printed with its `as_of`.
- TDD, `python3 -m unittest discover -s tools/agreements -t .`; Conventional Commits wrapped at 72 columns.

## Review Focus

1. A team name with different case or spacing from the map (`bevo_baddies` vs `Bevo_Baddies`): the error suggests the closest map name and does not guess.
2. Reads text containing `"` or `\`: rendered as valid Rust string literals.
3. An existing crate directory: refused unless `--force`; `--force` rewrites only `Cargo.toml` and `src/lib.rs`, never `Cargo.lock` or `target/`.
4. `runs/state.json` missing or with no map for the world: the team lint is skipped with a printed warning, not a crash.
5. Plan 1's binary not built, or no readings for the world: the cap check is skipped with a printed reason; the crate is still built.

## Spec format

```json
{"group": "shared_cache", "name": "w2_west_ixp7", "kind": "joint_bid", "world": 2,
 "doc": "Joint bid on the World 2 shared cache, 25 cr per party, for our west IXP (7).",
 "parties": ["JalebiStreet", "Rapid Otters", "Burst Lanterns", "bevo_baddies"],
 "links": [], "cap": 0, "rounds": 3,
 "terms": [["bid", "shared_cache", 100], ["share_1", "cr", 25], ["share_2", "cr", 25], ["share_3", "cr", 25], ["share_4", "cr", 25]],
 "reads": ["A joint bid of 100 cr on the shared cache: ..."]}
```

`kind` ∈ `transit`, `peering`, `paid_peering`, `backup_oneway`, `joint_bid`. `links` items are `[x, y, label]` with party names.

---

### Task 1: Spec loading and lints

**Files:**
- Create: `tools/agreements/__init__.py`, `tools/agreements/spec.py`, `tools/agreements/test_spec.py`
- Create: `tools/agreements/templates/{transit,peering,paid_peering,backup_oneway,joint_bid}.rs.in`: the `use` lines and `fn settle` from `examples/agreements/<kind>/src/lib.rs`; for `backup_oneway` from `examples/agreements/backup_oneway/settle.rs.in`; `joint_bid` returns `input.out()` and makes no payment.

**Interfaces:**
- Produces:
  - `@dataclass(frozen=True) class Spec: group, name, kind, world: int, doc: str, parties: list[str], links: list[tuple[str,str,str]], cap: int, rounds: int, terms: list[tuple[str,str,float]], reads: list[str]`
  - `@dataclass(frozen=True) class Finding: level: str  # "error" | "warning"; message: str`
  - `def load(path: Path) -> Spec`
  - `def template_body(kind: str) -> str`
  - `def lint(spec: Spec, state: dict | None) -> list[Finding]`

- [ ] **Step 1: Write the failing tests** (state fixture: `{"as_of": "T", "worlds": {"2": {"map": [{"as_id": 26, "team": "Rapid Otters"}, ...]}}}`)
  - `rejects_five_parties` / `rejects_seventeen_terms` / `rejects_nine_reads_lines` / `rejects_world_5` / `rejects_ten_rounds`: each yields one error. These mirror the SDK macro's asserts (2–4 parties, ≤16 terms, 1–8 reads, world 1–4, rounds 1–9).
  - `rejects_team_not_in_world_map`: party `Rapid Otter` → error contains `Rapid Otters` as the suggestion.
  - `rejects_template_term_missing_from_spec`: kind `transit`, terms without `refund` → error names `refund`. Term names are every `input.term("…")` in the template body.
  - `rejects_link_to_unlisted_party`.
  - `joint_bid_shares_must_match_parties_and_sum_to_bid`: 3 parties with 2 shares → error; shares 25+25+25 with bid 100 → error; a joint bid with links → error.
  - `warns_when_term_value_not_in_reads`: price 0.5 with no `0.50` or `0.5` in any reads line → one warning.
  - `accepts_the_w2_west_cache_spec`: the example above, with a matching state map → no errors.
  - `missing_state_skips_team_lint_with_warning`: `state=None` → one warning, no error.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.agreements.test_spec -v`.
- [ ] **Step 3: Implement** `load`, `template_body` and `lint`. Use `difflib.get_close_matches` for the team suggestion.
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(agreements): Add agreement spec loader and lints`

### Task 2: Rendering

**Files:**
- Create: `tools/agreements/render.py`, `tools/agreements/test_render.py`

**Interfaces:**
- Consumes: `Spec`, `template_body`.
- Produces: `def cargo_toml(spec: Spec, crate_dir: Path, repo: Path) -> str`, `def lib_rs(spec: Spec) -> str`, `def package_name(spec: Spec) -> str`

- [ ] **Step 1: Write the failing tests**
  - `cargo_toml_starts_with_workspace_table`: the first line is `[workspace]`; contains `name = "shared_cache_w2_west_ixp7"`, `crate-type = ["cdylib"]` and `opt-level = "s"`.
  - `sdk_path_is_relative_to_crate`: crate `repo/examples/agreements/g/n` → `path = "../../../../switch_program_sdk"`.
  - `lib_rs_has_macro_fields`: contains `world: 2`, `links: [], cap: 0`, `rounds: 3` and `("share_4", "cr", 25)`, and starts with `//! <doc>`.
  - `reads_are_escaped`: a reads line `say "hi" \ ok` renders as `"say \"hi\" \\ ok"`.
  - `package_name_normalises`: group `Shared-Cache`, name `W2 West` → `shared_cache_w2_west`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.** Integer-valued terms render without a decimal point; the others render as written in the spec.
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(agreements): Render agreement crate Cargo.toml and lib.rs`

### Task 3: Build, copy and CLI

**Files:**
- Create: `tools/agreements/build.py`, `tools/agreements/new.py`, `tools/agreements/test_new.py`
- Modify: `Makefile` (target `agreement SPEC=...`)

**Interfaces:**
- Consumes: Tasks 1–2. Plan 1's `target/release/a4_settle_check` (optional).
- Produces:
  - `def build(crate_dir: Path, repo: Path) -> Path` (returns the built wasm; raises `BuildError` with cargo's stderr)
  - `def copy_flat(crate_dir: Path, wasm: Path) -> tuple[Path, Path]`
  - CLI: `python3 -m tools.agreements.new SPEC.json [--force] [--no-build] [--out-root DIR] [--state runs/state.json]`

- [ ] **Step 1: Write the failing tests**
  - `refuses_existing_crate_without_force`: exit 1, message contains `--force`; files unchanged.
  - `force_keeps_cargo_lock`: with `--force --no-build`, a pre-existing `Cargo.lock` is byte-identical afterwards.
  - `lint_error_stops_before_writing`: a 5-party spec → exit 1, no directory created.
  - `builds_a_peering_crate` (skip with `unittest.skipUnless` if `cargo` or the wasm target is missing): `--out-root <tmp>` with a 2-party peering spec → `<tmp>/<group>/<name>.wasm` exists, starts with `\0asm`, and stdout contains `git add -f`.
  - `cap_check_skipped_without_binary`: with no `a4_settle_check` on disk, stdout contains `cap check skipped`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.** Order: load → lint (print all findings; stop on any error) → render → write → build → copy → run `a4_settle_check --wasm <flat wasm> --world W --rounds <highest R with runs/readings-wW-rR.csv>`, if both exist → print its output. Warn if it reports `cap $N reached`.
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Regression on a real crate.** Write the spec for `shared_cache/w2_west_ixp7`, run it with `--out-root <tmp>`, and diff the built wasm's `na.deal` contract against the tracked crate's: `a4_settle_check --wasm <both> --world 2 --rounds 3` should print the same contract text. Note any difference in the commit body.
- [ ] **Step 6: Commit** — `feat(agreements): Add one-command agreement crate generator`
