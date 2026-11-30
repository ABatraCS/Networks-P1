# Agreement Traffic Tab Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A site tab that shows, per world, round and agreement link, the traffic that crossed it and which ASes it moved between.

**Architecture:** `tools/site/agreement_traffic.py` reads the cached decoded replay (`tools/traffic/replay.export_path`), counts unique border packets per neighbour, direction, source AS, destination AS and class, and joins them with agreements in force (`tools/traffic/routes.agreement_links`), the statement, the readings and the switch diary (`routes.decode`, `routes.selected_routes`). `server.py` serves it at `/api/agreement-traffic`; `agreement-traffic.html` renders it.

**Tech Stack:** Python 3 standard library, `unittest`, plain HTML/JS (no network URLs).

**Spec:** `docs/superpowers/specs/2026-11-30-agreement-traffic-design.md`

## Global Constraints

- Local files only; no website access.
- Real Mb = bytes x 8 / 1e6 / scale, scale = our Tier-1 link `bandwidth_bps` / (`network.tier1_link.capacity_mbps` x 1e6) from `rules.json` (same rule as `tools/traffic/replay.py`).
- A packet counts once per (neighbour, direction), so loops do not inflate it.
- Errors are reported in the round's `errors` list, never swallowed.
- Page shows `state_as_of` and says to check numbers on the website.

## Review Focus

- Round with no replay: row still shows agreements, payments and metered Mb; `replay` is null and `errors` names the missing replay. Test in Task 2.
- Neighbour with traffic but no agreement in `state.json`: row still appears with empty `agreements`. Test in Task 2.
- Transit we sell (we are the seller): no "carried only its own traffic" flag. Test in Task 2.
- Packet that loops across the same border many times: counted once per direction. Test in Task 1.
- Tier-1 (AS 100) is never a row. Test in Task 2.

---

### Task 1: Border mix from a decoded replay

**Files:**
- Create: `tools/site/agreement_traffic.py`
- Test: `tools/site/test_agreement_traffic.py`

**Interfaces:**
- Produces: `border_mix(jsonl: Path, as_id: int, tier1_capacity_mbps: float) -> dict[tuple[int, str, int, int, str], float]` keyed `(neighbour, "out"|"in", src_as, dst_as, class_name)` to real Mb. Class: `"cache"` when the source subnet is 65 or 66, else the class of `replay.endpoint(src)` or `replay.endpoint(dst)`, else `"other"`.

- [ ] **Step 1: Write failing tests** (`BorderMixTest`) on a temp jsonl with our hubs 131/132 (owner 13), neighbour switch 181 (owner 18), Tier-1 switch (owner 100, link `bandwidth_bps` 4e6 so scale 0.1), 1000-byte packets:
  - `test_our_packet_to_neighbour_and_beyond`: egress of 13->18 and 13->21 on the AS18 link gives `(18,"out",13,18,"Video") == 0.08` and `(18,"out",13,21,"Video") == 0.08`.
  - `test_inbound_from_beyond_and_transit`: ingress on the AS18 link of 21->13 and 18->9 gives `(18,"in",21,13,…)` and `(18,"in",18,9,…)`.
  - `test_loop_counts_once`: the same packet id egressed three times on the AS18 link counts 0.08 once.
  - `test_cache_class`: source subnet 65 gives class `"cache"`.
- [ ] **Step 2: Run** `python3 -m unittest tools.site.test_agreement_traffic -v`; expect ImportError/FAIL.
- [ ] **Step 3: Implement `border_mix`**, raising `ValueError` when the Tier-1 scale is missing or ambiguous.
- [ ] **Step 4: Run** the same command; expect PASS.
- [ ] **Step 5: Commit** `feat(site): Count border traffic by neighbour and AS pair`.

### Task 2: Per-round link rows and flags

**Files:**
- Modify: `tools/site/agreement_traffic.py`
- Test: `tools/site/test_agreement_traffic.py`

**Interfaces:**
- Consumes: `border_mix`.
- Produces: `link_rows(as_id, team_by_as, legs, me, statement, readings, mix, diary) -> list[dict]` (pure) and `build(roots, log_roots=(), replay_roots=()) -> dict` with keys `state_as_of`, `rounds` (each: `world`, `round`, `as_id`, `replay`, `log`, `errors`, `links`). Link keys: `neighbour`, `team`, `agreements` (`id`, `kind`, `side`: `"we buy"|"we sell"|"mutual"`), `received`, `paid`, `metered` (`out`/`in`: `mb`, `on_time_mb`), `replay` (`out`: `to_them`, `ours_beyond`, `for_others`; `in`: `from_them`, `beyond_to_us`, `for_others`), `pairs` (`direction`, `src`, `dst`, `class`, `mb`), `label`, `routes_used` (logged selections only), `flags`.
- Flag texts: `"We buy transit here, but none of our traffic went beyond this AS"` (we buy transit, replay present, `ours_beyond` and `beyond_to_us` both 0, some traffic); `"Peer and transit agreements on one link: routing follows one label, every file bills"`.

- [ ] **Step 1: Write failing tests** (`LinkRowsTest`): Rapid-Otters-like row gets the transit flag and the peer+transit flag; a sold-transit row gets neither; a neighbour with traffic and no legs appears with `agreements == []`; AS 100 never appears; `mix=None` gives `replay is None` and no transit flag. `BuildTest.test_round_without_replay_reports_it` on a temp root (statement, readings, state.json, no replay) expects `errors` to name the missing replay.
- [ ] **Step 2: Run**; expect FAIL.
- [ ] **Step 3: Implement** `link_rows` and `build` (cache `border_mix` per jsonl path and mtime; diary failures go to `errors`).
- [ ] **Step 4: Run**; expect PASS. Then check real data: `build([Path("runs")], replay_roots=[Path("runs")])`, W4 R4, AS18 row: `replay.out.to_them ≈ 37.04`, `ours_beyond == 0`, transit flag present.
- [ ] **Step 5: Commit** `feat(site): Join border traffic with agreements per round`.

### Task 3: API route, tab and page

**Files:**
- Create: `tools/site/agreement-traffic.html`
- Modify: `tools/site/server.py`, `tools/site/tabs.py`, `tools/site/shell.html`
- Test: `tools/site/test_agreement_traffic.py`

- [ ] **Step 1: Write failing tests**: `/api/agreement-traffic` returns 200 JSON with `rounds` on an empty root; page has no `https?://` URL, fetches `/api/agreement-traffic`, shows `state_as_of` and "on the website"; `tabs.TABS` has slug `agreement-traffic`.
- [ ] **Step 2: Run**; expect FAIL.
- [ ] **Step 3: Implement** the route, tab entry, nav link and page (world and round buttons, one table, `<details>` per row for pairs, flags in the alert colour; styles from `agreements.html`).
- [ ] **Step 4: Run** `python3 -m unittest discover -s tools/site -t .`; expect only the known `test_route_exposure` failure.
- [ ] **Step 5: Commit** `feat(site): Add the Agreement traffic tab`, then push and open the PR.
