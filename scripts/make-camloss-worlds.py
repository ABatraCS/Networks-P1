#!/usr/bin/env python3
# Build worlds/camloss/: test worlds for the egg 33 claim detector on the
# hidden 3x5 grid of SUBMITTING.md (submissions/run1/FINDINGS.md #6):
# "a customer loses most of its traffic on an idle hop", Cam-B (a TCP
# customer at S6) to a host at S7.
#
#   scripts/make-camloss-worlds.py          # writes worlds/camloss/
#
# Built from scripts/make-lossy-worlds.py (an earlier attempt at the same
# loss): practice truth run C moved onto the grid, with the practice plants
# dropped, plus the customers of run 1 on the targets, plus the background
# the hidden network showed in truth run 1, without this egg:
#   - 1-6 flapping: four silences of 1.7 s between 5.9 and 19.6 s;
#   - 0-1 and 10-11 down 21.9-30.0 s;
#   - S5 down 30.9-36.0 s (its links 0-5, 5-6 and 5-10 fail);
#   - 13-14 slow both ways, 25 ms;
#   - 1-2 asymmetric, 2 ms 1->2 and 30 ms 2->1 (egg 14, already won).
# Then each world's own plants. Team log cap 24576 B, as in a claim.
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/camloss"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]

# Customers like run 1's on the two targets. Rates are at load 1 and
# scaled by the run's load.
#   - Backup: a bulk TCP transfer S12 -> S13 (run 1: ~9 Mbit/s when the
#     link allowed it, 31.7 MB in all).
#   - Dropbox-2: TCP S12 -> S13, 2 s on and 4 s off (run 1: ~0.57 Mbit/s
#     when on).
#   - Cam-A: UDP S6 -> a host at S7, ~1.25 Mbit/s (run 1, untracked).
#   - Cam-B: TCP S6 -> a host at S7, 1,000 B packets (run 1: 123 pkt/s).
#   - Cam-C and Cam-D: Cam-B's and Cam-A's twins S11 -> S12, so the same
#     mechanism can be put on another hop.
EXTRA_APPS = """[[app]]
id = 121
switch = 13
prefix = "10.31.218.0/24"
hosts = [40]
name = "Backup's peer"

[[app]]
id = 120
switch = 12
prefix = "10.8.134.0/24"
hosts = [17]
name = "Backup"
preset = "steam"
law = "aimd"
peer = 121

[[app]]
id = 123
switch = 13
prefix = "10.47.124.0/24"
hosts = [9]
name = "Dropbox-2's peer"

[[app]]
id = 122
switch = 12
prefix = "10.5.178.0/24"
hosts = [88]
name = "Dropbox-2"
preset = "amazon"
rate_mbps = 0.57
on_ms = 2000
off_ms = 4000
start_ms = 2000
peer = 123

[[app]]
id = 125
switch = 7
prefix = "10.59.113.0/24"
hosts = [5]
name = "Cam-A's peer"

[[app]]
id = 124
switch = 6
prefix = "10.31.27.0/24"
hosts = [31]
name = "Cam-A"
preset = "netflix"
proto = "udp"
rate_mbps = 1.25
peer = 125

[[app]]
id = 127
switch = 7
prefix = "10.17.224.0/24"
hosts = [12]
name = "Cam-B's peer"

[[app]]
id = 126
switch = 6
prefix = "10.19.251.0/24"
hosts = [77]
name = "Cam-B"
preset = "netflix"
rate_mbps = 0.98
peer = 127

[[app]]
id = 129
switch = 12
prefix = "10.33.40.0/24"
hosts = [3]
name = "Cam-C's peer"

[[app]]
id = 128
switch = 11
prefix = "10.33.41.0/24"
hosts = [8]
name = "Cam-C"
preset = "netflix"
rate_mbps = 0.98
peer = 129

[[app]]
id = 131
switch = 12
prefix = "10.33.42.0/24"
hosts = [6]
name = "Cam-D's peer"

[[app]]
id = 130
switch = 11
prefix = "10.33.43.0/24"
hosts = [14]
name = "Cam-D"
preset = "netflix"
proto = "udp"
rate_mbps = 1.25
peer = 131

"""


def plant(kind, **kw):
    s = f'[[plant]]\nkind = "{kind}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


