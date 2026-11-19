# Rulings from completed plans

Recovered from the session transcript after the scratchpad copy was
lost. Each line is a decision taken without the user; the cost-if-wrong
clause says what to rework if it was wrong. Rulings for plans still in
progress are in `ledgers/`.

## Plan 3 — cross-world rule audit

- Ruling: work in the main checkout on the existing branch, no new branch or worktree — user memory says ask before creating a branch; plans README suggests per-plan branches — cost if wrong: commits need moving to new branches later (cherry-pick).
- Ruling: implementers skip the AGENTS.md session-start reading list; controller carries the binding rules (R34/API ban, no `make site`, no pad.py/na4.py, no .env, no push, no branch switch) in every dispatch — cost if wrong: an implementer misses context only a handout has.
- Ruling: models — implementers sonnet, task reviewers sonnet, final whole-branch review opus.
- Ruling R1: put `#[allow(dead_code)]` on each `id` field with a one-line comment (read by policy_rule_meta tests and a4_export_audit); no new warnings in `make program`/`make test`/the bin build — why: Global Constraint forbids behaviour change, a warning is noise — cost if wrong: one attribute line each.
- Ruling R2: rule_audit derives the expected seat per world from the rules JSON (`world` ∪ `also_fires_in` → `our_as`); no Python copy of OUR_AS_BY_WORLD — why: T1's test already pins those sets to OUR_AS_BY_WORLD, one source of truth — cost if wrong: a world with no rule is not seat-checked (none today).
- Ruling R3: own world → TEAM MISMATCH if team differs; else NO AGREEMENT if no in-force agreement with `needs_label`; else intended — why: a wrong team makes the agreement question moot — cost if wrong: status label order only.
- Ruling R4: CLI gets rules by running `target/release/a4_export_audit --rules` (Makefile builds it first); `audit()` and the exit-code logic stay pure functions testable on fixtures — why: plan Interfaces list no rules-file flag — cost if wrong: tests need the built binary for CLI cases.
- Ruling: one final opus review per plan over that plan's commit range; finishing-a-development-branch once at the end — all eight plans share abatra/tooling-plans — costs a second branch-wide pass if cross-plan issues slip through.
- Ruling: earlier ledger line "W3 LEAK RISK via #100/#518" was wrong (C1); corrected expectation: W2 intended, W1 NO AGREEMENT, W4 NO AGREEMENT, W4 rules in W3 inert, exit 1 — reviewer's computation + controller state check — costs a wrong team alert if the pickup doc is outdated.
- Ruling: fix wave takes C1, I1, I2, M2, M3, M5, M6 and the deferred T4 main()-with-real-binary test — all small, in the code the fix touches — costs one fix wave.
- Ruling: M1 (print driving ids with file/old namespace) deferred — after C1 no old-form agreement runs from Round 4 on (form closed at Round 3 cutoff), so collisions only affect past-round audits — costs ambiguity when auditing rounds 1-3.
- Ruling: M4 (seat check derived from rules), M7 (EVALUATOR/BUILD + alias-map duplication with routes.py), M9 (policy_rules.rs doc) deferred — low impact, refactor outside the fix — costs drift between rule_audit and routes.py.
- Ruling: M8 (labels matched without buyer/seller direction) deferred — RULE_META has no direction field; adding one is a plan change — costs a possible false "intended" if a partner holds the opposite-direction agreement with us.
- Ruling: deferred minors T1-T4 per reviewer triage: "can wait"; T4 team_at-on-missing-partner_as: no action (returns None) — reviewer checked — costs nothing.

## Plan 4 — renewal calendar

