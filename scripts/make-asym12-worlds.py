#!/usr/bin/env python3
# Build worlds/asym12/: test worlds for a detector of "link S1-S2 has an
# asymmetric one-way delay" (egg 24 here) on the hidden 3x5 grid of
# SUBMITTING.md.
#
#   scripts/make-asym12-worlds.py            # writes worlds/asym12/
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-grid-world.py does), with the practice plants dropped, two
# idle customers added (one at S2, one at S1, so a side flow can be put on
# the 1-2 link alone) and the background the hidden network showed in
# truth run 1 (submissions/run1/FINDINGS.md):
#   - 13-14 slow both ways, 25 ms (except in run08, which puts its own
#     asymmetric delay there);
#   - 1-6 flapping: four silences of 1.7 s between 5.9 and 19.6 s;
#   - 0-1 and 10-11 down 21.9-30.0 s;
#   - S5 down 30.9-36.0 s (its links 0-5, 5-6 and 5-10 fail).
# Then each world's own plants. Team log cap 24576 B, as in a claim.
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/asym12"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]

# Two idle customers beside the practice ones: a sender's end at S2 and
# one at S1, one hop apart, so a side flow between them crosses only 1-2.
EXTRA_APPS = """[[app]]
id = 110
switch = 2
prefix = "10.77.12.0/24"
hosts = [21]
name = "Backup (S2)"

[[app]]
id = 111
switch = 1
prefix = "10.77.11.0/24"
hosts = [12]
name = "Backup (S1)"

"""


def plant(kind, **kw):
    s = f'[[plant]]\nkind = "{kind}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


SLOW_13_14 = plant("link_delay", a=13, b=14, a_to_b_us=25000, b_to_a_us=25000)
BACKGROUND = (
    "".join(plant("fail", a=1, b=6, at_ms=t, for_ms=1700) for t in (5900, 9900, 13900, 17900))
    + plant("fail", a=0, b=1, at_ms=21900, for_ms=8100)
    + plant("fail", a=10, b=11, at_ms=21900, for_ms=8100)
    + "".join(plant("fail", a=a, b=b, at_ms=30900, for_ms=5100) for a, b in ((0, 5), (5, 6), (5, 10)))
)


def delay(a, b, ab, ba):
    return plant("link_delay", a=a, b=b, a_to_b_us=ab, b_to_a_us=ba)


def flow(src, dst, pps):
    # 1000 B packets; the rate is scaled by the run's load.
    return plant("side_flow", app=src, to=dst, rate_pps=pps, size_bytes=1000, proto='"udp"')


# (file, on, one-line description, plants). 110 is at S2, 111 at S1.
WORLDS = [
    ("run01.toml", True, "1-2 asymmetric as observed in truth run 1: 1->2 2 ms, 2->1 30 ms",
     delay(1, 2, 2000, 30000)),
    ("run02.toml", True, "1-2 asymmetric the other way: 1->2 30 ms, 2->1 2 ms",
     delay(1, 2, 30000, 2000)),
    ("run03.toml", True, "1-2 asymmetric, smaller but clear: 1->2 0.5 ms, 2->1 8 ms",
     delay(1, 2, 500, 8000)),
    ("run04.toml", True, "1-2 asymmetric as observed, plus a moderate 2->1 side flow (measured 4.0 Mbit/s on 2->1 at load 1, 5.9 at 1.5, with the background)",
     delay(1, 2, 2000, 30000) + flow(110, 111, 440)),
    ("run05.toml", False, "off: background only, nothing on 1-2", ""),
    ("run06.toml", False, "near miss: tiny asymmetry on 1-2, 1->2 0.5 ms, 2->1 1.5 ms",
     delay(1, 2, 500, 1500)),
    ("run07.toml", False, "near miss: tiny asymmetry on 1-2 the other way, 1->2 2.6 ms, 2->1 2 ms",
     delay(1, 2, 2600, 2000)),
    ("run08.toml", False, "near miss: the observed 2/30 ms asymmetry on 13-14 instead (13->14 2 ms, 14->13 30 ms)",
     delay(13, 14, 2000, 30000)),
    ("run09.toml", False, "near miss: the observed 2/30 ms asymmetry on interior link 6-7 (6->7 2 ms, 7->6 30 ms)",
     delay(6, 7, 2000, 30000)),
    ("run10.toml", False, "near miss: 1-2 slow but symmetric, 30 ms both ways",
     delay(1, 2, 30000, 30000)),
    ("run11.toml", False, "near miss: no delay plant; a side flow saturates 2->1 (12 Mbit/s offered at load 1) so keepalives queue that way only",
     flow(110, 111, 1500)),
    ("run12.toml", False, "near miss: no delay plant; a side flow saturates 1->2 (12 Mbit/s offered at load 1) so keepalives queue that way only; at load 1.5 tail drop also costs 1->2 keepalives two ~1.2 s silences",
     flow(111, 110, 1500)),
]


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
    comment = (f"# {title}\n# Generated by scripts/make-asym12-worlds.py: do not edit. The answer is\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n\n"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a detector of an asymmetric one-way delay on link\n"
               "# S1-S2 of the hidden grid, as the practice answers are laid out: each\n"
               "# world at loads 1.0, 1.25 and 1.5. Generated by\n"
               "# scripts/make-asym12-worlds.py: do not edit.\n\n"
               '[[egg]]\nn = 24\nname = "S1-S2 asymmetric delay"\ncategory = "Failure"\n\n')
    readme = ["# Egg 24 test worlds: S1-S2 asymmetric one-way delay", "",
              "Generated by `scripts/make-asym12-worlds.py`. Every world is practice truth run C on the",
              "hidden 3x5 grid, plus two idle customers (110 at S2, 111 at S1) and the background the",
              "hidden network showed in truth run 1: 13-14 25 ms both ways (not in run08, whose own 13-14\n"
              "delay replaces it); 1-6 down four times for",
              "1.7 s between 5.9 and 19.6 s; 0-1 and 10-11 down 21.9-30.0 s; S5's links (0-5, 5-6, 5-10)",
              "down 30.9-36.0 s. Link 1-2 never fails. Log cap 24576 B. Each world is run at loads",
              "1.0, 1.25 and 1.5 (`answers.toml`).", "",
              "    scripts/practice-check.py --worlds worlds/asym12 --egg 24 --switch S --detect D", ""]
    n = 0
    for i, (fname, on, desc, plants) in enumerate(WORLDS, 1):
        world = base(2400 + i, f"a3-asym12-r{i:02}", f"Egg 24 test world {i:02} ({'on' if on else 'off'}): {desc}.")
        # A link has one delay: world 8's own 13-14 delay stands in for the slow one.
        world += ("" if "a = 13\nb = 14" in plants else SLOW_13_14) + BACKGROUND + plants
        world += f"[[egg]]\nn = 24\non = {'true' if on else 'false'}\na = 1\nb = 2\n"
        (OUT / fname).write_text(world)
        readme.append(f"- `{fname}` ({'ON' if on else 'off'}): {desc}.")
        for load in LOADS:
            n += 1
            answers += (f"[[run]]\negg = 24\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    (OUT / "README.md").write_text("\n".join(readme) + "\n")


if __name__ == "__main__":
    main()