BACKGROUND = (
    "".join(plant("fail", a=1, b=6, at_ms=t, for_ms=1700) for t in (5900, 9900, 13900, 17900))
    + plant("fail", a=0, b=1, at_ms=21900, for_ms=8100)
    + plant("fail", a=10, b=11, at_ms=21900, for_ms=8100)
    + "".join(plant("fail", a=a, b=b, at_ms=30900, for_ms=5100) for a, b in ((0, 5), (5, 6), (5, 10)))
    + plant("link_delay", a=13, b=14, a_to_b_us=25000, b_to_a_us=25000)
    + plant("link_delay", a=1, b=2, a_to_b_us=2000, b_to_a_us=30000)
)


def periodic(a, b, low, high=10, low_s=4, period_s=8, first_s=3, until_s=40):
    """`a`-`b` at `low` Mbit/s for `low_s` in every `period_s`, from `first_s`."""
    steps, t = [], first_s
    while t < until_s:
        steps += [[t * 1000, low], [(t + low_s) * 1000, high]]
        t += period_s
    return plant("link_capacity", a=a, b=b, steps=str(steps).replace(" ", ""))


def queue(switch, toward, packets):
    return f"[[harness.queue]]\nswitch = {switch}\ntoward = {toward}\npackets = {packets}\n\n"


def flow(src, dst, pps, proto="udp", size=1000):
    # The rate is scaled by the run's load.
    return plant("side_flow", app=src, to=dst, rate_pps=pps, size_bytes=size, proto=f'"{proto}"')




# A camera that sends each frame as one burst at line rate (10 Mbit/s for
# `on_ms`, then quiet for `off_ms`). Swapped in for Cam-B's steady row
# where a world needs it. No `law`: a fixed-rate sender, as Cam-B.
def bursty(name, on_ms, off_ms):
    return (f'name = "{name}"\npreset = "netflix"\nrate_mbps = 0.98\n',
            f'name = "{name}"\npreset = "amazon"\nrate_mbps = 10.0\non_ms = {on_ms}\noff_ms = {off_ms}\nstart_ms = 0\n')


# Cam-B as a responsive TCP sender (AIMD), for the near miss where it
# backs off on a congested hop.
AIMD_CAMB = ('name = "Cam-B"\npreset = "netflix"\nrate_mbps = 0.98\n',
             'name = "Cam-B"\npreset = "netflix"\nrate_mbps = 0.98\nlaw = "aimd"\n')


def cut(a, b, mbps, start_ms=0, end_ms=None):
    """`a`-`b` (both ways) at `mbps` from `start_ms` (to `end_ms`)."""
    steps = [[start_ms, mbps]] + ([[end_ms, 10]] if end_ms else [])
    return plant("link_capacity", a=a, b=b, steps=str(steps).replace(" ", ""))


