# Cross-World Rule Audit Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `make test` fails when a routing-policy exception fires in a world it was not written for, and `make rule-audit` prints, for every rule and world, which team each rule touches there and whether that is a live leak (we hold an agreement with that team in that world).

**Architecture:** Each entry in `examples/a4_switch/src/policy_rules.rs` gains an `id`. Rule metadata (intended world, worlds where it is known to fire as well, partner AS and team, needed agreement label) lives in a new `policy_rule_meta.rs`. The switch never compiles that file; its unit tests, the audit binary and the Python report do. `a4_export_audit --rules` dumps rules plus metadata as JSON. `tools/site/rule_audit.py` joins that with `runs/state.json`. The policy input carries no world number and our seat is AS13 in both W3 and W4, so this is an offline check.

**Tech Stack:** Rust (switch crate tests, `a4_export_audit`), Python 3 stdlib, `unittest`.

**Spec:** No separate spec. The requirements are this header, the Global Constraints, `a4-notes/routing-policy.md`, and the Round 3 decision-log rows on W3 #809 and W4-EXPORT-001/002.

## Global Constraints

- Our seats are fixed for the game (R2): `OUR_AS_BY_WORLD = [5, 29, 13, 13]` for W1–W4.
- No behaviour change to the policy: `make test` and `make program` give an identical `policy::announce` result. Only data and tests are added.
- `a4_export_audit` keeps building with `--no-default-features`.
- The report reads `runs/state.json` only (saved by `make site` or `pad.py refresh`) and prints its `as_of`; it makes no API call.
- TDD; Conventional Commits wrapped at 72 columns.

## Review Focus

1. A rule added later without metadata: `make test` fails and names the id.
2. `runs/state.json` seat differs from `OUR_AS_BY_WORLD` (a seat change, or a stale file): the report exits 1, naming the world and both AS ids.
3. An agreement with the partner team that is signed but whose term has not started (`in_force[0] > next round`): it does not count as in force.
4. Agreement links written with codes (`parties_as_written`, e.g. `"123"`, `"JAL"`): map them to team names before matching.
5. A world missing from `runs/state.json`: that world's rows print `no state` and do not crash.

---

### Task 1: Rule ids, metadata and the cross-world test

**Files:**
- Modify: `examples/a4_switch/src/policy_rules.rs`: add `pub id: &'static str` to `LocalOnlyNeighbour` and `PeerSwapExport` and fill it in for all six entries (`W2-EXPORT-001`, `W2-EXPORT-002`, `W1-EXPORT-001`, `W1-EXPORT-002`, `W4-EXPORT-001`, `W4-EXPORT-002`). Keep the existing comments.
- Create: `examples/a4_switch/src/policy_rule_meta.rs`
- Modify: `examples/a4_switch/src/lib.rs` (`#[cfg(test)] mod policy_rule_meta;`)

**Interfaces:**
- Produces:
  - `pub const OUR_AS_BY_WORLD: [u32; 4]`
  - `pub struct RuleMeta { pub id: &'static str, pub world: u8, pub also_fires_in: &'static [u8], pub partner_as: u32, pub partner_team: &'static str, pub needs_label: &'static str }`
  - `pub const RULE_META: &[RuleMeta]`

Metadata values, from the existing comments:

| id | world | also_fires_in | partner_as | partner_team | needs_label |
|---|---|---|---|---|---|
| W2-EXPORT-001 | 2 | — | 19 | 123455 | transit |
| W2-EXPORT-002 | 2 | — | 14 | RedBull | transit |
| W1-EXPORT-001 | 1 | — | 10 | LAN Lords | peer |
| W1-EXPORT-002 | 1 | — | 10 | LAN Lords | peer |
| W4-EXPORT-001 | 4 | 3 | 18 | Rapid Otters | transit |
| W4-EXPORT-002 | 4 | 3 | 18 | Rapid Otters | transit |

- [ ] **Step 1: Write the failing tests** in `policy_rule_meta.rs`:
  - `every_rule_has_meta_and_every_meta_has_a_rule`: the set of ids in `LOCAL_ONLY_NEIGHBOURS` ∪ `PEER_SWAP_EXPORTS` equals the set in `RULE_META`; the message lists the missing ids.
  - `every_rule_fires_only_where_declared`: for each rule, `{w : OUR_AS_BY_WORLD[w-1] == rule.our_as}` == `{meta.world} ∪ meta.also_fires_in`; the message names the rule and the undeclared worlds.
  - `ids_are_unique`.
- [ ] **Step 2: Run, expect FAIL** — `(cd examples/a4_switch && cargo test --locked policy_rule_meta)`.
- [ ] **Step 3: Add the ids and the metadata table.**
- [ ] **Step 4: Run, expect PASS**; then `make test` and `make program` (the switch builds without the meta module).
- [ ] **Step 5: Commit** — `test(policy): Pin each export rule to the worlds it fires in`

### Task 2: Dump rules as JSON

**Files:**
- Modify: `src/bin/a4_export_audit.rs` (`--rules`: print the rules and exit without reading stdin; include `policy_rule_meta.rs` by `#[path]`)
- Create: `tests/a4_export_audit_rules.rs`

**Interfaces:**
- Produces, on stdout: a JSON array; one object per rule: `{"id", "kind": "local_only"|"peer_swap", "our_as", "neighbour"?, "to"?, "dests"?, "world", "also_fires_in", "partner_as", "partner_team", "needs_label"}`.

