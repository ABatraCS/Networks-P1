# SDD ledger — plan: docs/superpowers/plans/2026-11-18-agreement-valuation-sweep.md

No separate spec (plan header + docs/a4-api-guide.md §5 + Round-3-update-agent-pickup.md); rulings are provisional.
Ruling: implementers sonnet, task reviewers sonnet, final review opus — user asked for Sonnet implementers — a stuck task escalates per fix-loop.
Ruling: implementers skip the AGENTS.md reading list (house-rules.md) — controller has read it — an implementer may miss game context not in its brief.

## Preflight

| Pair / task | Produces vs consumes | Finding |
|---|---|---|
| Plan 1 → T1 | `load_deal`, `Deal::agreement(&ids)` (caps = cap per party, terms millionths/1e6, links by party order) | `agreement` panics if ids shorter than deal parties — T1 must check count first (test `world_block_rejects_wrong_party_count`) |
| T1 → T3 | CLI `--world-block IDS --program-path P` | T3 calls it by subprocess |
| T2 consumes | `competitive_net_sim run-a4 WORLD --as N --program P [--failures F] --load-scale X --json OUT` | flags exist (src/main.rs:92-126) |
| T2 data | worlds/practice/{practice,full}.toml, failures/{landslide,storm}.toml | exist; neither world has an [[a4.agreement]] |
| T2 self | `agreement_pairs` | repo examples write only the `parties = [..]` form (practice.py:23, queue_bench.py:36) (R-A) |
| T3 | Makefile vars WASM/IDS/AS/PARTNER | no existing uses |
| Plan 7 → T2 | `world_variant.run`, `write_variant`, `RunError` | names match Plan 7's Consumes |

Ruling R-A: `agreement_pairs` reads `parties = [..]` and the two-AS `a = N` / `b = N` form inside each `[[a4.agreement]]` table — the kit accepts both (mod.rs:100-112) — costs a missed double-bill refusal only for other forms.
Ruling: Task 2 runs before Task 1 — Task 1 shares src/a4/settle_check.rs, src/bin/a4_settle_check.rs and tests/a4_settle_check.rs with Plan 1's pending final-review fix wave; Task 2 consumes nothing from Task 1 — cost if wrong: none (order only)
Task 2: dispatched (BASE 5f218fdb; sonnet). R-A clarified to implementer: tomllib; one frozenset of all parties per table; refuse on equal set
Task 2: implementer DONE_WITH_CONCERNS (9954a174): target/release/competitive_net_sim had no run-a4; test probes release then debug
Ruling: controller rebuilds target/release/competitive_net_sim with the Makefile's own command (`cargo build --locked --release --bin competitive_net_sim`) — the binary on disk was stale (no run-a4 in its subcommand list); Task 3's make target builds it anyway — cost if wrong: none (build artifact only)
Task 2: review dispatched (5f218fd..9954a17, sonnet)
Task 2: complete (5f218fd..9954a17, review clean)
Task 2: minor (deferred): world_variant.py:131 table with neither parties nor a/b raises bare KeyError (name the table); :164 sim exit 0 with bad JSON escapes as JSONDecodeError, not RunError (Task 3 rows would crash); test probe runs subprocess at import; long lines
Task 2: ⚠️ focus 3 (--as/--partner missing from statements) belongs to Task 3 — carry into Task 3 dispatch; ⚠️ run-a4 in --help confirmed by controller after rebuild (grep count 1)
Ruling: `world_block` returns `Result<String, String>` (brief says `String`) — test world_block_rejects_wrong_party_count needs an error and `Deal::agreement` panics on short ids — cost if wrong: Task 3 handles a Result
Ruling: CLI `--rounds` becomes `required_unless_present = "world_block"`; `--program-path` is required with `--world-block` (clap `requires`) — "exit without reading readings" means no rounds needed — cost if wrong: none
Ruling: program path is written as a TOML basic string with `\` and `"` escaped — Focus 4 (paths with spaces/outside repo) — cost if wrong: none
Task 1: brief ready; waits for Plan 5 final-fix implementer (one committer at a time)
Task 1: dispatched (BASE 4477d505; sonnet)
Task 1: implementer DONE (884fdb90): terms print alphabetically (min_on_time, price, refund) — same TOML
Task 1: review dispatched (4477d50..884fdb9, sonnet)
Task 1: complete (4477d50..884fdb9, review clean; alphabetical term order fine — kit stores terms in a BTreeMap, src/a4/mod.rs:125)
Task 1: minor (deferred): settle_check.rs:31 long line with inline plural if; no test for too many ids (code refuses via !=); --program-path without --world-block silently ignored (add requires = "world_block"); bin:115 unreachable unwrap_or_default; control chars in path not escaped
Task 3: brief ready; waits for Plan 2 Task 1 implementer (one committer at a time)
Ruling: Task 3 isolates json.JSONDecodeError per run like RunError (row shows `run failed: <msg>`) — Task 2 deferred minor; matches Plan 7 cache_ixp ruling — cost if wrong: none
Ruling: failure files resolve from the repo root (Path(__file__).parents[2]), not the world's folder — Focus 4 (world outside repo) — cost if wrong: none
Ruling: Focus 1 refusal runs before any simulator run: frozenset(--ids) in agreement_pairs(world text) → exit 1 naming the pair — two files on one pair double-bill — cost if wrong: none
Ruling: missing --as/--partner in a run's utilities becomes that outcome's error naming the AS and the world file (Focus 3) — test missing_seat_named — cost if wrong: wording only
Task 3: dispatched (BASE 43e395e4; sonnet)
Task 3: implementer DONE_WITH_CONCERNS (cba629d0): 32 valuation tests; real sweep used examples/agreements/transit AS 1 vs AS 2 (#876 wasm not on disk), 12 runs 94 s, means +776.79 / +826.33 both sides — controller: plausible (api guide §5: an agreement turns on an IXP link that otherwise carries nothing; peerings there gave ~+$600-680 each), reviewer to check
Task 3: review dispatched (43e395e..cba629d, sonnet)
Task 2 (Plan 2) takes the commit slot
Task 3: complete (43e395e..cba629d, review clean; concern resolved: Δ = with[seat] − without[seat] (sweep.py:99), none/1.0 gives +636/+650 ≈ guide's connectivity gain; transit payment zero-sum)
Task 3: minor (deferred): pair refusal checks {seat, partner}, not --ids (deviates from ruling; differs only when the block's parties differ from --as/--partner); KeyError from malformed TOML/statements escapes as traceback; dense width logic; stray `import json` inside a test
Final review: dispatched (opus, commits 9954a17, 884fdb9, cba629d only — settle_check files also carry Plan 1 commits)
Final review: dispatched now (opus); output final-review.md