# (file, egg 33 on, description, harness rows, plants, app swaps).
WORLDS = [
    ("run01.toml", True,
     "egg 33 as observed (best fit): 6-7 cut to 1 Mbit/s all run, and S6's port toward S7 holds 1 packet",
     queue(6, 7, 1), cut(6, 7, 1), []),
    ("run02.toml", True,
     "egg 33, another depth: 6-7 at 1 Mbit/s, S6 toward S7 holds 3 packets",
     queue(6, 7, 3), cut(6, 7, 1), []),
    ("run03.toml", True,
     "egg 33, bursty: Cam-B sends each frame as a 10 ms burst every 40 ms, 6-7 at 2 Mbit/s, S6 toward S7 holds 2 packets",
     queue(6, 7, 2), cut(6, 7, 2), [bursty("Cam-B", 10, 30)]),
    ("run04.toml", True,
     "egg 33 from mid-run: 6-7 cut to 1 Mbit/s at 15 s, S6 toward S7 holds 1 packet",
     queue(6, 7, 1), cut(6, 7, 1, 15000), []),
    ("run05.toml", False,
     "negative: the background only, no plant and no queue on 6-7",
     "", "", []),
    ("run06.toml", False,
     "negative: a small loss: S6 toward S7 holds 1 packet, no cut (Cam-B loses ~10%)",
     queue(6, 7, 1), "", []),
    ("run07.toml", False,
     "near miss: S6->S7 genuinely full: Cam-A adds an 8.8 Mbit/s UDP side flow (~11 Mbit/s offered at load 1), Cam-B fixed-rate beside it",
     "", flow(124, 125, 1100), []),
    ("run08.toml", False,
     "near miss: run01's mechanism on another hop: 11-12 at 1 Mbit/s, S11 toward S12 holds 1 packet (Cam-C and Cam-D)",
     queue(11, 12, 1), cut(11, 12, 1), []),
    ("run09.toml", False,
     "near miss: a responsive Cam-B (law aimd) on a busy S6->S7: Cam-A adds a 4.8 Mbit/s UDP side flow (full at load 1.5)",
     "", flow(124, 125, 600), [AIMD_CAMB]),
    ("run10.toml", False,
     "near miss: a short loss burst: run01's cut for 4 s only (20-24 s), S6 toward S7 holds 1 packet",
     queue(6, 7, 1), cut(6, 7, 1, 20000, 24000), []),
]
def base(seed: int, name: str, title: str, harness_rows: str = "", swaps=()) -> str:
    text = SRC.read_text()
    head, rest = text.split("[[switch]]", 1)
    body = rest[rest.index("[[app]]"):]
    body = body[: body.index("[[plant]]")] if "[[plant]]" in body else body
    body = re.sub(r"^switch = (\d+)$", lambda m: f"switch = {MOVE[int(m.group(1))]}", body, flags=re.M)
    apps = EXTRA_APPS
    for old, new in swaps:
        assert old in apps, old
        apps = apps.replace(old, new)
    body = body.replace("[workload]", apps + "[workload]", 1)
    body = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", body, flags=re.M)
    head = head[head.index("[world]"):]
    head = re.sub(r'^name = ".*"$', f'name = "{name}"', head, count=1, flags=re.M)
    head = re.sub(r"^seed = \d+$", f"seed = {seed}", head, count=1, flags=re.M)
    topo = "".join(f"[[switch]]\nid = {i}\n\n" for i in range(15))
    topo += "".join(f"[[link]]\na = {a}\nb = {b}\n\n" for a, b in LINKS)
    comment = (f"# {title}\n# Generated by scripts/make-camloss-worlds.py: do not edit. The answer is\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n" + harness_rows + "\n"


def world_text(i, on, desc, harness_rows, plants, swaps=()):
    w = base(3300 + i, f"a3-camloss-r{i:02}",
             f"Camloss test world {i:02} (egg 33 {'on' if on else 'off'}): {desc}.",
             harness_rows, swaps)
    w += BACKGROUND + plants
    w += f"[[egg]]\nn = 33\non = {'true' if on else 'false'}\na = 6\nb = 7\n"
    return w


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for the egg 33 claim detector on the hidden grid: a TCP\n"
               "# customer (Cam-B, S6 -> S7) loses most of its traffic on an idle hop.\n"
               "# Every world at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-camloss-worlds.py: do not edit.\n\n"
               '[[egg]]\nn = 33\nname = "A customer loses most of its traffic on an idle hop"\ncategory = "Link"\n\n')
    n = 0
    for w in WORLDS:
        for load in LOADS:
            n += 1
            answers += (f"[[run]]\negg = 33\nrun = {n}\non = {'true' if w[1] else 'false'}\n"
                        f"load = {load}\nworld = \"{w[0]}\"\n\n")
    for i, (fname, on, desc, rows, plants, swaps) in enumerate(WORLDS, 1):
        (out / fname).write_text(world_text(i, on, desc, rows, plants, swaps))
    (out / "answers.toml").write_text(answers.rstrip() + "\n")
    readme = README_HEAD
    for fname, on, desc, *_ in WORLDS:
        readme += f"- `{fname}` ({'ON' if on else 'off'}): {desc}.\n"
    (out / "README.md").write_text(readme + README_TAIL)