- [ ] **Step 1: Write the failing test** `rules_flag_dumps_every_rule_with_meta`: run `env!("CARGO_BIN_EXE_a4_export_audit") --rules` → six objects; `W4-EXPORT-001` has `kind == "peer_swap"`, `to == [18]`, `also_fires_in == [3]`; `W2-EXPORT-002` has `kind == "local_only"`, `neighbour == 14`. Also `stdin_mode_unchanged`: piping `[]` without the flag still prints `{"results": [], ...}`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS**; then `cargo build --locked --release --no-default-features --bin a4_export_audit` and `make test-site`.
- [ ] **Step 5: Commit** — `feat(policy): Dump export rules and their metadata from a4_export_audit`

### Task 3: Agreements in force (shared helper)

**Files:**
- Create: `tools/site/agreements_in_force.py`, `tools/site/test_agreements_in_force.py`

**Interfaces:**
- Produces:
  - `def team_at(state: dict, world: int, as_id: int) -> str | None`
  - `def in_force(state: dict, world: int, team: str, round_n: int, label: str | None = None) -> list[int]`: ids of agreements with `team` that run in `round_n`. Covers both `agreement_files` and the older `agreements` list.

Rules for "runs in round n":
- `agreement_files` entry: `status == "signed"`, `in_force[0] <= n`, and either `n <= in_force[1]` or `renewal_declined_by is None` (it renews).
- `agreements` entry: `rounds[0] <= n`, and either `n <= rounds[1]` or `not declined`, and either `ends_before is None` or `n < ends_before`.

Label matching is on `links[*][2]` for files and `kind` for old agreements. Link names are first mapped through `parties_as_written[i] → parties[i]["team"]`.

- [ ] **Step 1: Write the failing tests** with fixtures cut from the real `runs/state.json` shapes:
  - `declined_file_ends_after_its_last_round`: #876-like (`in_force [3,3]`, `renewal_declined_by "Rapid Otters"`) → in force in round 3, not in round 4.
  - `undeclined_file_renews`: same with `renewal_declined_by None` → in force in round 4.
  - `future_term_not_in_force`: `in_force [5,7]` → not in round 4.
  - `codes_map_to_teams`: links `[["123","JAL","transit"]]` with `parties_as_written ["123","JAL"]` → found for team `123455`, label `transit`.
  - `old_form_agreement_counts`: `{"id":634,"kind":"peer","a":"network","b":"JalebiStreet","rounds":[3,3],"declined":false,"ends_before":null}` → in force for `network` in round 4.
  - `label_filter_excludes_other_kinds`: a peer file does not match `label="transit"`.
- [ ] **Step 2: Run, expect FAIL** — `python3 -m unittest tools.site.test_agreements_in_force -v`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, expect PASS.**
- [ ] **Step 5: Commit** — `feat(site): Add helper for agreements in force in a round`

### Task 4: Audit report

**Files:**
- Create: `tools/site/rule_audit.py`, `tools/site/test_rule_audit.py`
- Modify: `Makefile` (target `rule-audit`: build `a4_export_audit`, then `python3 -m tools.site.rule_audit`)

**Interfaces:**
- Consumes: Task 2's JSON and Task 3's helpers.
- Produces: `@dataclass(frozen=True) class AuditRow: rule: str; world: int; partner_team: str | None; dest_teams: list[str]; status: str` and `def audit(rules: list[dict], state: dict, round_n: int) -> list[AuditRow]`; CLI `python3 -m tools.site.rule_audit [--state runs/state.json] [--round N (default state.next_round.n)]`.

Status per (rule, world where it fires):
- `intended`: the rule's own world and the team at `partner_as` is `partner_team`.
- `TEAM MISMATCH`: its own world, but a different team.
- `LEAK RISK`: another world, and `in_force(state, w, team_at(partner_as), round_n)` is non-empty.
- `inert`: another world, and no agreement with that team.
- `NO AGREEMENT`: its own world, but no agreement with `partner_team` and `needs_label` runs in `round_n`.

Exit 1 on any `TEAM MISMATCH`, `LEAK RISK` or `NO AGREEMENT`, or on a seat mismatch.

- [ ] **Step 1: Write the failing tests:**
  - `w4_rule_in_w3_with_lucky_comets_peering_is_leak_risk`: W3 map AS18 = Lucky Comets, plus a signed W3 peer file with them → W3 row `LEAK RISK`.
  - `w4_rule_in_w3_without_agreement_is_inert`.
  - `w4_rule_without_transit_next_round_is_no_agreement`: #876-like declined file and round 4 → W4 row `NO AGREEMENT`.
  - `seat_mismatch_exits_1`: state seat W3 = 12 → exit 1, message contains `W3` and `12`.
  - `missing_world_prints_no_state`.
  - `output_starts_with_as_of`.
- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement**, printing one table: rule, world, partner team, dest teams, status.
- [ ] **Step 4: Run, expect PASS**; then run `make rule-audit` on the real `runs/state.json`. Paste the table into the commit body. On the 2026-11-18T20:27Z snapshot, W4-EXPORT-001/002 should show `NO AGREEMENT` for round 4, because #876 was declined.
- [ ] **Step 5: Commit** — `feat(site): Add cross-world export rule audit`
