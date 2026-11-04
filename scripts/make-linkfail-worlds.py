#!/usr/bin/env python3
# Build worlds/linkfail/: test worlds for two link-failure detectors on the
# hidden 3x5 grid of SUBMITTING.md:
#   egg 25, "two links down together": 0-1 and 10-11 fail in the same
#           100 ms tick, and come back (truth run 1: 21.9-30.0 s);
#   egg 26, "flapping link": 1-6 goes down and up again several times
#           (truth run 1: four 1.7 s outages, every 4 s, 5.9-19.6 s).
#
#   scripts/make-linkfail-worlds.py          # writes worlds/linkfail/
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-grid-world.py does), with the practice plants dropped, five
# idle customers added (110 at S0, 111 at S1, 112 at S2, 116 and 117 at
# S6, for run18's congestion on 1-6) and the part of truth run 1's background
# (submissions/run1/FINDINGS.md) that is neither egg:
#   - 13-14 slow both ways, 25 ms;
#   - 1-2 asymmetric, 1->2 2 ms, 2->1 30 ms;
#   - S5 down 30.9-36.0 s (its links 0-5, 5-6 and 5-10 fail at once).
# Then each world's own plants. Every world is listed for both eggs in
# answers.toml, each with its own answer. Team log cap 24576 B, as in a
# claim.
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/linkfail"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]
EGGS = [(25, "Two links down together (0-1 and 10-11)"), (26, "Flapping link (1-6)")]

# Five idle customers beside the practice ones, for run18's congestion:
# 110 at S0, 111 at S1 and 112 at S2 all reach S6 over 1-6 (the lowest
# neighbour id wins a tie), and 116 and 117 at S6 reach S0 and S2 over
# 6-1. A host link is 10 Mbit/s, as 1-6 is, so one sender can't queue at
# 1-6; it takes several at once.
EXTRA = [(110, 0, "10.77.10.0/24", 10, "Backup (S0)"), (111, 1, "10.77.11.0/24", 12, "Backup (S1)"),
         (112, 2, "10.77.12.0/24", 21, "Backup (S2)"), (116, 6, "10.77.16.0/24", 16, "Backup (S6)"),
         (117, 6, "10.77.17.0/24", 17, "Backup (S6, second)")]
EXTRA_APPS = "".join(f'[[app]]\nid = {i}\nswitch = {s}\nprefix = "{p}"\nhosts = [{h}]\nname = "{n}"\n\n'
                     for i, s, p, h, n in EXTRA)


def plant(kind, **kw):
    s = f'[[plant]]\nkind = "{kind}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


def fail(a, b, at, ms):
    return plant("fail", a=a, b=b, at_ms=at, for_ms=ms)


def flap(a, b, first, every, n, ms):
    return "".join(fail(a, b, first + k * every, ms) for k in range(n))


def flow(src, dst, pps, start, stop):
    # 1000 B packets; the rate is scaled by the run's load.
    return plant("side_flow", app=src, to=dst, rate_pps=pps, size_bytes=1000, proto='"udp"',
                 start_ms=start, stop_ms=stop)


BACKGROUND = (
    plant("link_delay", a=13, b=14, a_to_b_us=25000, b_to_a_us=25000)
    + plant("link_delay", a=1, b=2, a_to_b_us=2000, b_to_a_us=30000)
    + "".join(fail(a, b, 30900, 5100) for a, b in ((0, 5), (5, 6), (5, 10)))
)

PAIR_25 = lambda at, ms: fail(0, 1, at, ms) + fail(10, 11, at, ms)  # noqa: E731
FLAP_26 = flap(1, 6, 5900, 4000, 4, 1700)