# Measured with the truth logger (make logger, S7 logs, cap raised to
# 64 KB) and `print --detail`, on the worlds as generated here. Kept by
# hand: rerun and update after changing a world.
# Measured with the truth logger (make logger, S7 logs, cap raised to
# 64 KB) and `print --detail`, on the worlds as generated here. Kept by
# hand: rerun and update after changing a world.
README_HEAD = """# Egg 33 test worlds: a customer loses most of its traffic on an idle hop

Generated by `scripts/make-camloss-worlds.py` (built from `scripts/make-lossy-worlds.py`,
whose egg 29 worlds were an earlier try at this same loss). Every world is practice truth
run C on the hidden 3x5 grid, plus the background the hidden network showed in truth run 1:
1-6 down four times for 1.7 s between 5.9 and 19.6 s; 0-1 and 10-11 down 21.9-30.0 s;
S5's links down 30.9-36.0 s; 13-14 25 ms both ways; 1-2 2 ms one way and 30 ms the other
(egg 14). Added customers (rates at load 1, scaled by the load):

- **Cam-A** S6 -> S7, UDP 1.25 Mbit/s steady (run 1: untracked, ~1.25 Mbit/s).
- **Cam-B** S6 -> S7, TCP (`netflix` preset, no `law`, so a fixed-rate sender that never
  backs off), 0.98 Mbit/s of 1,000 B packets = 123 pkt/s, as in run 1.
- **Cam-C** (Cam-B's twin) and **Cam-D** (Cam-A's twin) S11 -> S12, for the same
  mechanism on another hop.
- **Backup** (bulk TCP S12 -> S13) and **Dropbox-2** (TCP S12 -> S13, 2 s on, 4 s off),
  as in run 1.

Log cap 24576 B, as in a claim. `answers.toml` lists every world under egg 33 at loads
1.0, 1.25 and 1.5.

    scripts/practice-check.py --worlds worlds/camloss --egg 33 --switch S --detect D

## The egg in truth run 1

Cam-B sends 123 pkt/s all run (bursts of 184-186/s at 0-1, 19-20 and 38 s) and gets
exactly 40/s delivered and acked, every second: acks/sent 0.33. S6's port toward S7
refuses ~84 customer packets/s. S6->S7 carries a flat 1.57 Mbit/s of its nominal 10.
Keepalive p99 on S6->S7 is 8.65 ms, p1 at the 0.55 ms floor. Every other TCP customer in
run 1 has acks/sent 0.85 or more.

## What reproduces it here

**A `link_capacity` cut on 6-7 plus a shallow `[[harness.queue]]` at S6 toward S7.**
`link_capacity` takes whole Mbit/s only (`steps: Vec<[u64; 2]>`, src/sim/plant.rs), so
~1.6 Mbit/s can't be planted; 2 and 1 were tried.

- **2 Mbit/s + 2 packets (tried first, load 1): not enough loss.** Cam-B acks/sent 0.84
  (~103 of 123 a second), Cam-A delivered 0.83: a FIFO shares the loss. S6 p2 drops
  ~50/s. LINKS S6->S7 flat 1.99. Keepalive p99 S6->S7 8.0-8.3 ms (two 1,000 B packets at
  2 Mbit/s), close to run 1's 8.65. Offered load on 6->7 is only ~2.3 Mbit/s at load 1,
  so any cap near 1.6 loses ~30%, shared with Cam-A.
- **1 Mbit/s + 1 packet (run01): the positive.** Cam-B acks/sent 0.49 / 0.31 / 0.26
  (loads 1.0 / 1.25 / 1.5); LINKS S6->S7 flat 0.97; keepalive p99 S6->S7 8.35-9.3 ms
  (one packet ahead at 1 Mbit/s), p1 at the floor; S6 p2 drops 270-410/s.
- **What does not match run 1:**
  - Delivered is not flat: run01 gives 32-88 acks/s second to second. run02 (3 packets)
    is much flatter, 40-54/s (~49), but its keepalive p99 is ~24 ms.
  - Cam-A loses as much as Cam-B or more (0.38 vs 0.49 at load 1). Run 1's Cam-A seemed
    whole (from link totals only).
  - S6 p2 drops are ~3x run 1's 84/s: Cam-A's loss, plus Steam's acks.
  - The cut is both ways (one `bandwidth_bps` per link). Steam's data path S8 -> S7 -> S6
    collapses: tens of thousands of drops at S7 p1 and S7->S6 keepalive p99 ~330 ms (164 ms
    at 2 Mbit/s). Run 1 had 7->6 idle. **A detector should read the S6 -> S7 direction
    only.**
  - So these worlds reproduce the signal the detector sees (one TCP customer's acks/sent
    far under 0.85, its hop's LINKS far under CAPACITY, S6 p2 refusing), not run 1's exact
    mechanism. "Exactly 40/s" looks like a per-flow policer or a fractional cap this copy
    of the simulator lacks.
- Cam-B's acks agree with delivery (`app 127 received / app 126 sent`, to 0.01) in every
  world: the acks over the cut 7->6 are not lost in any number that matters.
- S6's TRAFFIC reached the log in every second of every run (only S5's 30-34 s are
  missing, its outage). S6 p2 loses ~540 report packets in run02, run07 and run09 (and
  run03 at 1.5) without a missing second.

## Worlds

"""

