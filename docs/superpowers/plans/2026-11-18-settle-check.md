# Settlement Check CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `make settle-check WASM=f.wasm W=4 R=2,3` prints an agreement's contract text, what each party would have paid on our downloaded readings for those rounds, and whether the cap bound.

**Architecture:** Two library modules in `src/a4/`: `readings_csv.rs` parses a downloaded `runs/readings-wW-rR.csv` into `wire::ReadingW`, and `settle_check.rs` maps deal parties to AS ids, runs `a4::settle::settle` per round (signed caps and unbounded caps) and renders the report. A thin binary `src/bin/a4_settle_check.rs` wires the arguments. The input is built with the existing `Deal::agreement(ids).input(epoch_ms, round_ms, readings, outages)`.

**Tech Stack:** Rust 2024, `competitive_net_sim` library (feature `wasm`), clap 4.

**Spec:** No separate spec. The requirements are this header, the Global Constraints and R16/R18 in `AGENTS.md` ("Do not sign a program whose payments you have not checked").

## Global Constraints

- Offline only: reads a local wasm and `runs/readings-*.csv`. No network, no website.
- `settle_check` needs wasmtime: gate it with `#[cfg(feature = "wasm")]` and declare the bin with `required-features = ["wasm"]`, so `cargo build --no-default-features --bin a4_export_audit` still works.
- Readings CSV header, exact: `from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time`.
- Dollars print with 2 decimals; negative means the party receives (the sign `a4::settle::settle` uses).
- The CSV has no outages: always print `outages: none supplied (outage-based refunds not checked)`.
- TDD; Conventional Commits wrapped at 72 columns.

## Review Focus

1. Deal party codes that differ from the CSV's team names (`"123"` vs `123455`, `"JAL"` vs `JalebiStreet`): the error names the unmatched code, lists the known `team=AS` pairs and says to pass `--as CODE=ID`.
2. A deal with a party absent from our CSV (a 3–4 party joint bid): print `readings cover only links touching AS <ours>` and still run.
3. A wasm without an `na.deal` section: exit 1 with `no na.deal section: build it with agreement_program!`.
4. A program that traps or runs out of fuel: that round prints `paid nothing: <error>` (R16); later rounds still run; exit 0.
5. Several rounds: round N+1 gets round N's returned `state` and `rounds_run` = N's index + 1, starting at 0.

---

### Task 1: Readings CSV parser

**Files:**
- Create: `src/a4/readings_csv.rs`
- Modify: `src/a4/mod.rs` (add `pub mod readings_csv;`)

**Interfaces:**
- Produces:
  - `pub struct RoundReadings { pub our_as: u32, pub teams: BTreeMap<String, u32>, pub epoch_ms: u64, pub round_ms: u64, pub readings: Vec<wire::ReadingW> }`
  - `pub fn parse(text: &str) -> Result<RoundReadings, String>`

- [ ] **Step 1: Write the failing tests** (in-module `#[cfg(test)] mod tests`; no wasm needed)

```rust
const HEAD: &str = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time\n";

#[test]
fn parses_rows_into_readings_and_team_map() {
    let csv = format!("{HEAD}13,JalebiStreet,18,Rapid Otters,0,0,5,1,Web,1000,900,50,50,0,0\n18,Rapid Otters,13,JalebiStreet,1,5,10,2,Video,2000,2000,0,0,10,10\n");
    let r = parse(&csv).unwrap();
    assert_eq!(r.our_as, 13);
    assert_eq!(r.teams["Rapid Otters"], 18);
    assert_eq!((r.epoch_ms, r.round_ms), (5000, 10000));
    assert_eq!(r.readings[1].class, 2);
    assert_eq!((r.readings[0].on_time, r.readings[0].late, r.readings[1].returned), (900, 50, 10));
}

#[test]
fn rejects_wrong_header() {
    assert!(parse("a,b\n1,2\n").unwrap_err().contains("header"));
}

#[test]
fn rejects_file_with_no_common_as() {
    let csv = format!("{HEAD}1,A,2,B,0,0,5,1,Web,1,1,0,0,0,0\n3,C,4,D,0,0,5,1,Web,1,1,0,0,0,0\n");
    assert!(parse(&csv).unwrap_err().contains("no AS appears in every row"));
}
```

- [ ] **Step 2: Run, expect FAIL** — `cargo test --locked --lib readings_csv` → unresolved `parse`.
- [ ] **Step 3: Implement `parse`.** Split on commas (the CSV has no quoted fields; error naming the line if a row has ≠15 fields). `our_as` = the one AS id present in every row as `from` or `to`. `epoch_ms` = `(end_s − start_s) × 1000` of the first row, rounded. `round_ms` = max `end_s` × 1000.
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(settle-check): Parse downloaded readings CSV into meter readings`

### Task 2: Party mapping, per-round settlement and report

**Files:**
- Create: `src/a4/settle_check.rs` (`#[cfg(feature = "wasm")]` in `mod.rs`)
- Create: `tests/common/mod.rs` (move `template(name) -> Vec<u8>` here from `tests/a4_settle.rs`; that file then uses `mod common;`)
- Create: `tests/a4_settle_check.rs`