- Ruling: implementers model sonnet, reviewers sonnet, final review opus — user asked for Sonnet implementers — a stuck task escalates per fix-loop.
- Ruling: implementers skip the AGENTS.md reading list (house-rules.md) — controller has read it — an implementer may miss game context not in its brief.
- Ruling R1: only `signed` files enter the renewal table; `open`, `withdrawn`, `lapsed` AND `declined` (a proposal declined before signing) go to the per-world footer count — a declined proposal never ran — costs a missing row if `declined` ever means a signed agreement.
- Ruling R2: for an agreement that renews, if its window ends before `next_round.n - 1`, roll it forward by its own length (R19 "renews for the same number of rounds") until `last >= next_round.n - 1`; `decide_by = cutoff_text(last + 1)` — otherwise all 51 old-form rows show a past cutoff — costs a wrong decide-by date if the server already updates old-form `rounds`.
- Ruling R3: old-form `ends_before = k` means last round `k - 1`, then the file rule applies (`ends` if last >= next-1 else `ended`); `declined` True with `rounds[1]` likewise — matches the plan's `ends_before 4 → ends` test with next round 4 — costs nothing beyond R2.
- Ruling R4: old-form teams are `[a, b]` as written (team names, not AS ids); labels `[kind]`; file labels from `links[][2]`, teams from `parties[].team` — `team_at` is not needed in Task 1 — costs nothing.
- Ruling R5: Task 2 CLI imports `load_rules` from `tools.site.rule_audit` (no duplicate subprocess code); `--rules` is the game rules.json path per the plan — avoids duplicating Plan 3 code — costs a coupling between two site tools.
- Ruling R6: cutoff text format `YYYY-MM-DD HH:MMZ (YYYY-MM-DD HH:MM CT)`, with ` (rules.json)` appended for rounds read from rules.json; rules.json times converted with zoneinfo America/Chicago — plan fixes UTC+Central, leaves the exact string — costs only cosmetics.
- Ruling R2' (supersedes R2 and R3): old-form agreements never renew (Programmable-agreement-system-agent-pickup.md:30-31; Plan 3 final review C1). Old-form last = min(rounds[1], ends_before - 1 if set); `ends` if last >= next_round.n - 1, else `ended`; never `renews`; `decide_by` = "—" (nothing to decline). Signed files keep the plan's rule; a renewing file whose in_force window ends before next_round.n - 1 rolls forward by its own length (R19) — server-updated windows make this a no-op — costs a wrong decide-by date only if the server stops updating in_force.
- Ruling R7: Task 2 `rule_dependencies` uses Plan 3's fixed `in_force` (our team must be on the link, after Plan 3 fix wave) — consistent with rule-audit — costs nothing.
- Ruling: rule_dependencies(rules, state, game_rules) takes rules.json as a 3rd arg (brief said (rules, state)) — cutoff_text needs rules.json for later rounds; no other plan consumes it — costs nothing.
- Ruling: notice keyword `declin` → `declined` — 29 of 35 kept notices were others' proposals; reviewer confirmed declines and take-backs still match — cost if wrong: a decline phrased without "declined" is missed (renewal_declined_by still drives the verdict)
- Ruling: rounds after next_round use the rules.json date with next_round.cutoff's Central time of day — race_control n=651 moved cutoffs from R3 on to 22:00 CT; rules.json still says 10:00 — cost if wrong: a moved cutoff shows the wrong time until rules.json is refreshed
- Ruling: fix wave includes Minors 1,2,3,4,6; parked Minor 5 (`withdraw_asked` — undocumented, null on all 50 entries; showing it is speculative) and the T1/T2 style minors the reviewer cleared — cost if wrong: a cancellation request is not flagged

## Plan 1 — settle check