# (file, egg 25 on, egg 26 on, one-line description, plants).
WORLDS = [
    ("run01.toml", True, False, "25 as observed: 0-1 and 10-11 down together 21.9-30.0 s",
     PAIR_25(21900, 8100)),
    ("run02.toml", True, False, "25 short and early: 0-1 and 10-11 down together 5.0-8.0 s (3 s)",
     PAIR_25(5000, 3000)),
    ("run03.toml", True, False, "25 long: 0-1 and 10-11 down together 8.0-23.0 s (15 s)",
     PAIR_25(8000, 15000)),
    ("run04.toml", True, False, "25 staggered by a tick: 0-1 down 21.9-30.0 s, 10-11 down 22.0-30.2 s",
     fail(0, 1, 21900, 8100) + fail(10, 11, 22000, 8200)),
    ("run05.toml", False, True, "26 as observed: 1-6 down four times for 1.7 s, every 4 s from 5.9 s",
     FLAP_26),
    ("run06.toml", False, True, "26 faster and shorter: 1-6 down three times for 1.2 s, every 3 s from 8.0 s",
     flap(1, 6, 8000, 3000, 3, 1200)),
    ("run07.toml", False, True, "26 longer: 1-6 down six times for 2.5 s, every 5 s from 3.0 s",
     flap(1, 6, 3000, 5000, 6, 2500)),
    ("run08.toml", False, False, "off for both: background only", ""),
    ("run09.toml", False, False, "near miss 25: only 0-1 down, 21.9-30.0 s",
     fail(0, 1, 21900, 8100)),
    ("run10.toml", False, False, "near miss 25: only 10-11 down, 21.9-30.0 s",
     fail(10, 11, 21900, 8100)),
    ("run11.toml", False, False, "near miss 25: both down, never together: 0-1 10.0-15.0 s, 10-11 22.0-27.0 s",
     fail(0, 1, 10000, 5000) + fail(10, 11, 22000, 5000)),
    ("run12.toml", False, False, "near miss 25: both down, overlapping but 3 s apart: 0-1 20.0-30.0 s, 10-11 23.0-30.0 s",
     fail(0, 1, 20000, 10000) + fail(10, 11, 23000, 7000)),
    ("run13.toml", False, False, "near miss 25: two other links down together, 3-4 and 8-9, 21.9-30.0 s",
     fail(3, 4, 21900, 8100) + fail(8, 9, 21900, 8100)),
    ("run14.toml", False, False, "near miss 26: one 1-6 outage of 1.7 s, at 9.9 s",
     fail(1, 6, 9900, 1700)),
    ("run15.toml", False, False, "near miss 26: one long 1-6 outage, 5.9-19.6 s",
     fail(1, 6, 5900, 13700)),
    ("run16.toml", False, False, "near miss 26: 1-6 down only twice, 1.7 s at 5.9 and 9.9 s",
     flap(1, 6, 5900, 4000, 2, 1700)),
    ("run17.toml", False, False, "near miss 26: the observed flap on 3-8 instead of 1-6",
     flap(3, 8, 5900, 4000, 4, 1700)),
    ("run18.toml", False, False, "near miss 26: 1-6 never fails, but is congested in four 1.7 s bursts every 4 s from 5.9 s: three 10 Mbit/s senders (S0, S1, S2) into 1->6, two (S6) into 6->1",
     "".join(flow(s, d, 1250, 5900 + k * 4000, 7600 + k * 4000) for k in range(4)
             for s, d in ((110, 116), (111, 116), (112, 117), (116, 110), (117, 112)))),
    ("run19.toml", False, False, "negative: 1-6 never fails, but runs full both ways 3-37 s: one 2,500 pkt/s (20 Mbit/s at load 1) sender each way, S1 to S6 and S6 to S1",
     flow(111, 116, 2500, 3000, 37000) + flow(116, 111, 2500, 3000, 37000)),
]


