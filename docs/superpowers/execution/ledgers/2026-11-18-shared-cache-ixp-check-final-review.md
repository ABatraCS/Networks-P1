# Final review: Shared Cache IXP Check (992f5f9f..9aee3b27)

Commits: 3fb56972 (Task 1, `tools/try-hardware.py`), 9aee3b27 (Task 2, `tools/valuation/cache_ixp.py`).
Excluded: 60565de3 (Plan 1). Reviewer: opus, 2026-11-19.

**Verdict: With fixes.** Critical 1, Important 3, Minor 13.

The placement half (Task 1) is correct and backward compatible. The comparison half (Task 2) reports
partner numbers from a world in which the cache cannot reach its partners the way the game delivers
it, so its west-vs-east ranking for partners is wrong. Fix it before anyone uses `make cache-ixp` to
choose an install IXP. Installs are irreversible and due at the Round 4 cutoff (2026-11-19 22:00 CT).

## Strengths

- **Backward compatibility is byte-identical.** I diffed old (992f5f9f) and new output for these items:
  - full.toml AS 1: `cache`, `cache cache`, `shared-cache=2,3,4`, `shared-cache=29,30`,
    `low-latency cache shared-cache=2`, `shared-cache=`, `cache shared-cache=4,32`;
  - practice.toml AS 5: `cache`, `shared-cache=6,7,4`.

  All match. The fixture `tools/fixtures/try_hardware_cache_as1.toml` is tracked and matches the old
  code. The controller checked this too.
- **`ixp_hub` passes for every AS on both sides in both practice worlds.** Cross-ring links use
  switch 10a+5, so they never trip it. Ruling R-A (ignore the crossing, access and Tier-1 links) is
  sound.
- **Partner refusals name the partner, its sector and both of its IXPs (Focus 1).** The ring wrap
  (Focus 3) and the hand-edited world refusal (Focus 4) are covered. `shared-cache@east=` places on
  10a+4 with the shared share (Focus 5).
- **`compare` builds both variants before any run.** A bad partner therefore costs no sim time.
  Variants are unlinked in `finally`, and a `RunError` or `JSONDecodeError` stays isolated to its
  own cell.
- **The suite passes on a clean checkout.** I ran it in a clean worktree at 9aee3b27, with no
  `target/` and no wasm:
  - `tools.test_try_hardware`: 18 OK;
  - valuation discover: 19 OK, 1 skipped.

  No test reads a gitignored path or needs a build artifact.

## Issues

### Critical

**C1. The variants have no owner–partner peering, so partner deltas are wrong in sign and ranking.**
- **Where:**
  - `tools/valuation/cache_ixp.py:26-35` (`build_variant`);
  - `tools/valuation/cache_ixp.py:37-56` (`compare`). The baseline is the unmodified `world`.
- **Cause:**
  - `worlds/practice/full.toml` has no `[[a4.agreement]]` blocks. Every inter-AS flow, including
    the cache's traffic to partner homes, leaves the owner over its Tier-1 link.
  - That link is congested (tier1_in ≈74k drops, tier1_out ≈52k).
  - In the game, a shared cache reaches a partner only over the owner's IXP link through a signed
    peering:
    - `docs/a4-auction-2-items.md`: "over the owner's IXP link to them";
    - `a4-notes/round-decisions.md` Auction 2 rows, which the plan names as spec;
    - `a4-notes/auction-2-results.md` §1: every partner has a signed peering with us.
- **Evidence:** I made scratchpad sim runs with owner 29, west partners 30,31,26 and east partners
  30,31,2, under no failure. The second run adds four zero-payment peerings (29↔30, 31, 26, 2) to the
  baseline and both variants.

  | AS | Tool now, west | Tool now, east | With peering, west | With peering, east |
  |---|---|---|---|---|
  | 29 (owner) | +120.08 | +120.08 | +153.91 | +153.91 |
  | 30 (served both) | −13.35 | −11.51 | +115.52 | +118.00 |
  | 31 (served both) | +1.6 | +1.3 | +132.76 | +131.32 |
  | 26 (west only) | −0.49 | +6.65 (not served) | +111.22 | −0.43 |
  | 2 (east only) | +1.55 (not served) | +4.02 | −9.22 | +119.48 |

  - Served partners show a loss where they gain about $115–$130.
  - AS 26 and AS 2 rank the wrong way round: the tool says the side that does not serve them is
    better.
  - The owner's own delta is understated by ≈$34.
- **Failure scenario:**
  - A teammate runs `make cache-ixp` for W1, W3 or W4 and sees that the side serving a partner
    *costs* that partner.
  - They install at the other IXP and strand the partner. The joint file still binds them for
    Rounds 4–9.
  - The 9aee3b27 commit body repeats these numbers as the "real comparison".
