#!/usr/bin/env python3
# Build worlds/slow1314/: test worlds for a detector of "link S13-S14 is
# slow both ways" (local egg 27; truth run 1 read 25.05 ms each way on
# 13-14, FINDINGS.md #13) on the hidden 3x5 grid of SUBMITTING.md.
#
#   scripts/make-slow1314-worlds.py          # writes worlds/slow1314/
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-grid-world.py does), with the practice plants dropped, two
# idle customers added (one at S13, one at S14, so a side flow can be put
# on the 13-14 link alone) and the background the hidden network showed in
# truth run 1 (submissions/run1/FINDINGS.md), minus this egg:
#   - 1-2 asymmetric, 1->2 2 ms, 2->1 30 ms (egg 14, a different egg; it
#     must not trigger this one);
#   - 1-6 flapping: four silences of 1.7 s between 5.9 and 19.6 s;
#   - 0-1 and 10-11 down 21.9-30.0 s;
#   - S5 down 30.9-36.0 s (its links 0-5, 5-6 and 5-10 fail).
# 13-14 gets a delay only in the worlds that say so. Then each world's own
# plants. Team log cap 24576 B, as in a claim.
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/slow1314"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]

# Two idle customers beside the practice ones: one at S13 and one at S14,
# one hop apart, so a side flow between them crosses only 13-14.
EXTRA_APPS = """[[app]]
id = 113
switch = 13
prefix = "10.77.13.0/24"
hosts = [31]
name = "Backup (S13)"

[[app]]
id = 114
switch = 14
prefix = "10.77.14.0/24"
hosts = [41]
name = "Backup (S14)"

"""


def plant(kind, **kw):
    s = f'[[plant]]\nkind = "{kind}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


def delay(a, b, ab, ba):
    return plant("link_delay", a=a, b=b, a_to_b_us=ab, b_to_a_us=ba)


def flow(src, dst, pps):
    # 1000 B packets; the rate is scaled by the run's load.
    return plant("side_flow", app=src, to=dst, rate_pps=pps, size_bytes=1000, proto='"udp"')


BACKGROUND = (
    delay(1, 2, 2000, 30000)
    + "".join(plant("fail", a=1, b=6, at_ms=t, for_ms=1700) for t in (5900, 9900, 13900, 17900))
    + plant("fail", a=0, b=1, at_ms=21900, for_ms=8100)
    + plant("fail", a=10, b=11, at_ms=21900, for_ms=8100)
    + "".join(plant("fail", a=a, b=b, at_ms=30900, for_ms=5100) for a, b in ((0, 5), (5, 6), (5, 10)))
)

# (file, on, one-line description, plants). 113 is at S13, 114 at S14.
# The README line for each world is this description plus what it measured.
WORLDS = [
    ("run01.toml", True, "13-14 slow both ways as observed in truth run 1: 25 ms each way",
     delay(13, 14, 25000, 25000)),
    ("run02.toml", True, "13-14 slow both ways, smaller: 10 ms each way",
     delay(13, 14, 10000, 10000)),
    ("run03.toml", True, "13-14 slow both ways, unequal: 13->14 20 ms, 14->13 30 ms",
     delay(13, 14, 20000, 30000)),
    ("run04.toml", True, "13-14 25 ms each way, plus a moderate 14->13 side flow (440 pkt/s of 1000 B, 3.5 Mbit/s at load 1)",
     delay(13, 14, 25000, 25000) + flow(114, 113, 440)),
    ("run05.toml", False, "off: background only, 13-14 normal", ""),
    ("run06.toml", False, "near miss: 13-14 slow one way only, the egg-14 shape: 13->14 2 ms, 14->13 30 ms",
     delay(13, 14, 2000, 30000)),
    ("run07.toml", False, "near miss: 13-14 mildly slow both ways: 13->14 2 ms, 14->13 3 ms",
     delay(13, 14, 2000, 3000)),
    ("run08.toml", False, "near miss: 25 ms both ways on 8-9 instead",
     delay(8, 9, 25000, 25000)),
    ("run09.toml", False, "near miss: 25 ms both ways on 12-13 instead (shares S13)",
     delay(12, 13, 25000, 25000)),
    ("run10.toml", False, "near miss: no delay plant; side flows saturate 13-14 both ways (1500 pkt/s of 1000 B each way, 12 Mbit/s offered at load 1) so keepalives queue",
     flow(113, 114, 1500) + flow(114, 113, 1500)),
    ("run11.toml", False, "near miss: 13-14 down 8.0-20.0 s (no keepalives), no delay",
     plant("fail", a=13, b=14, at_ms=8000, for_ms=12000)),
    ("run12.toml", True, "13-14 25 ms each way, and down 8.0-20.0 s as well",
     delay(13, 14, 25000, 25000) + plant("fail", a=13, b=14, at_ms=8000, for_ms=12000)),
]