README_TAIL = """
## Measured

Truth logger (S7 logs, cap raised to 64 KB), `print --detail`. "Cam-B a/s" is acks/sent
over the run from `packets per second: sent / acks back` (Cam-B never has a side flow);
"per s" the range of acks a second. "LINKS" is
S7 p1<-S6 mean Mbit/s. "drops" S6 p2->S7 customer refusals over the run. "ka" keepalive
p99 on S6>S7, median / worst window, ms (p1 is at the 0.55 floor everywhere). Loads 1.0 /
1.25 / 1.5.

| World | Cam-B a/s | per s (1.0) | Cam-A deliv | LINKS | drops | ka S6>S7 |
|---|---|---|---|---|---|---|
| run01 ON | 0.49 / 0.31 / 0.26 | 32-88 | 0.38 / 0.37 / 0.31 | 0.97 / 0.97 / 0.98 flat | 10513 / 13240 / 16090 | 8.4 / 9.0; 8.4 / 9.1; 8.6 / 9.3 |
| run02 ON | 0.40 / 0.30 / 0.27 | 40-54 | 0.45 / 0.38 / 0.30 | 0.99 flat | 6383 / 9136 / 11870 | 24.1 / 25.4 |
| run03 ON | 0.27 / 0.25 / 0.22 | 72-92 (of ~325 sent) | 0.78 / 0.64 / 0.59 | 1.76 / 1.89 / 1.99 | 12983 / 15653 / 21103 | 6.2 / 8.7; 7.6 / 8.7 at 1.5 |
| run04 ON | 0.69 / 0.54 / 0.51 | 114-116 to 15 s, then 36-87 | 0.57 / 0.59 / 0.54 | 1.56 (0.95-2.53) / 1.75 / 1.94 | 6916 / 8921 / 11020 | 7.6 / 9.0 |
| run05 off | 1.00 / 1.00 / 1.00 | 122-123 | 1.00 | 2.66 / 3.22 / 3.78 | 0 | 1.1 / 1.4 |
| run06 off | 0.93 / 0.92 / 0.91 | 102-117 | 0.95 / 0.94 / 0.92 | 2.53 / 3.01 / 3.49 | 1256 / 1939 / 2802 | 1.1 / 1.3 |
| run07 off | 0.49 / 0.49 / 0.48 | 55-71 | (side flow) | 9.99 flat | 6844 / 8049 / 9258 | 32.7 / 32.9 |
| run08 off | 1.00 (Cam-C 0.40 / 0.32 / 0.26) | 122-123 | 1.00 | 2.66 / 3.22 / 3.78 (S11->S12 0.99-1.00 flat) | 0 (S11 p2: 6333 / 9059 / 11820) | 1.1 / 2.2 |
| run09 off | 1.00 / 1.00 / 0.94 | 122-123; 40-123 at 1.5 | (side flow) | 7.46 / 9.21 / 9.99 | 0 / 10 / 950 | 1.4 / 2.2; 1.9 / 31.7; 32.3 / 32.8 |
| run10 off | 0.90 / 0.86 / 0.84 | 113-117, 64-71 in 20-23 s | 0.89 / 0.88 / 0.86 | 2.35 (0.97 in 20-23 s) / 2.79 / 3.21 | 2260 / 3172 / 4219 | 1.1 / 8.7-9.2 |

Where the boundaries are:

- **Whole-run acks/sent alone does not separate the egg.** run07 (a genuinely full link)
  gives Cam-B 0.48-0.49, the same as run01 at load 1. They differ by the link: run07's
  LINKS is 9.99 flat and its keepalive p99 ~33 ms; the positives' LINKS is 0.97-1.99 of 10.
- **The mid-run positive (run04) is the weakest whole-run ratio** (0.69 at 1.0), against
  the 10% negative (run06, 0.91-0.93) and the short burst (run10, 0.84-0.90). Per second,
  run04 sits at 36-87 acks/s from 15 s to the end (24 s); run10 drops to 64-71 for 4 s
  only. A windowed rule with a duration floor (e.g. 10+ s under ~0.7) splits them; a
  whole-run ratio has little margin.
- **Another hop (run08):** Cam-C at S11 loses as much as Cam-B in run01, and S11 p2
  refuses; Cam-B and S6 are clean. A detector bound to S6's customers and the S6->S7 link
  says no.
- **AIMD (run09):** Cam-B backs off and keeps acks/sent at 0.94-1.00; at 1.5 the link is
  full (9.99) and its sent rate falls to ~86/s.
- In every world S7 p1 (S7->S6) refuses some packets (the 1-6 flap and 0-1 outage reroute
  through S7->S6); in the cut worlds it refuses tens of thousands. Read S6 -> S7 only.
"""


if __name__ == "__main__":
    main()