**Interfaces:**
- Consumes: `readings_csv::RoundReadings`; `deal::Deal::{read, agreement, show}`; `settle::{settle, SettleLimits}`.
- Produces:
  - `pub fn load_deal(module: &[u8]) -> Result<Deal, String>`
  - `pub fn party_ids(deal: &Deal, teams: &BTreeMap<String, u32>, overrides: &BTreeMap<String, u32>) -> Result<Vec<u32>, String>`
  - `pub struct RoundResult { pub round: u32, pub pay: Vec<f64>, pub uncapped: Vec<f64>, pub error: Option<String> }`
  - `pub fn check_rounds(module: &[u8], deal: &Deal, ids: &[u32], rounds: &[(u32, RoundReadings)], limits: &SettleLimits) -> Vec<RoundResult>`
  - `pub fn render(deal: &Deal, ids: &[u32], our_as: u32, results: &[RoundResult]) -> String`

The transit template (`examples/agreements/transit`) has parties `AAA`, `BBB`, price $0.30/Mb, `min_on_time` 0.90, refund $10, cap $60. One Mb is 125,000 bytes.

- [ ] **Step 1: Write the failing tests** in `tests/a4_settle_check.rs` (`#![cfg(feature = "wasm")]`). Helper `round(mb_each_way, on_time_fraction) -> RoundReadings` with `teams = {AAA:1, BBB:2}`, `our_as = 1`, `epoch_ms = 5000`, `round_ms = 10000`.
  - `transit_template_pays_price_per_mb_both_ways`: 50 Mb each way, all on time → `pay == uncapped == [30.0, -30.0]` (±0.005).
  - `cap_binds_and_report_says_so`: 150 Mb each way → `pay [60,-60]`, `uncapped [90,-90]`; `render` contains `cap $60 reached`.
  - `refund_applies_below_min_on_time`: 50 Mb each way, half on time → `pay [20,-20]`.
  - `unmatched_party_lists_known_teams`: `teams = {Alpha:1}` → `party_ids` error contains `AAA`, `Alpha=1` and `--as`.
  - `override_maps_party_code`: `overrides = {AAA:1, BBB:2}`, empty teams → `Ok(vec![1, 2])`.
  - `missing_deal_section_is_explained`: `load_deal(b"\0asm\x01\0\0\0")` error contains `no na.deal section`.
  - `fuel_exhaustion_pays_nothing_and_continues`: two rounds, `SettleLimits { fuel: 1, ..Default::default() }` → both results have `error.is_some()` and `pay == [0.0, 0.0]`; `render` contains `paid nothing`.
  - `third_party_outside_readings_is_flagged`: `render(.., ids = [1, 2, 7], our_as = 1, ..)` contains `readings cover only links touching AS 1`.
- [ ] **Step 2: Run, expect FAIL** — `cargo test --locked --test a4_settle_check`.
- [ ] **Step 3: Implement.** `party_ids`: override first, then exact team match, else error. `check_rounds`: build the input from `deal.agreement(ids).input(...)` with empty outages, set `rounds_run` and `state` from the previous round, then run `settle` twice: with the deal's caps for `pay`, and with `f64::MAX` caps for `uncapped`. On error, record it, pay zeros, and keep the previous state. `render` = `deal.show()`, then the outages line, then per round a `party | AS | pays | uncapped` table and `cap $N reached` / `cap $N not reached`.
- [ ] **Step 4: Run, expect PASS**, plus `cargo test --locked --test a4_settle` (the moved helper).
- [ ] **Step 5: Commit** — `feat(settle-check): Run a settlement program on real readings per round`

### Task 3: Binary and make target

**Files:**
- Create: `src/bin/a4_settle_check.rs`
- Modify: `Cargo.toml` (add `[[bin]] name = "a4_settle_check"`, `path = "src/bin/a4_settle_check.rs"`, `required-features = ["wasm"]`)
- Modify: `Makefile` (target `settle-check`, add to `.PHONY`)
- Modify: `tests/a4_settle_check.rs`

**Interfaces:**
- CLI: `a4_settle_check --wasm PATH --world W --rounds 2,3 [--runs DIR (default runs)] [--as CODE=ID]...`. Reads `DIR/readings-wW-rR.csv`.
- Make: `make settle-check WASM=... W=... R=... [ARGS="--as JAL=13"]`.

- [ ] **Step 1: Write the failing test** `cli_prints_contract_and_payments`: write a temp `runs/readings-w1-r1.csv` (teams `AAA`=1, `BBB`=2, 50 Mb each way, on time), run `env!("CARGO_BIN_EXE_a4_settle_check")` with the transit wasm → exit 0; stdout contains `AAA buys transit from BBB`, `30.00` and `outages: none supplied`. Also `cli_missing_csv_names_the_path`: `--rounds 9` → exit 1, stderr contains `readings-w1-r9.csv`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement** with clap derive, the Cargo `[[bin]]` entry and the Makefile target (`cargo build --locked --release --bin a4_settle_check` then run it).
- [ ] **Step 4: Run, expect PASS**; then `make test` and `cargo build --locked --release --no-default-features --bin a4_export_audit` still pass.
- [ ] **Step 5: Acceptance on real data.** If a downloaded agreement wasm whose `would_have_paid` is in `runs/state.json` is on disk (for example #509 `w4_jal_transit.wasm`: Round 2 pays `[98.84, -98.84]`), run `make settle-check WASM=<it> W=4 R=2 ARGS="--as 123=<AS> --as JAL=13"`; it must match to the cent. Record which file was used in the commit body; if none is on disk, say so.
- [ ] **Step 6: Commit** — `feat(settle-check): Add a4_settle_check binary and make target`