- **Fix:**
  - In `compare`, write one peered base with `world_variant.write_variant` + `with_block`. It needs
    one peering block for each owner–partner pair in the union of `west_partners` and
    `east_partners` that `agreement_pairs` does not already list.
  - Use that base as the baseline and as the input to both `build_variant` calls.
  - Use the block format in `tests/a4_hardware.rs`: `parties`, `links = [[a, b, "peer"]]`,
    `agreement_peering.wasm`, `terms = { }` and `caps`.
  - Alternatively, refuse with a clear message when a pair has no agreement.
  - Add a test that every world passed to the runner holds those pairs.
  - Record the corrected comparison in a follow-up commit or note. The 9aee3b27 body cannot be
    amended once shared.
- **Origin:** The plan's tasks omit the peering, although its named spec includes it. Implementers
  skipped the AGENTS.md reading list (ledger Ruling), and neither task review caught the gap.

### Important

**I1. The failure scenarios never touch the owner or its partners.**
- **Where:** `tools/valuation/cache_ixp.py:13` (`FAILURES`).
- **Problem:**
  - `landslide.toml` cuts only the crossings of AS 1 and AS 2.
  - `storm.toml` hits ASes 3, 4, 15, 16, 9, 10, 27, 28, 19, 20, 23, 24 and 6, plus hub 81's IXP port.
  - For owner 29, neither touches 29, 30, 31 or 26. Only AS 2's crossing appears, in landslide.
- **Failure scenario:**
  - The landslide and storm rows repeat the "none" row (+120.08 three times). The team reads this
    as robustness.
  - The question that separates west from east goes untested: which IXP port outage cuts which
    partners off the cache. Storms hit our pass in ≈41% of rounds.
  - The plan's goal ("compares … under no failure, landslide and storm") is met only nominally.
