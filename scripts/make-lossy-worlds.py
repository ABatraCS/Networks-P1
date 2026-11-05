#!/usr/bin/env python3
# Build worlds/lossy/: test worlds for two claim detectors on the hidden
# 3x5 grid of SUBMITTING.md (submissions/run1/FINDINGS.md #5 and #6):
#   - egg 28, a periodic capacity drop on link 12-13;
#   - egg 29, a lossy hop on an idle link, S6 -> S7 (Cam-B).
#
#   scripts/make-lossy-worlds.py            # writes worlds/lossy/
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-grid-world.py does), with the practice plants dropped,
# plus customers that give both targets traffic to act on, plus the
# background the hidden network showed in truth run 1, with neither
# target egg in it:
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
OUT = ROOT / "worlds/lossy"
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
# `on_ms`, then quiet for `off_ms`): a 25 fps camera at 10/30 ms. Real
# cameras send this way; a shallow output buffer behind them is the
# classic microburst loss. Swapped in for Cam-B's (or Cam-C's) steady
# row where a world needs it.
def bursty(name, on_ms, off_ms):
    return (f'name = "{name}"\npreset = "netflix"\nrate_mbps = 0.98\n',
            f'name = "{name}"\npreset = "amazon"\nrate_mbps = 10.0\non_ms = {on_ms}\noff_ms = {off_ms}\nstart_ms = 0\n')


# Both cameras as truth runs 1 and 2 show them: TCP, 1,000 B, each frame a
# line-rate burst, the two bursting in the same 100 ms bins. The steady UDP
# twin (Cam-A, or Cam-D on S11 -> S12) becomes the TCP one's twin.
def cameras(on_ms, off_ms, udp_start=0, tcp_start=0, names=("Cam-A", "Cam-B")):
    cam = lambda name, start: (f'name = "{name}"\npreset = "amazon"\nrate_mbps = 10.0\n'
                               f'on_ms = {on_ms}\noff_ms = {off_ms}\nstart_ms = {start}\n')
    udp, tcp = names
    return [(f'name = "{udp}"\npreset = "netflix"\nproto = "udp"\nrate_mbps = 1.25\n', cam(udp, udp_start)),
            (f'name = "{tcp}"\npreset = "netflix"\nrate_mbps = 0.98\n', cam(tcp, tcp_start))]


