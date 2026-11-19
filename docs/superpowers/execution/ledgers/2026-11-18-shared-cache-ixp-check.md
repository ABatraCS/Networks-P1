# SDD ledger — plan: docs/superpowers/plans/2026-11-18-shared-cache-ixp-check.md

No separate spec (plan header + docs/a4-auction-2-items.md + round-decisions.md Auction 2 rows); rulings are provisional.
Ruling: implementers sonnet, task reviewers sonnet, final review opus — user asked for Sonnet implementers — a stuck task escalates per fix-loop.
Ruling: implementers skip the AGENTS.md reading list (house-rules.md) — controller has read it — an implementer may miss game context not in its brief.

## Preflight (worlds/practice/full.toml)

| Pair / task | Produces vs consumes | Finding |
|---|---|---|
| T1 data | AS sectors | AS1 s0, AS5 s1, AS29/32 s7; n_ixps 8 — matches plan |
| T1 data | hub 11 links | 12 (crossing), 13 (access), 1000 (Tier-1), sector-mates 21/31/41, previous sector x2 292/302/312/322 — matches plan; link 11–292 exists |
| T1 data | hub 12 links | 11, 14, 1000, sector-mates 22/32/42, next sector x1 51/61/71/81 — matches plan |
| Plan 6 T2 → T2 | `world_variant.run(world, *, program, seat, failures, load_scale, sim)`, `write_variant`, `RunError` | Plan 7 consumes these names; T2 waits for Plan 6 |
| T2 | Makefile var ARGS | also used by Plan 1 settle-check target as a make variable; separate targets, no conflict |

Ruling R-A: `ixp_hub` compares only inter-AS IXP links: it ignores the crossing (10a+1↔10a+2), the access link, and the Tier-1 (`a4.tier1_as`-owned hub) — those are not IXP evidence — costs a false pass only if a hand edit changes just those links.
Task 1: brief ready; waits for Plan 5 Task 2 implementer (one committer at a time)
Task 1: dispatched (BASE 992f5f9f; sonnet)
Task 1: implementer DONE (3fb56972): concerns — add_cache always calls ixp_hub (hand-edited world refused even for plain west cache); cache counter limited to 10.a.64-127 (10.a.128+ on 10a+4 are homes)
Task 1: review dispatched (992f5f9..3fb5697, sonnet)
Task 1: complete (992f5f9..3fb5697, review clean; ⚠️ fixture checked by controller: old add_cache(full.toml, 1, 0.5) == fixture → True; implementer concerns (a) always-ixp_hub and (b) 64-127 counter accepted by reviewer)
Task 1: minor (deferred): Focus 2 test checks distinct prefixes but not that each cache `to` list holds only its own homes/partners; test helper cache_switches hardcodes 10.1. and duplicates the 64-127 filter; add_cache docstring has a 150+ char line; acceptance tests assert only no-raise
Task 2: brief ready; waits for Plan 1 fix-wave implementer (one committer at a time); 3 failures = none, worlds/practice/failures/landslide.toml, storm.toml at load 1.0
Task 2: dispatched (BASE 60565de3; sonnet)
Ruling: build_variant writes .sweep-cache-{side}.toml via try-hardware subprocess and compare builds both variants before any run — Focus "refused before any run" — cost if wrong: none
Ruling: an unserved AS cell shows its Δ followed by `not served`, never hides the number; served column = owner + side partners — brief says the cell "shows not served" but a cache can still move an unserved AS's utility via traffic — cost if wrong: wording only
Ruling: JSONDecodeError from world_variant.run is isolated like RunError per run — Plan 6 Task 2 deferred minor — cost if wrong: none
Ruling: real comparison stand-ins owner 29, west 30,31,26 (IXP 7), east 30,31,2 (IXP 0) — mirrors W2 layout (sectors 6-7 / 7-0) — cost if wrong: commit-body example only
Task 2: implementer DONE (9aee3b27): valuation suite 19 OK; real 9-run comparison owner 29 +120.08 at west and east, AS 30 −11..−13
Task 2: review dispatched (60565de..9aee3b2, sonnet)
Task 2: complete (60565de..9aee3b2, review clean; gitignored-reads check clean)
Task 2: minor (deferred): no `.sweep-*` .gitignore entry (SIGKILL leaves untracked variant in worlds/practice/); cache_ixp.py:127 `widths` expression hard to read; long lines (:62, :86)
Final review: dispatched (opus, 992f5f9..9aee3b2 path-limited to Plan 7 files; excludes 60565de Plan 1)
