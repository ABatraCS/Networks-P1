# Egg 37 (Netflix live bursts): plan for a third claim

Written 2026-11-08, after C19 and C20 lost. 6 of 30 claims remain
([EGGS_LEFT.md](../../submissions/EGGS_LEFT.md)).

**Status (2026-11-08).**
- Steps 2-5 are built. Step 1 was skipped because we have no access to
  the winning team, so N = 7 was set from practice structure alone.
- Claim gate:
  - 1 holds. Persistence has a margin of 2 bursts. The anchor has at
    least 9,682 packets against 390 and a 974 B mean against 750 B.
  - 2 holds: 21 of 108 runs differ from C19, all of them tagged.
  - 3 is **unmet**.
  - 4 holds except the rebuild from COMMIT, which waits for a commit.
- H4 is a detector test, not an off world, because it reads YES.

## Summary

- **The target is unchanged.** Netflix live, 10.17.72.200/32 inside
  Netflix's 10.17.72.0/24 at S3, sends 1000 B TCP 2 s on / 2 s off, all
  run, to its 12 viewers at S8.
- **Real data now says it is an egg, not base.** It is the third of
  three .200 /32 carve-outs in the truth runs. The other two were eggs 12
  and 13, and both are won.
- **C19 and C20 most likely lost on a near miss that said YES.** The best
  candidate is Netflix live bursting for only part of the run. C19 says
  YES after just 3 bursts (about 10 s). Second is a burster at S3 outside
  Netflix's /24, which the anchor below fixes.