# (file, egg 28 on, egg 29 on, description, harness rows, plants, app swaps).
WORLDS = [
    ("run01.toml", False, False,
     "negative: the background only (Backup fills 12-13 at ~9 Mbit/s, no plant on 12-13 or 6-7)",
     "", "", []),
    ("run02.toml", True, False,
     "egg 28 as observed: 12-13 at 4 Mbit/s for 4 s in every 8 (3-7, 11-15, ... s)",
     "", periodic(12, 13, 4), []),
    ("run03.toml", True, False,
     "egg 28, another period and depth: 12-13 at 3 Mbit/s for 3 s in every 6, from 2 s",
     "", periodic(12, 13, 3, low_s=3, period_s=6, first_s=2), []),
    ("run04.toml", True, False,
     "egg 28, deeper and later: 12-13 at 2 Mbit/s for 4 s in every 8, from 5 s",
     "", periodic(12, 13, 2, first_s=5), []),
    ("run05.toml", False, False,
     "near miss 28: no plant; 12-13 congested steadily, Backup plus a 3.2 Mbit/s side flow from Dropbox-2 (drops all run)",
     "", flow(122, 123, 400, "tcp"), []),
    ("run06.toml", False, False,
     "near miss 28: one capacity drop on 12-13, 4 Mbit/s from 11 to 19 s, not periodic",
     "", plant("link_capacity", a=12, b=13, steps="[[11000,4],[19000,10]]"), []),
    ("run07.toml", False, False,
     "near miss 28: the observed periodic drop (4 Mbit/s, 4 s in 8) on 7-8 instead, which Steam fills",
     "", periodic(7, 8, 4), []),
    ("run08.toml", False, True,
     "egg 29: S6's port toward S7 holds 1 packet, and Cam-B sends each frame as a 10 ms burst every 40 ms",
     queue(6, 7, 1), "", [bursty("Cam-B", 10, 30)]),
    ("run09.toml", False, True,
     "egg 29, a smaller loss share: S6->S7 holds 1 packet, Cam-B a 10 ms burst every 80 ms",
     queue(6, 7, 1), "", [bursty("Cam-B", 10, 70)]),
    ("run10.toml", False, False,
     "near miss 29: run08's mechanism on another hop, S11->S12 (1 packet) with Cam-C bursty; Cam-B steady. "
     "Cam-D adds 1,200 pkt/s of 40 B (as Steam's acks do on S6->S7) so the bursts meet small packets there too",
     queue(11, 12, 1), flow(130, 131, 1200, size=40), [bursty("Cam-C", 10, 30)]),
    ("run11.toml", False, False,
     "near miss 29: S6->S7 genuinely full: Cam-A and Cam-B each add a 4.8 Mbit/s UDP side flow (~12 Mbit/s in all at load 1)",
     "", flow(124, 125, 600) + flow(126, 127, 600), []),
    ("run12.toml", False, False,
     "near miss 29: a much smaller loss share: Cam-B bursty (10 ms every 80 ms) behind 3 packets on S6->S7",
     queue(6, 7, 3), "", [bursty("Cam-B", 10, 70)]),
    ("run13.toml", False, False,
     "near miss 29: Cam-B bursty (10 ms every 40 ms) with the default deep queue: a bursty sender alone",
     "", "", [bursty("Cam-B", 10, 30)]),
    ("run14.toml", False, False,
     "near miss for both: 6-7 at 2 Mbit/s for 4 s in every 8 (periodic, but on 6-7, and 7->6 carries Steam)",
     "", periodic(6, 7, 2), []),
    ("run15.toml", True, True,
     "both: run02's periodic drop on 12-13 and run08's lossy hop on S6->S7",
     queue(6, 7, 1), periodic(12, 13, 4), [bursty("Cam-B", 10, 30)]),
    ("run16.toml", False, True,
     "egg 29 as truth run 2 shows it: S6->S7 holds 18 packets, both cameras 41 ms bursts every 333 ms, Cam-A 1 ms behind",
     queue(6, 7, 18), "", cameras(41, 292, udp_start=1)),
    ("run17.toml", False, True,
     "egg 29 as truth run 1 shows it: S6->S7 holds 10 packets, both cameras 25 ms bursts every 250 ms",
     queue(6, 7, 10), "", cameras(25, 225)),
    ("run18.toml", False, True,
     "egg 29, shallower: run16's cameras in step behind 6 packets on S6->S7",
     queue(6, 7, 6), "", cameras(41, 292)),
    ("run19.toml", False, True,
     "egg 29, the deepest shallow queue: run16's cameras in step behind 24 packets on S6->S7",
     queue(6, 7, 24), "", cameras(41, 292)),
    ("run20.toml", False, False,
     "near miss 29: run16's cameras in step with the default 40 KB queue on S6->S7",
     "", "", cameras(41, 292)),
    ("run21.toml", False, False,
     "near miss 29: bigger camera bursts (100 ms every 500 ms) with the default queue on S6->S7",
     "", "", cameras(100, 400)),
    ("run22.toml", False, False,
     "near miss 29: truth run 2's mechanism on another hop: S11->S12 holds 18 packets, Cam-D and Cam-C in step "
     "(41 ms every 333 ms); Cam-A and Cam-B steady",
     queue(11, 12, 18), "", cameras(41, 292, names=("Cam-D", "Cam-C"))),
    ("run23.toml", False, False,
     "near miss 29: run17's cameras in step with the default queue on S6->S7",
     "", "", cameras(25, 225)),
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
    comment = (f"# {title}\n# Generated by scripts/make-lossy-worlds.py: do not edit. The answer is\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n" + harness_rows + "\n"


def world_text(i, on28, on29, desc, harness_rows, plants, swaps=()):
    w = base(2800 + i, f"a3-lossy-r{i:02}",
             f"Lossy test world {i:02} (egg 28 {'on' if on28 else 'off'}, egg 29 {'on' if on29 else 'off'}): {desc}.",
             harness_rows, swaps)
    w += BACKGROUND + plants
    w += f"[[egg]]\nn = 28\non = {'true' if on28 else 'false'}\na = 12\nb = 13\n\n"
    w += f"[[egg]]\nn = 29\non = {'true' if on29 else 'false'}\na = 6\nb = 7\n"
    return w


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else OUT
    out.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for two claim detectors on the hidden grid: egg 28, a periodic\n"
               "# capacity drop on 12-13, and egg 29, a lossy hop on an idle link S6->S7.\n"
               "# Every world is listed under both eggs, at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-lossy-worlds.py: do not edit.\n\n"
               '[[egg]]\nn = 28\nname = "Periodic capacity drop on 12-13"\ncategory = "Link"\n\n'
               '[[egg]]\nn = 29\nname = "Lossy hop on an idle link, S6->S7"\ncategory = "Link"\n\n')
    for egg, idx in ((28, 1), (29, 2)):
        n = 0
        for w in WORLDS:
            for load in LOADS:
                n += 1
                answers += (f"[[run]]\negg = {egg}\nrun = {n}\non = {'true' if w[idx] else 'false'}\n"
                            f"load = {load}\nworld = \"{w[0]}\"\n\n")
    for i, (fname, on28, on29, desc, rows, plants, swaps) in enumerate(WORLDS, 1):
        (out / fname).write_text(world_text(i, on28, on29, desc, rows, plants, swaps))
    (out / "answers.toml").write_text(answers.rstrip() + "\n")
    readme = README_HEAD
    for fname, on28, on29, desc, *_ in WORLDS:
        readme += f"- `{fname}` (28 {'ON' if on28 else 'off'}, 29 {'ON' if on29 else 'off'}): {desc}.\n"
    (out / "README.md").write_text(readme + README_TAIL)


# Measured with the truth logger (make logger, S7 logs, cap raised to
# 64 KB) and `print --detail`, on the worlds as generated here. Kept by
# hand: rerun and update after changing a world.
README_HEAD = """# Eggs 28 and 29 test worlds: periodic capacity drop on 12-13, lossy hop S6->S7

Generated by `scripts/make-lossy-worlds.py`. Every world is practice truth run C on the
hidden 3x5 grid, plus the background the hidden network showed in truth run 1: 1-6 down
four times for 1.7 s between 5.9 and 19.6 s; 0-1 and 10-11 down 21.9-30.0 s; S5's links
down 30.9-36.0 s; 13-14 25 ms both ways; 1-2 2 ms one way and 30 ms the other (egg 14).
Neither target egg is in the background. Added customers (rates at load 1, scaled by the
load):

- **Backup** S12 -> S13, bulk TCP (`steam`, AIMD): fills 12-13 at ~9 Mbit/s by itself.
- **Dropbox-2** S12 -> S13, TCP 0.57 Mbit/s, 2 s on and 4 s off.
- **Cam-A** S6 -> S7, UDP 1.25 Mbit/s steady. **Cam-B** S6 -> S7, TCP 0.98 Mbit/s steady
  (123 pkt/s, as in run 1), made bursty in the egg 29 worlds.
- **Cam-C** (Cam-B's twin) and **Cam-D** (Cam-A's twin) S11 -> S12, for the same
  mechanism on another hop.

Log cap 24576 B, as in a claim. `answers.toml` lists every world under both eggs, each at
loads 1.0, 1.25 and 1.5.

    scripts/practice-check.py --worlds worlds/lossy --egg 28 --switch S --detect D
    scripts/practice-check.py --worlds worlds/lossy --egg 29 --switch S --detect D

## Egg 29: what mechanism reproduces run 1

Run 1 (S7 logging): Cam-B sends 123 pkt/s of 1,000 B and exactly 40/s are delivered and
acked, every second; S6's port toward S7 refuses ~84 customer packets/s; S6->S7 carries a
flat 1.57 Mbit/s (2.06 in seconds 0-2 and 19-20); keepalive p1 on S6->S7 stays at the
0.55 ms floor, and the p99 reaches exactly 8.65 ms in some windows (0.55 + 8.1 ms, about
ten 1,000 B packets queued ahead at 10 Mbit/s).

What each candidate does in this simulator (src/sim.rs, src/sim/plant.rs, src/egress.rs):

- **`wire_loss`: ruled out.** The leak drops a packet in `handle_serialization_done`,
  after it left the port (`DropReason::WireLoss`). It never counts in the port's
  `packets_dropped`, so DROPS reads 0 at S6 p2 (measured: 67% wire loss on 6-7, no S6
  row in DROPS). It also hits Cam-A and both directions. Run 1's 84 refusals/s at S6 p2
  exclude it.
- **A steady `link_capacity` cut on 6-7: a near miss, not a fit.** At 2 Mbit/s LINKS goes
  flat at the cap (1.99) and DROPS appears at S6 p2, but the loss is shared (Cam-A 81%,
  Cam-B 90% delivered), the 7->6 direction is cut too (Steam's 10 Mbit/s path: 39,000
  drops at S7 p1), and S7->S6 keepalives queue ~160 ms (p1 160 ms). Run 1 has p1 at
  the floor both ways and an idle 7->6. A plant cut does not change the CAPACITY record (the
  switch is told at start), so CAPACITY still reads 10.
- **No policer exists** in this copy of the simulator (no token bucket on a port or a
  flow), and **every sender is paced**: one packet per `size*8/rate` (flow.rs), side
  flows by a fixed interval, retransmissions take a pacing slot. A host reaches its
  switch over its own 10 Mbit/s link, so one sender can't arrive faster than S6->S7
  drains. A shallow queue alone (1 packet, steady Cam-B) loses only ~8%, and Cam-A loses
  as much.
- **Best fit: a shallow `[[harness.queue]]` on S6 toward S7 plus a bursty sender.**
  Cam-B sends each frame as a 10 ms burst at line rate (`amazon` preset, 10 Mbit/s,
  10 ms on): a 25 fps camera. While a burst holds the port busy, any other arrival
  (Cam-A, and Steam's 40 B acks, which go S10 -> S5 -> S6 -> S7 -> S8) takes the one
  free slot and the next Cam-B packet is refused. DROPS at S6 p2, the link well under
  capacity, keepalive p1 at the floor and p99 ~1.1 ms. Real-network analogue: microburst
  loss at a shallow-buffered switch port (an IP camera's I-frame bursts), seen in SNMP
  ifOutDiscards while the 1 s utilisation looks idle.

**"Exactly 40/s" is not reproduced.** The best loss share this mechanism gives is ~24-28%
(sweep at load 1: queue 1 + 10/30 ms 24%, 5/15 ms 28%, 10/10 ms 28%; queue 2: 13-15%;
queue 3: 6-8%; queue 4 or more: 0%), not run 1's 2/3, and it isn't flat to the packet:
it varies ±10 pkt/s second to second. An exact integer every second is what a fixed-rate
pacer or a per-flow policer gives, not a loss process on a shared FIFO; the hidden
server may have a plant this copy lacks. Two consequences for the detector:

- DROPS at S6 p2 is not Cam-B's loss alone: Steam's acks are refused there too (6,152 of
  6,861 refusals in one experiment world were Steam's acks). Run 1's DROPS matched Cam-B's loss
  (~84/s); these worlds' DROPS is larger.
- At 1.25 and 1.5 Cam-A loses too (to 76% delivered in run08 at 1.5). Run 1 said Cam-A
  "seemed intact", from link totals only.

## Egg 29: what truth run 2 adds

Run 2 (portstats claim logger): S6 p2 refuses 114 packets/s (139-176 in seconds 0-2 and
19-21) at 1.63-2.14 Mbit/s, keepalive p50 0.55 ms, and the p99 never past 15.05 ms (about
19 packets of 1,000 B). The camera that starves is Cam-A this time (2,122 of 6,786 through),
not Cam-B. Per-customer counts show both cameras are TCP, 1,000 B, sending each frame as a
line-rate burst, the two bursting in the same 100 ms bins.

- **Both cameras bursting in step behind a 10-24 packet queue reproduces it** (run16-19):
  DROPS at S6 p2 every second at 2-3 Mbit/s, p50 at the floor, worst p99 0.6-20.4 ms.
  run16 (18 packets, Cam-A starting 1 ms behind Cam-B) starves one camera, as run 2 does:
  Cam-A 35-44% delivered, Cam-B 82-89%.
- **The same bursts overflow a default 40 KB queue too** (run20-21) and drop at an idle
  link, but only after it fills: worst p99 32.5-33 ms, and 32-39 of 39 windows over 20 ms.
  That queue depth is what separates them; the rule reads it as no window's p99 reaching
  25 ms. With the median-p50 check alone (keepalives rarely meet a full queue, so p50 stays
  0.55 ms), run20 at 1.25 and 1.5 and all of run21 read as the egg.
- **Not reproducible as a positive: the cameras out of step.** Behind the same 18-packet
  queue with Cam-A's bursts half a period from Cam-B's, each burst has the queue to itself
  and nothing drops. A hidden egg like that shows nothing on S6->S7 for any rule to read.

## Worlds

"""

README_TAIL = """
## Measured

Truth logger (S7 logs, cap raised to 64 KB), `print --detail`. "Cam-B TCP" is Cam-B's TCP
packets in at S6 against TCP out to its host at S7 (side flows are UDP, so not counted).
"12-13 low" is the seconds S12->S13 LINKS read under 7 Mbit/s. "ka" is the keepalive
p1 / worst p99 on that link, ms. Load 1.0 / 1.25 / 1.5.

### Egg 28 (12-13)

| World | 12->13 LINKS, Mbit/s | 12-13 low seconds | S12 p2 drops (seconds) | ka S12->S13 |
|---|---|---|---|---|
| run01 off | 8.67-9.69 / 7.15-9.75 / 7.02-9.83 | none | 0 / 51 (8) / 172 (12) | 0.55 / 30-33 |
| run02 ON | 3.84-9.69 / 3.74-9.76 / 3.69-9.54 | 3-6, 11-15, 19-23, 27-30(31), 35-38 | 2247 (21) / 2458 (27) / 2464 (27), worst 232-339 | 0.55 / 80.6 |
| run03 ON | 2.78-9.34 / 2.69-9.33 / 2.78-9.33 | 2-4, 8-10, 14-16(17), 20-22(23), ... every 6 s | 3037 (18) / 2298 (19) / 2747 (19) | 0.55 / 107 |
| run04 ON | 1.82-9.72 / 1.82-9.54 / 1.84-9.56 | 5-9, 13-17, 21-25, 29-33, 37-38 | 2734 (17) / 4457 (24) / 4750 (23) | 0.55 / 160 |
| run05 off | 9.55-9.99 / 9.62-10.00 / 9.83-10.00 | none | 1693 (39) / 1783 (39) / 2031 (39), worst 65-311 | 0.55 / 32.5 |
| run06 off | 3.99-9.66 / 3.66-9.71 / 3.74-9.83 | 11-18 only | 896 (8) / 927 (17) / 813 (18) | 0.55 / 80.5 |
| run07 off | as run01 | none | as run01 | as run01 |
| run08-14 off | as run01 | none | as run01 | as run01 |
| run15 ON | as run02 | as run02 | as run02 | as run02 |

run07's own plant: S8->S7 drops to 4.00 Mbit/s in its low phases, 15,285 drops at S8 p1 in
37 s (worst 760), Steam 70% delivered. Backup delivered: 97% with no plant, 92% (run02),
89-91% (run03, run04), 95% (run06). Run 1 for comparison: 3.56-9.52 Mbit/s, 2,361 drops in
24 s (worst 405), p99 63-80 ms; run02 at load 1 matches it closely.

### Egg 29 (S6->S7)

| World | Cam-B TCP delivered | Cam-A delivered | S6->S7 LINKS mean (max) | S6 p2 drops | ka S6->S7 |
|---|---|---|---|---|---|
| run01 off | 100 / 100 / 100% | 100 / 100 / 100% | 2.66 (3.51) / 3.22 / 3.78 | 0 | 0.55 / 1.4 |
| run08 ON | 76 / 75 / 80% | 95 / 85 / 76% | 3.54 (4.17) / 4.09 / 4.84 | 8631 / 10440 / 14481, all 39 s | 0.55 / 1.1-1.3 |
| run09 ON | 81 / 75 / 84% | 99 / 92 / 88% | 2.69 (3.39) / 3.04 / 3.63 | 5503 / 5482 / 8178 | 0.55 / 1.1-1.4 |
| run10 off | 100% (Cam-C 82 / 84 / 92%) | 100% | as run01 | 0 (S11 p2: 10690 / 16682 / 26165) | 0.55 / 1.4 |
| run11 off | 82 / 71 / 56% | (side flows) | 10.00 flat | 10987 / 25421 / 39867 | 0.55 / 33 |
| run12 off | 92 / 94 / 93% | 100 / 97 / 92% | 2.88 / 3.44 / 3.93 | 508 / 774 / 1391, worst 30-83 | 0.55 / 1.1-1.3 |
| run13 off | 100 / 100 / 100% | 100% | 4.27 / 5.19 / 6.10 | 0 | 0.55 / 1.1-5.8 |
| run14 off | 95 / 84 / 77% | 93 / 85 / 81% | 2.34 (min 1.99) / 2.61 / 2.88 | 713 / 2120 / 3534, in 24 s | 0.55 / 163 |
| run15 ON | 76 / 74 / 83% | 95 / 85 / 76% | as run08 | as run08 | as run08 |
| run02-07 off | 100% | 100% | as run01 | 0 | as run01 |

Where the boundaries are tight:

- **Loss share alone does not separate egg 29.** The weakest positive (run09 at 1.5, 84%
  delivered) sits near run11 (82% at 1.0, a full link) and run14 (84% at 1.25, the
  periodic cut). Those two differ by the link: run11's S6->S7 LINKS is 10.00 flat and its
  keepalive p99 33 ms; run14's p99 is 163 ms, LINKS falls to 1.99, and S7 p1 (7->6)
  drops 20,000+. The positives have LINKS under 5 Mbit/s and p99 under 1.5 ms.
- **The small-share near miss (run12) loses 6-8%**, the positives 16-25%: about a factor
  of two to three.
- run13 (bursty Cam-B, default queue) shows that burstiness alone loses nothing.
- In every world S7 p1 (S7->S6) refuses ~150-250 packets over the run (468 in run13):
  the 1-6 flap and 0-1 outage reroute traffic through S7->S6. A detector looking at the
  6-7 link should read the S6 -> S7 direction.

### Egg 29, both cameras bursting (run16-23)

Claim logger (the egg 29 claim's portstats `switch.wasm`, cap 24 KB), `print --detail`;
delivered is the simulator's per-app totals (received at the peer / sent). "Lossy s" is
the seconds with at least 60 refusals at S6 p2. "ka" is the S6->S7 keepalive worst p99, ms,
and the windows of 39 whose p99 passed 20 ms. Load 1.0 / 1.25 / 1.5.

| World | Cam-A delivered | Cam-B delivered | S6->S7 LINKS mean | S6 p2 drops/s, median | Lossy s | ka |
|---|---|---|---|---|---|---|
| run16 ON | 44 / 35 / 37% | 86 / 89 / 82% | 2.07 / 2.38 / 2.64 | 109 / 148 / 187 | 39 / 39 / 39 | 15.4, 0 |
| run17 ON | 64 / 59 / 57% | 61 / 59 / 57% | 1.71 / 1.93 / 2.16 | 96 / 132 / 160 | 39 / 39 / 39 | 0.6-0.9, 0 |
| run18 ON | 96 / 52 / 51% | 9 / 51 / 51% | 1.75 / 2.04 / 2.33 | 148 / 190 / 226 | 39 / 39 / 39 | 5.3, 0 |
| run19 ON | 70 / 66 / 63% | 69 / 66 / 63% | 2.19 / 2.49 / 2.76 | 95 / 134 / 173 | 39 / 39 / 39 | 20.4, 6-8 |
| run20 off | 87 / 77 / 73% | 85 / 77 / 73% | 2.58 / 2.85 / 3.14 | 50 / 98 / 132 | 1 / 39 / 39 | 33.0, 32-38 |
| run21 off | 64 / 60 / 52% | 64 / 60 / 52% | 2.96 / 3.46 / 3.57 | 188 / 254 / 267 | 39 / 39 / 39 | 32.5-32.7, 39 |
| run22 off | 100% (Cam-C 67 / 64 / 61%, Cam-D 67 / 63 / 61%) | 100% | 2.66 / 3.22 / 3.78 | 0 | 0 | 1.3-2.2, 0 |
| run23 off | 100 / 98 / 94% | 100 / 97 / 86% | 2.48 / 2.92 / 3.15 | 0 / 8 / 36 | 0 / 0 / 1 | 9.0 / 17.8 / 23.3, 0 / 0 / 39 |

Truth runs for comparison, same logger: run 1 84/s median, 39 of 39 lossy s, 1.66 Mbit/s,
ka 8.65 ms; run 2 114/s, 39 of 39, 1.73 Mbit/s, ka 15.05 ms. The tightest margins: run19's
20.4 ms against the 25 ms limit, and run23 at 1.5, whose default queue reaches 23.3 ms but
refuses too few packets to count as lossy.
"""


if __name__ == "__main__":
    main()
