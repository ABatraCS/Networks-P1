# SDD ledger — plan: docs/superpowers/plans/2026-11-18-agreement-generator.md

No separate spec (plan header says so); rulings are provisional.

## Preflight (2026-11-18)

| Plan claim | Checked | Result |
|---|---|---|
| `examples/agreements/shared_cache/w2_west_ixp7/Cargo.toml` layout | read | `[workspace]` first, edition 2024, cdylib, sdk path `../../../../switch_program_sdk`, release opt-level "s", lto, strip |
| Template sources `examples/agreements/<kind>/src/lib.rs` | listed | transit, peering, paid_peering exist; backup_oneway/settle.rs.in exists |
| `joint_bid` template | read | `examples/agreements/joint_bid/src/lib.rs` charges a `fee` term — NOT the no-payment body; the no-payment body is shared_cache/w2_west_ixp7 (`input.out()`) |
| Term names = `input.term("…")` literals | grep | backup_oneway calls `input.term(name)` from a `const PRICES` table of `(class, "price_x")` — regex misses them |
| Macro asserts | read sdk macro | 2–4 parties, ≤16 terms, 1–8 reads, world 1–4, rounds 1–9 — match plan |
| Term value text | read sdk macro | `stringify!($value)` goes into `na.deal`, so `0.80` vs `0.8` changes the contract text |
| state.json map | python | `worlds["2"]["map"]` is a list of `{as_id, sector, slot, team, ai}`; top-level `as_of` |
| Readings CSVs | ls | `runs/readings-w{1..4}-r{1..3}.csv` exist |
| wasm target | rustup | `wasm32-unknown-unknown` installed |
| Plan 1 CLI | plan 1 text | `a4_settle_check --wasm PATH --world W --rounds 2,3 [--runs DIR]` — matches Task 3 call |

## Rulings

- Ruling: joint_bid template body = the shared_cache crate's `use` line + `fn settle` returning `input.out()` (not examples/agreements/joint_bid, which charges a fee) — plan text says "returns input.out() and makes no payment" — cost if wrong: one template file swap
- Ruling: template files hold only `use` lines, any `const`, and `fn settle` (no `//!` lines); lib_rs prepends `//! <doc>` — two `//!` blocks would duplicate the header — cost if wrong: cosmetic
- Ruling: template term names = every `input.term("X")` literal plus every `(N, "X")` entry of a `const PRICES` table — backup_oneway reads its terms through PRICES — cost if wrong: lint misses a backup term, settle reads 0
- Ruling: `load` parses floats with `parse_float=Decimal`; integer-valued terms render with no decimal point, others as `str(Decimal)` (keeps `0.80` as written) — `stringify!` puts the text in the contract — cost if wrong: contract text differs from hand-written crates by trailing zeros
- Ruling: Plan 2 Task 1 runs while Plan 6 Task 1's review runs (read-only); any Plan 6 or Plan 7 fix waits for this implementer to finish — one committer at a time — cost if wrong: none (order only)
- Ruling: Spec.terms values are Decimal/int (not float) per the parse_float ruling; reads warning matches written or normalized form (0.5 and 0.50) — cost if wrong: one type annotation
Task 1: dispatched (BASE 884fdb90; sonnet)
Task 1: implementer DONE (43e395e4): 26 tests; non-joint kinds with party count != 2 not rejected (not in brief); added template_term_names(kind)
Task 1: review dispatched (884fdb9..43e395e, sonnet)
Task 1: complete (884fdb9..43e395e, review clean; templates match sources line for line; lint limits match SDK asserts incl. boundaries)
Task 1: minor (deferred): non-joint kinds with party count != 2 not linted (templates use only parties 0,1 — extra parties silently ignored; one-line check); only over-limit values tested, not at-limit; load ignores unknown fields / no term-shape validation; team suggestion cutoff 0.6 only
Ruling: lib_rs writes `//! ` before every line of a multi-line doc (`//!` alone for blank lines), and team names/terms/kinds/reads all go through one Rust string-literal escaper (`\` and `"`) — Focus 2 — cost if wrong: none
Ruling: lib_rs layout copies examples/agreements/shared_cache/w2_west_ixp7/src/lib.rs (macro `switch_program_sdk::agreement_program!`, fields settle/world/parties/links/cap/rounds/terms/reads, one term or reads entry per line) — the hand-written crates are the reference — cost if wrong: whitespace only
Task 2: brief ready; waits for Plan 6 Task 3 implementer (one committer at a time)
Task 2: dispatched (BASE cba629d0; sonnet)
Task 2: implementer DONE (94178208): 36 tests; rendered Cargo.toml identical to w2_west_ixp7; lib.rs differs only by hand-written rounds comment
Task 2: review dispatched (cba629d..9417820, sonnet)
Task 2: review package review-cba629d0..94178208.diff; reviewer dispatched now
Task 3: brief ready (task-3-brief.md); waits for the commit slot (Plan 8 Task 1 implementer running)
Ruling: the cap warning matches `cap \$<amount> reached` only — a4_settle_check prints both "cap $60 reached" and "cap $60 not reached" (tests/a4_settle_check.rs:71,77), so a substring "reached" test would warn on every run — cost if wrong: none
Ruling: build runs `cargo build --release --target wasm32-unknown-unknown --manifest-path <crate>/Cargo.toml`, adding `--locked` only when <crate>/Cargo.lock exists (a fresh crate has none; --locked would fail) — reproducibility house rule — cost if wrong: first build of a new crate resolves deps freshly
Ruling: Step 5's w2_west_ixp7 regression spec lives in a temp dir and goes in the report, not committed; Step 5 may build a4_settle_check with `cargo build --locked --release --bin a4_settle_check` (Makefile:66) — plan says "write the spec", no file path — cost if wrong: user adds one example spec
Task 2: complete (cba629d..9417820, review clean)
Task 2: minor (deferred): render.py:34 _rust_string leaves \n raw and a bare \r breaks rustc (escape \n \r \t or lint control chars); render.py:44 _doc_comment splits only on \n (use splitlines); render.py:38 int() on non-finite Decimal raises unnamed error (only if spec load admits NaN/Infinity); no test for newline/CR in read, name or doc