- **Recommendation.**
  - First ask the team that won it what their rule required (see
    [§5](#5-how-we-avoid-losing-a-third-time)).
  - Meanwhile finish the anchored pair, with the burst count as a
    constant.
  - Send only once the claim gate below passes.

## 1. Is it an egg? Evidence from real data

| Evidence | Source | What it says |
|---|---|---|
| Egg list entry, and the hint from a team that won it: "another netflix egg, where the host repeatedly sends TCP packets to a peer with burst timing" | user; colleague | An egg of this shape exists and has been won |
| Netflix live is the only sender in a Netflix range with burst timing. It sends 292 pkt/s for 2 s, then 2 s of nothing, all run, fully acked | truth runs 1-3; [CANDIDATES.md #5](../../submissions/egg-hunt-nov6/CANDIDATES.md) | It matches the hint |
| The truth runs have three /32 carve-outs, all at host .200: the Fortnite player (S2), the Prime member (S7) and Netflix live (S3). The first two were eggs 13 (C22) and 12 (C16) | `worlds/truth-like/run1.toml`; [SUBMITTED.md](../../submissions/SUBMITTED.md) | Carve-outs have been eggs every time we've claimed one |

**Against.**
- The kit's `amazon` preset makes exactly this shape.
- Practice's Amazon bursts 8 s on / 8 s off from 0 s in every run and is
  base, not an egg.
- The truth runs have every egg on, so they can't show an egg-off run.
  That trap cost C11, C12 and C21 on S6->S7.

The carve-out pattern is the one piece of evidence that separates egg
from base. It wasn't weighed when C19 was sent.

## 2. How claim runs vary, from claims we won

- **One wrong run in ten loses the claim**
  ([practice-check.py](../../scripts/practice-check.py), as the server
  scores).
- **Placement is fixed.** Rules tied to one switch won: C14 at S3, C16 at
  S7 and C22 at S2.
- **A carve-out stays inside its parent's /24 and runs all run.** C16
  (egg 12) required the bot's own /24 to hold bursting shoppers. It also
  required the bot to be steady for 36 consecutive seconds. It won, so
  every on run had the bot in place from about 3 s or earlier.
- **Only addresses, host numbers and rates move.** Practice runs move
  rates by ±25% and never change packet size, on/off timing or prefix
  length ([worlds/practice](../../worlds/practice/README.md)).
- **Near misses each break one clause of the egg.**
  - Egg 21: the link comes back.
  - Egg 22: the pause lasts only 2 s, or another customer pauses.
  - Egg 23: the 50 addresses are spread over the whole run, or there are
    many packets to few addresses.
  - Two of the three practice eggs have a near miss that is the same
    event at a smaller extent in time.

## 3. Why C19 and C20 lost: the candidates

Both were right on every local run (81 of 81 and 93 of 93). Our worlds
encode our own guesses about near misses, so those pass rates say little.
C20 says YES wherever C19 does. So "on runs with timing outside
1.5-2.5 s" can't be the whole story: C20 would have caught those runs.

| # | Wrong run | Evidence | Fix |
|---|---|---|---|
| H1 | Near miss: Netflix live bursts 2/2 for only part of the run (3 or more bursts), YES | Two of three practice eggs have a near miss like this. C19 needs only 3 bursts | **Persistence**: require N linked bursts |
| H2 | Near miss: another S3 customer (Vault, or a Vault /32) bursts 2/2, YES | Vault is the only other customer at S3. Practice's "another customer" near miss sat at another switch, where C19 already says NO | **Anchor** (built) |
| H3 | Near miss: Netflix live bursts 2/2 to hosts that aren't its peer, YES | "to a peer" is a clause of the hint. C19 never looks at destinations | **Destination guard** (not built) |
| H4 | Near miss: Netflix main bursts while Netflix live is steady, YES | None either way | No clean fix (see §4) |
| H5 | Netflix live's bursts also run in egg-off runs | Against: the carve-out pattern (§1) | None possible in the detector |
| H6 | On run whose bursts start after about 29 s, NO | Against: C16's carve-out ran all run | None |
| H7 | The instruments fail in claim runs, NO | Against: S3 logging won twice (C14, C18), and 100 ms per-source bins won at S2 (C22). Run 3 shows no spoofing or scans at S3 | None |
| H8 | Near miss with timing inside 1.5-2.5 s, YES | Against: practice near misses are far from the egg (2 s against 12 s) | None |

H1 to H4 are all ways C19 said YES on an off run. Each guard below can
only turn C19's YES into NO. So this claim can win only if C19 lost on an
off run, which is where the evidence points.

## 4. The detector

YES when a host at S3 sends TCP in about 2 s bursts, N times in a row,
and another, steady host in its /24 looks like Netflix.

| Part | What | State |
|---|---|---|
| Measure ([program.rs](src/program.rs), [switch.rs](src/switch.rs)) | S3 counts TCP data (kind 0, protocol 6) coming in from host ports. For each source it keeps packets and bytes, in a 64-bucket, 5-way table (320 sources). The controller turns the counters into exact 100 ms bins over 0-39 s, plus totals as of 39 s | Built |
| Burst rule ([rule.rs](src/rule.rs)) | C19's rule, not widened. A bin is "on" at a quarter or more of the source's median nonzero bin, which must be at least 5. A burst is 15-25 on bins with an off bin on each side. A gap is 15-25 off bins | Built |
| Persistence | Bursts joined by gaps, **N or more** in a row (C19 used 3). See the table below | To do: one constant |
| Anchor ([anchor.rs](src/anchor.rs)) | Another source in the burster's /24 sends at least 390 packets averaging at least 750 B (Netflix 988 B, Vault 500 B) | Built |
| Steady anchor | The anchor must itself fail the burst rule. Otherwise two 1000 B bursters in one /24 would anchor each other. Netflix main is steady in every truth run | To do |
| Log ([record.rs](src/record.rs)) | Each burster and every source in its /24, at most 16. Each is a 797 B record of 390 bins plus packet and byte totals, so at most 12,752 B against the 24,576 B cap. An inconsistent capture logs an invalid marker | Built |
| Detector ([detect.rs](src/detect.rs)) | Reruns the rule, the anchor and the steadiness check on the logged counts | Built except the steadiness check |

**Choosing N.** A sender silent until start s gets floor((37 − s)/4) + 1
whole bursts before 39 s.

| N | Latest start still YES | Near misses rejected | Matches |
|---|---|---|---|
| 3 (C19) | 29 s | under about 10 s of bursts | C19, which lost |
| 4 | 25 s | under about 14 s | practice's latest egg start (20.9 s), with margin |
| 7 | 13 s | under about 26 s | C16's carve-out, steady for 36 of 39 s |

**The anchor's own risk** is an on run where Netflix live has no
Netflix-like neighbour. C16 says the carve-out stays in its parent's /24.
Practice says packet sizes don't change. Netflix sends about 16,000
packets per run, far above 390, even at 0.75× rate.

**H4 has no clean guard.**
- Requiring the burster's own packets to average within 1% of 1000 B
  leaves a thin margin: Netflix averages 988 B, 1.2% away.
- Requiring the anchor to out-send the burster fails if the near miss
  keeps Netflix live steady at 1.872 Mbit/s. Netflix bursting averages
  about 1.3 Mbit/s.
- Leave H4 open.

**The destination guard (H3)** would need a per-source destination /24
key and count in the table stage. That is more state in a stage already
at its memory limit. Build it only if the winning team's rule checks
destinations.

## 5. How we avoid losing a third time

**What went wrong before.**
- C19 went out on local pass rates. It had nothing outside our own worlds
  showing which near misses it would face.
- C20 changed one parameter against the practice evidence, which keeps
  magnitudes fixed. It tested no new hypothesis and spent a claim.
- Neither claim asked what the winning team's rule looked like. C17 and
  C22 both won with another team's rule.

**Get new evidence first, cheapest first.**
1. **Ask the team that won it** about their rule:
   - Bursts over how long, or how many?
   - Tied to Netflix's range, or to one switch?
   - Any check on the destination?
   - Any timing tolerance?
2. **The egg list entry.** Its exact text, number and category.
   - Eggs 12 and 13, the carve-outs, are Traffic. Egg 9 is the only
     Traffic egg left.
   - "Customer" would point at eggs 2-6, which are a customer's own
     behaviour, as egg 1 was.

**Claim gate.** Send only when all of these hold:
1. **Each guard names the hypothesis it closes** (H1-H3) and holds on
   every truth run with a wide margin.
2. **Differential test against C19's archived pair**
   ([claim-netflix-burst](../../runs/submit/claim-netflix-burst/)).
   - The new pair agrees with C19 on every local world except the near
     misses built for H1-H3.
   - On those, C19 says YES and the new pair says NO. That proves each
     world really reproduces the failure it is meant to.
3. **Evidence from outside our own worlds** backs at least one of H1-H3,
   from step 1 or 2 above. Without it, say plainly that this claim will
   probably lose too.
4. **The usual checks pass:**
   - unit tests in both builds;
   - full-trace audits checking bins, totals and /24 coverage;
   - every world at loads 1.0, 1.25 and 1.5;
   - a crash check on the practice truth worlds;
   - a byte-identical rebuild from COMMIT.

## 6. Steps

1. **Ask the winning team, and read out the egg list entry.** Set N and
   decide on the destination guard from the answers.
2. **Steady anchor, test first.** Add tests in [anchor.rs](src/anchor.rs)
   and [detect.rs](src/detect.rs), then the check.
3. **Persistence.** Set N in [rule.rs](src/rule.rs). Update the rule's
   tests and the logger's late-start tests.
4. **Worlds** (`scripts/make-netflix-burst-worlds.py`).
   - On worlds:
     - Netflix and Netflix live re-addressed together. This replaces
       run08, which moves Netflix live alone and now reads NO by design.
     - Netflix at 0.75× rate.
     - Netflix with an egg-1-style side channel: under 500 B, about
       7.5 packets/s.
     - Starts at the latest start N allows.
   - Off worlds:
     - H1: bursts for 10, 14 and 26 s only.
     - H2: a Vault /32 at .200 bursting 2/2, and Vault itself bursting
       2/2.
     - H4: Netflix main bursting 2/2, which documents the gap.
5. **Checks.**
   - `make check-netflix-burst`.
   - The differential test against C19's pair.
   - Update the README's measured block, the `lib.rs` header and the
     generator header.
6. **Package and ask.** Package the claim directory, then bring the gate's
   answers to the user before branching, committing or submitting.