# Measured with the truth logger (make logger) and `print --detail` on a
# 64 KB-cap copy of each world (LATENCY complete: 580 records, 39 windows
# a port): 13-14 keepalive delay per direction, p1 and p50 in ms (every
# window alike unless a range is given), windows heard, and 13-14 load
# from LINKS (mean Mbit/s). Filled in by hand from those runs.
MEASURED = {
    "run01.toml": "13->14 p1 25.05 / p50 25.05, 14->13 p1 25.05 / p50 25.05, 39/39 windows, at 1.0 and 1.5; 13-14 load 0.00 both ways.",
    "run02.toml": "13->14 p1 10.05 / p50 10.05, 14->13 p1 10.05 / p50 10.05, 39/39 windows (load 1.0); 13-14 load 0.00.",
    "run03.toml": "13->14 p1 20.05 / p50 20.05, 14->13 p1 30.05 / p50 30.05, 39/39 windows (load 1.0); 13-14 load 0.00.",
    "run04.toml": "load 1.0: both ways p1 25.05 / p50 25.05, 14->13 carries 3.52 Mbit/s; load 1.5: 13->14 25.05, 14->13 p1 25.05-25.64 (median 25.64) / p50 25.64, 5.28 Mbit/s. 39/39 windows.",
    "run05.toml": "13-14 p1 0.55 / p50 0.55 both ways, 39/39 windows, at 1.0 and 1.5; 13-14 load 0.00. Background 1-2 reads 1->2 2.05 ms, 2->1 30.05 ms.",
    "run06.toml": "13->14 p1 2.05 / p50 2.05, 14->13 p1 30.05 / p50 30.05, 39/39 windows (load 1.0); 13-14 load 0.00.",
    "run07.toml": "13->14 p1 2.05 / p50 2.05, 14->13 p1 3.05 / p50 3.05, 39/39 windows (load 1.0); 13-14 load 0.00.",
    "run08.toml": "13-14 p1 0.55 / p50 0.55 both ways; 8-9 reads 25.05 / 25.05 both ways, 39/39 windows (load 1.0).",
    "run09.toml": "13-14 p1 0.55 / p50 0.55 both ways; 12-13 reads 25.05 / 25.05 both ways, 39/39 windows (load 1.0).",
    "run10.toml": "13-14 at 9.99 Mbit/s both ways (LINKS, 100%), at 1.0 and 1.5. Keepalive delay RAMPS, about +0.51 ms a second, all run, never levels off: p1 0.55 ms in the first window to 20.45 ms in the last (median 10.72), p50 0.2-0.25 ms above p1 (max 20.66); the same both ways and at both loads (1.5: 13->14 38/38 windows heard, max p1 19.94). So p1 passes 10 ms at about 19 s.",
    "run11.toml": "13-14 p1 0.55 / p50 0.55 both ways when heard; 27-28 of 39 windows heard (8-20 s silent), at 1.0 and 1.5; load 0.00.",
    "run12.toml": "13-14 p1 25.05 / p50 25.05 both ways when heard; 27 of 39 windows heard (8-20 s silent), at 1.0 and 1.5; load 0.00.",
}


