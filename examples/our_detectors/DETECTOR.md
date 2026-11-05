# Building a claim detector

How we build a detector for one egg, as egg 24 (S1-S2 asymmetric delay)
was built and won (egg 14, The one-way slow link). Follow it for every
new egg. `examples/our_logger/NOTES.md` has the harness, the print tool
and the TinyVM limits; `SUBMITTING.md` has the claim rules.

## What a claim is

- Two files: `switch.wasm` (our_logger, built with the egg's own claim
  feature) and `detect.wasm` (one crate in this workspace).
- The server tries the claim on every egg we haven't won. Each egg has
  10 fixed runs on the hidden 3x5 grid, with the log capped at
  **24 KB**. Right on all 10 wins the egg, and one wrong answer loses it.
- **A claim wins one egg at most**, so each egg gets its own detector,
  its own switch build and its own claim.
- Every egg is present in all three truth runs. Each truth run has its
  own seed, so **don't hardcode seconds**. A place (a link, a switch, a
  customer) has held still so far: eggs 14 and 20 were won with fixed
  places.

## The steps

1. **Pick the egg from a truth run.** Read `submissions/run*/FINDINGS.md`
   and `CLAIMS.md`. Write down:
   - what it looks like in the truth log: which records, which switches
     and seconds;
   - what could look the same without being it. Those are the near
     misses.
2. **Log the fewest kinds of record that show it** (the minimal claim
   log). Add a cargo feature to `examples/our_logger` (as `delay` does)
   that:
   - picks the logging switch (`LOGGER`), next to or on the egg's place;
   - lets only the switches that matter send reports;
   - sends only the record kinds the detector reads;
   - stays well under 24 KB at load 1.5 with truth run 1's background.
     Egg 24's log is 4.4 KB. Smaller logs don't lose records to the cap
     or to the logging switch's event budget.

   Add `make logger-<name>` with its own `--target-dir target/<name>`.
   Add the feature's unit tests to `make test`: what is sent, and by
   whom.
3. **Build the test worlds (a separate agent from the detector's).**
   Add `scripts/make-<name>-worlds.py`, writing `worlds/<name>/` and its
   `answers.toml` (egg number, a name, each world at loads 1.0, 1.25 and
   1.5). Start from `scripts/make-asym12-worlds.py`: practice truth
   run-c moved onto the grid, plus truth run 1's background.
   - **Positives:** the egg as observed, then other sizes, times and
     directions that should still count.
   - **Negatives:** the background alone, with the egg taken out. The
     background includes the other eggs we've seen, so it must not
     contain this one.
   - **Near misses:** the same mechanism a bit too small, at a
     different place (another link, switch or customer), or with a
     different shape (one outage instead of a flap, symmetric instead of
     one-way). Also another cause that gives a similar signal
     (congestion instead of a planted delay).
   - **Check every world produced what it claims,** with the truth
     logger and `print`, or `simlog_dump`. Note measured numbers in the
     README (e.g. "4.0 Mbit/s on 2->1 at load 1").
   - `worlds/<name>/README.md`: one line per world, with what it is and
     why.
4. **Write the detector:** `examples/our_detectors/<name>/`, a member of
   this workspace. Read the log through `log_views`.
   - The module doc is the design: what is measured, the rule, every
     threshold and why it sits where it does (with [user] or [claude]
     on each choice), and the real-network analogue. Copy
     `egg24_asym_delay/src/lib.rs`'s header.
   - Thresholds sit between the closest near miss and the weakest
     positive, with margin on both sides.
   - It must not break on a lost record, a log cut at the cap, or an
     empty log (answer false).
   - Unit tests on hand-built records, including the near-miss shapes.
5. **Combine and run.** Add `make check-<name>`:
   `scripts/practice-check.py --worlds worlds/<name> --switch <claim build> --detect <detector> --egg N`.
   - It must score every run right.
   - Where the records it reads are in a truth run's log, the detector
     should say true on `submissions/run1/team.log`.
   - Measure the claim log's size on the worlds: the biggest, at 1.5.
6. **Make sure the switch can't crash:** run the claim build on the
   three practice truth worlds moved onto the grid
   (`scripts/make-grid-world.py`) at loads 1.0, 1.25 and 1.5. A crash
   on any one of the 10 hidden runs loses the egg.
7. **Package the claim** in `runs/submit/claim-<name>/`, built from the
   branch tip:
   - `switch.wasm` and `detect.wasm`;
   - `SHA256SUMS` (`sha256sum detect.wasm switch.wasm`);
   - `COMMIT`: the commit both were built from.

   `.gitignore` keeps `runs/submit/claim-*/`. Our teammate uploads these
   two files as they are. Once there's a reply, add `RESULT.txt` with it.
8. **One PR per detector,** based on `abatra/log-gaps` (or on the PR it
   needs, if two detectors share a logger feature). The body has:
   - what the detector reads and its rule;
   - how the egg shows in the truth run, with the numbers;
   - each world (yes, no and near miss) and what it tests;
   - where each boundary is set, and the closest world on each side of
     it;
   - the `make check-<name>` table and the claim log's size;
   - the crash check;
   - the files to submit.

## Rules

- **Don't touch `docs/LIMITS.md`.** Stage commit paths explicitly
  (`git add <path>`), never `-A` or `.`.
- **Designs must be realistic.** No simulator-only tricks. Name the
  real-network analogue: OWAMP, SNMP counters, BFD, NetFlow, and so on.
- **Log every design choice** as [user] or [claude]: in the detector's
  module doc, and in `examples/our_logger/DESIGN.md` for a logger
  feature.
- **Keep edits to shared files additive and at the end of lists:**
  `our_logger/src/lib.rs`, `Makefile`, the workspace `Cargo.toml`.
  Several detector PRs are open at once. Add new `cfg!(feature)` arms
  without rewriting old ones.
- **Truth-run records** (LINKS, ROUTES, MINTTL, egress cells) aren't in
  the plain claim build. A detector that needs one adds it to its own
  claim feature and keeps the log under 24 KB.

## Pitfalls we've hit

- **A loose rule loses on near misses, even for the right egg.** Egg 30
  (Mapper's traceroute from S4, any TTL of 8 or under) scored 39 of 39
  on our worlds and failed on the server. We blamed it on Mapper's
  probing being a habit, but claim 10 (local egg 34) then won the same
  traffic as egg 7, The traceroute, by asking for the ladder itself:
  every TTL 0-7, in order, from one UDP sender, all run. Build the near
  misses that check each part of the egg (`worlds/ladder`) before
  claiming. A habit that is in every run is still in every egg's "off"
  runs, so a detector for one can't win: ask whether the thing could
  be a customer's normal behaviour (Fastly's fan-out, Sync's rhythm).
- **A claim isn't packaged until its files are on GitHub.** One agent
  built the files and left them uncommitted. Finish with
  `git ls-tree -r origin/<branch> runs/submit/`.

- **The logging switch** spends its 80 events a second on punts and
  report copies. On a busy logger (S7 in truth run 1), its keepalives
  get lost, and it logs false one-sided silences. Prefer both-ends
  rules, and a quiet logging switch.
- **LATENCY is written last** in the full build and gets cut first
  when the log fills. A claim feature that needs it should send little
  else.
- **A world agent's background** can contain the egg it's meant to
  test. Check the negatives with `print` before trusting a pass.
- **Stale detector wasm** reads a new record tag as end of log, and
  answers false everywhere. Rebuild (`make detectors`) after any change
  to the record format.
- **Worktrees** sometimes start at an old commit. Check `git log -1`
  before you build.