# What each world measured, with the truth logger (default build, S7 logs,
# cap raised to 64 KB) at loads 1.0, 1.25 and 1.5, from print's link
# silence section, ignoring S7's own (busy logger) silences. "a-b" is the
# SILENT at_ms (the last keepalive heard) to the HEARD, in s; "both" means
# both ends logged it. Same at every load unless a load is named.
MEASURED = {
    "run01.toml": "0-1 both 21.8-30.0; 10-11 both 21.8-30.0 (S10) / 30.1 (S11). At 1.5 also S5 toward S0 one-sided 27.5-29.3",
    "run02.toml": "0-1 both 4.9-8.0; 10-11 both 4.9-8.0/8.1",
    "run03.toml": "0-1 both 7.9-23.0; 10-11 both 7.9-23.0/23.1. At 1.0/1.25 also one-sided ~1.1 s silences at S8 (toward S9, S13) and S6 (toward S11) at 25-28 s",
    "run04.toml": "0-1 both 21.8-30.0; 10-11 both 21.9-30.2/30.3: the starts land in adjacent ticks. At 1.5 also S6 toward S1 one-sided 27.5-28.7",
    "run05.toml": "1-6 both, 4 times: 5.8-7.6/7.7, 9.8-11.6/11.7, 13.8-15.6/15.7, 17.8-19.6/19.7 (1.8-1.9 s each)",
    "run06.toml": "1-6 both, 3 times, 1.4 s each: 7.9-9.3, 10.9-12.3, 13.9-15.3",
    "run07.toml": "1-6 both, 6 times, 2.6-2.7 s each, 2.9 s to 30.6 s",
    "run08.toml": "only S5's outage: S0, S6, S10 toward S5 30.8-36.0/36.1 (S5 logs only its HEARDs)",
    "run09.toml": "0-1 both 21.8-30.0. At 1.25 / 1.5 also S6 toward S1 one-sided 1.2-1.3 s (25.2 s / 29.3 s)",
    "run10.toml": "10-11 both 21.8-30.0/30.1",
    "run11.toml": "0-1 both 9.9-15.0; 10-11 both 21.9-27.0/27.1",
    "run12.toml": "0-1 both 19.9-30.0; 10-11 both 22.9-30.0/30.1. At 1.5 also S6 toward S1 one-sided twice, 1.2 s each",
    "run13.toml": "3-4 both 21.8-30.0/30.1; 8-9 both 21.8-30.1",
    "run14.toml": "1-6 both 9.8-11.6/11.7",
    "run15.toml": "1-6 both 5.8-19.6/19.7",
    "run16.toml": "1-6 both, twice: 5.8-7.6/7.7, 9.8-11.6/11.7",
    "run17.toml": "3-8 both, 4 times, as run05's 1-6",
    "run18.toml": "1-6 SILENT at BOTH ends 4 times, like a flap: S1 5.9-8.5, S6 5.9-7.8 and so on (S1 ~2.6 s, S6 ~1.9 s). Customer drops at 1.0: 15,491 at S1 toward S6, 8,408 at S6 toward S1. A both-ends count alone calls this a flap. With the linkfail claim build (S1 logs) at 1.5 the two ends even match: both 5.9-7.8, 9.9-11.8, 13.9-15.8, 17.9-19.8, exactly as run05; only the drops tell it apart",
    "run19.toml": "1-6 carries 8.7 Mbit/s each way on average, yet no silence during the flood alone (one sender can't fill 1-6's queue past its own 10 Mbit/s host link). Only S1 toward S6, one-sided, 32.1-37.5 s, when S5's outage reroutes onto 6->1 (628 customer drops at S6 toward S1). The linkfail claim build at 1.5 logs the same: S1 toward S6 only, 32.1-37.1",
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
    comment = (f"# {title}\n# Generated by scripts/make-linkfail-worlds.py: do not edit. The answers\n"
               "# are in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n\n"


def onoff(on):
    return "ON" if on else "off"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for two link-failure detectors on the hidden grid: egg 25\n"
               "# (0-1 and 10-11 down together) and egg 26 (1-6 flapping). Every world\n"
               "# is listed for both eggs, each at loads 1.0, 1.25 and 1.5. Generated by\n"
               "# scripts/make-linkfail-worlds.py: do not edit.\n\n")
    answers += "".join(f'[[egg]]\nn = {n}\nname = "{name}"\ncategory = "Failure"\n\n' for n, name in EGGS)
    readme = ["# Eggs 25 and 26 test worlds: two links down together, and a flapping link", "",
              "Generated by `scripts/make-linkfail-worlds.py`. Every world is practice truth run C on the",
              "hidden 3x5 grid, plus five idle customers (110 at S0, 111 at S1, 112 at S2, 116 and",
              "117 at S6; only run18 and run19 send from them) and the part of truth run 1's background that is neither egg: 13-14 25 ms both ways; 1-2 2 ms one way (1->2) and",
              "30 ms the other; S5's links (0-5, 5-6, 5-10) down 30.9-36.0 s. Log cap 24576 B. Each",
              "world is listed for egg 25 and for egg 26, at loads 1.0, 1.25 and 1.5 (`answers.toml`).", "",
              "    scripts/practice-check.py --worlds worlds/linkfail --egg 25 --switch S --detect D",
              "    scripts/practice-check.py --worlds worlds/linkfail --egg 26 --switch S --detect D", "",
              "Measured with the truth logger (default build, S7 logs, cap raised to 64 KB for the check)",
              "at all three loads, from `print`'s link silence section, S7's own silences left out. A",
              "silence reads SILENT at_ms (the last keepalive heard) to HEARD, in s; \"both\" = both ends.",
              "What every world shares:", "",
              "- The logger calls a port SILENT after 1 s without a keepalive (10 periods), so an",
              "  outage under ~1 s leaves no record, and a logged silence runs ~0.1-0.2 s longer than",
              "  the plant.",
              "- The two ends' HEARDs differ by a tick (100 ms) at random: 10-11 in run01 reads 30.0 at",
              "  S10 and 30.1 at S11, from one plant of 8.1 s. So truth run 1's 30.0 / 30.1 s for 0-1 /",
              "  10-11 fits one event.",
              "- S5's outage (background): S0, S6 and S10 log SILENT toward S5; S5 logs only HEARDs, as",
              "  its reports can't get out while it is cut off.",
              "- Records reach the log out of time order (in run01, S0's SILENT for 0-1 is logged after",
              "  its HEARD): read by at_ms, not by position.",
              "- Failing 0-1 makes one-sided ~1.2 s silences at S6 toward S1 at higher loads (run04,",
              "  run09, run12), likely from the harness's backup routes filling S1->S6. Only both-ends rules are safe.",
              "", "| World | 25 | 26 | What | Measured |", "|---|---|---|---|---|"]
    rows = {25: [], 26: []}
    for i, (fname, on25, on26, desc, plants) in enumerate(WORLDS, 1):
        title = f"Eggs 25/26 test world {i:02} (25 {onoff(on25)}, 26 {onoff(on26)}): {desc}."
        world = base(2500 + i, f"a3-linkfail-r{i:02}", title) + BACKGROUND + plants
        world += f"[[egg]]\nn = 25\non = {str(on25).lower()}\n\n"
        world += f"[[egg]]\nn = 26\non = {str(on26).lower()}\n"
        (OUT / fname).write_text(world)
        readme.append(f"| `{fname}` | {onoff(on25)} | {onoff(on26)} | {desc} | {MEASURED[fname]} |")
        for n, on in ((25, on25), (26, on26)):
            rows[n] += [(on, load, fname) for load in LOADS]
    for n in (25, 26):
        for k, (on, load, fname) in enumerate(rows[n], 1):
            answers += (f"[[run]]\negg = {n}\nrun = {k}\non = {str(on).lower()}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    (OUT / "README.md").write_text("\n".join(readme) + "\n")


if __name__ == "__main__":
    main()