- **Fix:**
  - Generate owner-targeted failures (owner's west IXP port, east IXP port, crossing) as scratch
    files beside the variants.
  - At minimum, print which ASes each failure hits, and warn when none of the owner and partners is
    hit.
  - This also fixes Minor M12: the failure files assume full.toml.

**I2. `MainTest` globs every `.sweep-*` in the real repo, and `.sweep-*` is not gitignored. The test
fails whenever another tool leaves a variant behind.**
- **Where:**
  - `tools/valuation/test_cache_ixp.py:96-107`;
  - `.gitignore` (no `.sweep-*` entry). The ledger deferred this as a minor; I raise it.
- **Observed:**
  - Earlier in this review, `worlds/practice/.sweep-agreement.toml` from the sibling sweep plan was
    present.
  - `python3 -m unittest tools.valuation.test_cache_ixp` gave 8 tests, 1 failure (AssertionError
    on the glob).
  - The file has since gone, so the failure is intermittent. It recurs after any concurrent or
    SIGKILLed `cache-ixp` or sweep run, because `finally` does not run on SIGKILL.
  - Leftovers then show as untracked files and can be staged by accident.
- **Fix:**
  - Compare a before/after snapshot of `.sweep-cache-*` only, or run `main` against a temp copy of
    the world.
  - Add `worlds/practice/.sweep-*` to `.gitignore`.

**I3. No test checks that partners are actually served, or that `@east` reaches the variant.**
- **Where:**
  - `tools/test_try_hardware.py:58`, `:68`, `:71`: acceptance tests assert only no-raise.
  - `tools/test_try_hardware.py:74`: Focus 2 checks distinct prefixes, not the `to` lists.
  - `tools/test_try_hardware.py:136-137`: the CLI test checks only switch 14.
- **Mutation evidence:** I ran each mutation in the clean worktree and restored it afterwards.
  - Mutation `served = [a]` at `tools/try-hardware.py:114`, which drops every partner: all 26 tests
    pass.
  - Mutation in `build_variant` (`cache_ixp.py:28`) that always passes `@west`: all 26 tests pass.
  - Mutations that drop partners in `main` or `build_variant`, or swap the sides' partner lists, are
    caught only by accident. The `MainTest` refusal test happens to fail. No positive check
    catches them.
- **Current code is correct.** In the west variant, caches 324 and 326 on switch 293 serve the homes
  of AS 26, 29, 30 and 31. In the east variant, the caches on switch 294 serve the homes of AS 2,
  29, 30 and 31.
- **Failure scenario:**
  - A regression silently stops serving partners, or builds the east variant at the west IXP.
  - Every test stays green, and the comparison shows ≈0 partner deltas.
- **Fix:**
  - Assert that each cache's `to` list holds exactly the homes of the owner plus the side's
    partners. Do this for `add_cache` and the CLI.
  - Cover both caches in the Focus 2 test.
  - Add a `build_variant` test on the practice world that checks the access switch and the served
    homes per side.

These raise two Task 1 deferred minors to Important: "acceptance tests assert only no-raise" and
"Focus 2 test does not check `to` lists".

### Minor

- **M1. A docstring example is now refused.**
  - Where: `tools/try-hardware.py:5` (`--as 1 shared-cache=2,17`), copied at
    `Round-3-update-agent-pickup.md:99`.
  - Why: AS 17 is in sector 4, so the example raises.
  - Fix: use `2,3` or `29`.
- **M2. A refusal prints a traceback.**
  - Where: `tools/try-hardware.py:150-175`.
  - Why: a `ValueError` from `add_cache` or `ixp_hub` is not caught.
  - Fix: catch it and raise `SystemExit(str(e))`.
- **M3. `cache@east=5` silently ignores its partners.**
  - Fix: refuse `=` on `cache`.
- **M4. The east cache prefix lies in the west block.**
  - Detail: `10.a.64+…` is in `10.a.0.0/17` (switch 10a+1).
  - Impact: harmless while apps are open-loop. It would misroute if replies were ever modelled.
  - Fix: add a comment, or use a 10.a.192+ range for east only (west stays byte-identical).
- **M5. `--help` shows no description.**
  - Where: `tools/valuation/cache_ixp.py:87`.
  - Why: `description=__doc__` is `None`, because the module has comments but no docstring.
- **M6. The try-hardware subprocess has no timeout.**
  - Where: `tools/valuation/cache_ixp.py:30`.
  - Impact: a hang blocks the run.
- **M7. Variant files have fixed names.**
  - Where: `tools/valuation/cache_ixp.py:26-35` (`.sweep-cache-{side}.toml`).
  - Impact: concurrent runs overwrite each other.
  - Fix: use a unique suffix.
- **M8. `make cache-ixp` builds nothing it needs.**
  - Where: `Makefile:79-80`.
  - Why: it has no prerequisite for the sim binary or the program wasm, and after C1 it will also
    need `make practice-programs` for `agreement_peering.wasm`.
  - Fix: add prerequisites, as `settle-check` does.
- **M9. Hard-to-read code (ledger deferral, agreed).**
  - `tools/valuation/cache_ixp.py:78-79`: the `widths` expression is hard to read.
  - `tools/valuation/cache_ixp.py:62`, `:86`: long lines.
- **M10. The test helper `cache_switches` hardcodes AS 1 and repeats the 64–127 filter.**
  - Where: `tools/test_try_hardware.py:25-28` (ledger deferral, agreed).
  - Detail: it matches only the `10.1.` prefix.
- **M11. An owner not in the world fails with a bare `KeyError`.**
  - Fix: refuse by name, as is already done for partners.
- **M12. The failure files assume full.toml even with a different `--world`.**
  - Where: `tools/valuation/cache_ixp.py:13`.
  - Fix: see I1.
- **M13. A line in the `add_cache` docstring exceeds 150 characters.**
  - Where: `tools/try-hardware.py:100` (ledger deferral, agreed).

## Rulings and deferrals

| Item | Judgement |
|---|---|
| R-A: `ixp_hub` ignores crossing, access and Tier-1 links | Sound |
| Implementer concern (a): `add_cache` always calls `ixp_hub` | Sound; it is the intent of Focus 4 |
| Implementer concern (b): counter over 10.a.64–127 | Sound. It counts apps (two per cache), so prefixes are 65/66, then 73/74, and so on. They are distinct up to about 7 caches. |
| Build both variants before any run | Sound |
| An unserved cell shows Δ plus "not served" | Sound |
| `JSONDecodeError` isolated per run | Sound |
| Stand-ins owner 29 / 30,31,26 / 30,31,2 | Sound as stand-ins. The numbers they produced are wrong (C1). |
| Implementers skip the AGENTS.md reading list | Cost materialized: the peering requirement in the named spec was missed (C1) |
| T1 deferred minor: acceptance tests assert only no-raise | **Raised to Important** (I3) |
| T1 deferred minor: Focus 2 test does not check `to` lists | **Raised to Important** (I3) |
| T1 deferred minors: `cache_switches` 10.1; 150+ character docstring line | Minor (M10, M13) |
| T2 deferred minor: no `.sweep-*` gitignore | **Raised to Important** (I2) |
| T2 deferred minors: `widths` expression; long lines | Minor (M9) |

## Declined to judge

- 60565de3 (Plan 1) and the internals of `world_variant`: these are out of scope (excluded, or
  owned by another plan).
- Whether shared caches stack in the game (W2 runs two units): the simulator and docs do not
  settle it.
- Whether the owner's Δ being identical at west and east is realistic: I did not audit how the
  simulator serves cache traffic to the owner's far-town homes.
- Whether practice-world dollar values predict game dollars: the worlds, partners and traffic
  differ. The tool ranks sides; it does not forecast.
- Whether helping top-five partners hurts the grade: that is a strategy question, not code. The
  grade's scoring function is unannounced.

## Recommendations

1. Fix C1 first, then rerun the owner-29 comparison and record the corrected table. Do this before
   anyone uses the tool to choose an install IXP (Round 4 cutoff, 2026-11-19 22:00 CT).
2. Fix I1 in the same pass, so the failure rows actually measure placement.
3. Fix I2 and I3, and add the `.sweep-*` gitignore entry.
4. Fix the minors opportunistically; M1 and M8 are one-liners.
5. Process: briefs should quote the spec's game-mechanics lines verbatim (here, "reaches a partner
   only over the peering") when implementers skip the reading list.

## Assessment

**Ready to merge? With fixes.** Task 1 can merge as is, apart from the I3 tests and minors. Task 2's
output must not guide an install decision until C1 is fixed. Today it reports served partners as
losing money, and it reverses the side ranking for partners served at only one IXP.
