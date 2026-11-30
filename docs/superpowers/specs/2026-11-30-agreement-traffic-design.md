# Agreement traffic tab: design

## Intent

Show, for each world, round and neighbour we hold an agreement with, the
traffic that crossed that link and which ASes it moved between. Purpose:
spot agreements that do not do their job, such as W4 transit #1278 from
Rapid Otters, which carried only Rapid Otters' own traffic while billing
$0.50/Mb on bytes that peering #636 carries free.

## Goals

- One table per world and round, one row per neighbour AS with an
  agreement in force that round.
- Per row: the agreements on the link (id, kind, our side), the
  statement's payment to or from that neighbour, the metered Mb from the
  readings, and the replay breakdown:
  - out: to the neighbour itself, beyond it (our traffic it took onward),
    and others' traffic we handed it;
  - in: from the neighbour itself, from beyond it (traffic it brought us),
    and traffic it handed us for others.
- Expand a row to see every source AS -> destination AS pair with Mb.
- From the round's switch log, when saved: the label our switch gave the
  neighbour and the routes our switch chose through it (AS paths; the
  log keeps only chosen routes, not every route offered).
- A flag when we buy transit from a neighbour and none of the traffic
  went beyond it, and when one link has both a peer and a transit
  agreement.

## Non-goals

- Per-destination delivery: our replay shows only our border. The
  meter's on-time share is per link and class, not per destination.
- Splitting a link's bytes between two agreements on it.
- Any website access beyond the files already saved in `runs/`.

## Constraints

- Replays are saved only for Round 4 (all worlds) and W4 Round 1. Rounds
  without a replay show metered Mb only, with a note naming the missing
  file.
- Switch logs exist for Rounds 1 and 4; other rounds show no route or
  label evidence.
- Agreement terms come from `runs/state.json` (its `as_of` is shown).

## Approaches

1. **New tab with a Python builder over the decoded replay (picked).**
   Reuses `tools/traffic/replay.py` (find and cache-decode replays),
   `tools/traffic/routes.py` (agreement legs, diary decode, selected
   routes) and `tools/money/inputs.py` (rounds, statements, readings).
   Fits the site's existing tab pattern.
2. Extend the Agreements tab. Rejected: that tab reads only
   `/api/game-state` and is about next-round coverage; mixing past-round
   replay analysis into it makes both harder to read.
3. A Rust exporter in `tools/a4_replay`. Rejected: the site's other
   replay views are Python over the cached jsonl; a second path adds a
   build step for no gain.

## Design

- `tools/site/agreement_traffic.py`: `border_mix(jsonl_path, as_id)`
  returns unique packets per (neighbour, direction, src AS, dst AS,
  class) in real Mb; `build(roots, log_roots, replay_roots)` joins it
  with agreements, statement, readings and the diary per world and
  round.
- `/api/agreement-traffic` in `server.py`; tab `agreement-traffic` in
  `tabs.py` and `shell.html`; page `tools/site/agreement-traffic.html`.
- Tests in `tools/site/test_agreement_traffic.py` with a small
  synthetic jsonl fixture, written first.

## Left to the builder

Page styling (follow `agreements.html`), sort order (largest payment,
then Mb), and how the expanded pair table is laid out.