- Ruling: implementers sonnet, task reviewers sonnet, final review opus — user asked for Sonnet implementers — a stuck task escalates per fix-loop.
- Ruling: implementers skip the AGENTS.md reading list (house-rules.md) — controller has read it — an implementer may miss game context not in its brief.
- Ruling R-A: `our_as` = the AS present in every row; if several, the first row's `from` (else its `to`) — the plan's own fixture needs 13 = row 1's `from`; real files have one candidate — costs only the "readings cover only links touching AS" wording on a 2-AS file.
- Ruling R-B: `check_rounds` sets `agreement.rounds_run` = round index (0-based within the given rounds) and `agreement.state = hex(previous returned state)`, keeping the previous state on error — Review Focus 5 — costs wrong state threading only for stateful programs.
- Ruling R-C: Task 3 Step 5 acceptance: no matching downloaded wasm is on disk; implementer runs the CLI on a real CSV with the transit template instead and says "no downloaded wasm on disk" in the commit body — plan allows "if none is on disk, say so" — costs no to-the-cent check against the website until a person downloads one.
- Ruling R-D: `load_deal` maps a missing section (Deal::read's "no deal in this file (the section na.deal is missing)") to `no na.deal section: build it with agreement_program!` and passes other parse errors through unchanged — Review Focus 3 + T2 test — costs nothing.
- Ruling R-E: `party_ids` returns one id per `deal.parties` in deal order; `Deal::agreement` indexes by that order and panics on a short slice, so callers must only pass `party_ids` output — costs a panic only if a later caller hand-builds ids.
- Ruling R-A: `agreement_pairs` reads `parties = [..]` and the two-AS `a = N` / `b = N` form inside each `[[a4.agreement]]` table — the kit accepts both (mod.rs:100-112) — costs a missed double-bill refusal only for other forms.
- Ruling: "readings cover only links touching AS N" prints when ≥2 party ids differ from our_as, or our_as is not a party — a link between two other parties is invisible in our CSV — cost if wrong: a spurious or missing warning line
- Ruling: "cap $N reached" when any party's pay differs from uncapped by >0.005; an errored round prints "paid nothing: <error>" instead — plan names both lines but not the test — cost if wrong: wording only
- Ruling: review item 8 (index line for `make settle-check` in a4-notes/README.md) is not done by the fixer — a4-notes/README.md has a teammate's uncommitted edit — cost if wrong: user adds one index line by hand (listed in final message)
- Ruling: deferred Task 1-3 minors stay as the reviewer triaged (leave), except CRLF test (item 7) and state test (item 3) which go in the fix wave — reviewer triage — cost if wrong: small untested parser edges

## Plan 5 — round diff

- Ruling: implementers sonnet, task reviewers sonnet, final review opus — user asked for Sonnet implementers — a stuck task escalates per fix-loop.
- Ruling: implementers skip the AGENTS.md reading list (house-rules.md) — controller has read it — an implementer may miss game context not in its brief.
- Ruling R-A: `WorldDiff.now` is `WorldRound | None`, None exactly when `error` is set; the section then prints only the error line — a failed statement has no trustworthy figures — costs Plan 8 a None check.
- Ruling R-B: partner rows skip readings whose neighbour team is `Tier-1` — Tier-1 is not a partner and its fee is in the world row — costs a missing Tier-1 Mb row (still in tier1_fee).
- Ruling R-C: a partner with money but no readings rows gets team `?` — Global Constraints allow only statements and readings as inputs — costs a blank team name on those rows.
- Ruling R-D: make `summary._alerts` public as `summary.alerts` and update its one caller (summary.py:58); test_summary still passes — the plan allows it — costs nothing.
- Ruling: Plan 6 Task 2 runs before Plan 6 Task 1 — Task 1 edits settle_check.rs/bin/tests that Plan 1's pending final-review fix wave may touch; Task 2 consumes nothing from Task 1 — cost if wrong: none (order only)
- Ruling: partner table columns = AS, team, received, paid, net, Mb in, Mb out, $/Mb, review (net = received − paid); $/Mb = (received + paid) / (Mb in + Mb out), `—` when Mb is 0 — Review Focus 5 says "net and gross both shown" but the brief's layout has no net column — cost if wrong: one extra column
- Ruling: on-time share rows list the union of classes in now/before; a class missing on one side shows `—` for its Δ — Task 1 drops classes with offered 0 — cost if wrong: wording only
- Ruling: on-time share prints the statement's ratio unclamped (100.6% for W2 R3 Calls) — the statement is the source of truth and clamping would hide a measurement quirk a person may want to report (R30 bug window) — cost if wrong: a >100% cell
- Ruling: Review Focus 3 "money columns still print from the statement" is met by the world figure table (settlements in/out) while the partner table says `no readings`; per-partner paid_by/paid_to amounts are not shown without readings — Task 1 interface returns None when readings are missing and statements and readings are downloaded together — cost if wrong: on a round missing its CSV a person reads per-partner money from the statement JSON
- Ruling: a world missing round N prints `error: no statement for round N` and counts toward exit 1 (brief said bare text) — it reuses the render_world error path and keeps R-A (now None iff error) — cost if wrong: a partial download exits 1 instead of 0
- Ruling: WorldDiff gains defaulted `previous_error` and `season_errors` — additive; diff_round stays the only constructor — cost if wrong: none for Plan 8's named imports