def base(seed: int, name: str, title: str) -> str:
    text = SRC.read_text()
    head, rest = text.split("[[switch]]", 1)
    body = rest[rest.index("[[app]]"):]
    body = body[: body.index("[[plant]]")] if "[[plant]]" in body else body
    body = re.sub(r"^switch = (\d+)$", lambda m: f"switch = {MOVE[int(m.group(1))]}", body, flags=re.M)
    body = body.replace("[workload]", EXTRA_APPS + "[workload]", 1)
    body = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", body, flags=re.M)
    head = head[head.index("[world]"):]
    head = re.sub(r'^name = ".*"$', f'name = "{name}"', head, count=1, flags=re.M)
    head = re.sub(r"^seed = \d+$", f"seed = {seed}", head, count=1, flags=re.M)
    topo = "".join(f"[[switch]]\nid = {i}\n\n" for i in range(15))
    topo += "".join(f"[[link]]\na = {a}\nb = {b}\n\n" for a, b in LINKS)
    comment = (f"# {title}\n# Generated by scripts/make-slow1314-worlds.py: do not edit. The answer is\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n\n"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a detector of a slow-both-ways link S13-S14 of the\n"
               "# hidden grid, as the practice answers are laid out: each world at\n"
               "# loads 1.0, 1.25 and 1.5. Generated by\n"
               "# scripts/make-slow1314-worlds.py: do not edit.\n\n"
               '[[egg]]\nn = 27\nname = "S13-S14 slow both ways"\ncategory = "Failure"\n\n')
    readme = ["# Egg 27 test worlds: S13-S14 slow both ways", "",
              "Generated by `scripts/make-slow1314-worlds.py`. Every world is practice truth run C on the",
              "hidden 3x5 grid, plus two idle customers (113 at S13, 114 at S14) and the background the",
              "hidden network showed in truth run 1, minus this egg: 1-2 asymmetric (1->2 2 ms, 2->1",
              "30 ms; egg 14, which must not trigger this one); 1-6 down four times for 1.7 s between",
              "5.9 and 19.6 s; 0-1 and 10-11 down 21.9-30.0 s; S5's links (0-5, 5-6, 5-10) down",
              "30.9-36.0 s. 13-14 has a delay only where a world says so. Log cap 24576 B. Each world",
              "is run at loads 1.0, 1.25 and 1.5 (`answers.toml`).", "",
              "    scripts/practice-check.py --worlds worlds/slow1314 --egg 27 --switch S --detect D", "",
              "Measured with the truth logger (`make logger`) and `print --detail` on a 64 KB-cap copy of",
              "each world (so LATENCY isn't cut): 13-14 keepalive delay p1 / p50 per direction, the",
              "median over the windows that heard keepalives (ms), and 13-14 load from LINKS (mean",
              "Mbit/s per direction). Normal links read p1 0.55 ms.", ""]
    n = 0
    for i, (fname, on, desc, plants) in enumerate(WORLDS, 1):
        world = base(2700 + i, f"a3-slow1314-r{i:02}", f"Egg 27 test world {i:02} ({'on' if on else 'off'}): {desc}.")
        world += BACKGROUND + plants
        world += f"[[egg]]\nn = 27\non = {'true' if on else 'false'}\na = 13\nb = 14\n"
        (OUT / fname).write_text(world)
        m = MEASURED.get(fname)
        readme.append(f"- `{fname}` ({'ON' if on else 'off'}): {desc}." + (f" Measured: {m}" if m else ""))
        for load in LOADS:
            n += 1
            answers += (f"[[run]]\negg = 27\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    readme += ["", "Where a threshold can sit: the weakest positive reads p1 10.05 ms both ways (run02);",
               "the slowest planted near miss reads 3.05 ms on its slower side (run07), and run06 is",
               "slow on one side only (2.05 ms on the other). Congestion (run10) is the one to watch:",
               "its p1 ramps 0.55 -> 20.45 ms over the run, above 10 ms from about 19 s, while LINKS",
               "shows 13-14 at 100%. A planted delay is flat (every window alike, to 0.01 ms) on an",
               "idle or lightly loaded link (run04 at 1.5: +0.6 ms on 5.3 Mbit/s)."]
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    (OUT / "README.md").write_text("\n".join(readme) + "\n")


if __name__ == "__main__":
    main()
