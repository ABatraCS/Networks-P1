#!/usr/bin/env python3
# Build worlds/ladder/: test worlds for a detector of "a UDP sender at S4
# (Mapper) walks a repeating 0-7 TTL ladder all run" (local egg 34) on the
# hidden 3x5 grid.
#
#   scripts/make-ladder-worlds.py   # writes worlds/ladder/, worlds/ladder-stress/
#
# It writes run*.toml and answers.toml in each. The READMEs are kept by
# hand, since they hold what each world measured. worlds/ladder-stress/
# holds the egg in shapes neither truth run showed, where the rule is
# expected to break; `make check-34` grades worlds/ladder only.
#
# The grid, the background and the egg's customers are egg 30's
# (scripts/make-traceroute-worlds.py, imported here). Egg 30's claim (C3)
# keyed on "a TTL of 8 or under at S4's host port in 15 windows" and lost.
# These worlds add the near misses that rule says yes to: a constant low
# TTL, a ladder that stops partway, and a ladder from another customer at
# S4, faster or slower than Mapper's. And those a looser ladder rule says
# yes to: ladders short of TTL 7, every TTL lit by senders that each keep
# to one, and a TCP ladder.
import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("trace", Path(__file__).with_name("make-traceroute-worlds.py"))
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)

OUT = t.ROOT / "worlds/ladder"
EGG = 34
FAST, SLOW = 128, 129
# Eight more S4 customers, one per starting TTL 1-8 (run17).
ONE_TTL = range(130, 138)
# A customer at S3 (run20); in the stress set, a constant low-TTL sender
# and a ladder at Mapper's rate, both at S4.
NEIGHBOUR, LOW_NEIGHBOUR, TWIN = 138, 139, 140


def partial_mapper(on_ms, off_ms=100000, start_ms=0):
    """Mapper's ladder (8 at 20 pkt/s) from `start_ms`, on for `on_ms` and
    off for `off_ms` in turn. Only the `amazon` preset takes an on/off
    schedule (src/world.rs)."""
    return t.app(t.MAPPER, 4, "10.20.220.0/24", 125, "Mapper", preset='"amazon"', proto='"udp"',
                 rate_mbps=t.RATE, peer=t.TARGET, size_bytes=64, ttl_ladder=8,
                 on_ms=on_ms, off_ms=off_ms, start_ms=start_ms)


def s4_prober(id, prefix, name, rate=None):
    """Another customer at S4: a ladder 8 at `rate`, or only a receiver."""
    if rate is None:
        return t.app(id, 4, prefix, 40, name)
    return t.sender(id, 4, prefix, 40, name, t.TARGET, rate=rate, ladder=8)


def extra(fast=None, slow=None):
    return (s4_prober(FAST, "10.20.222.0/24", "Fast prober (S4)", fast)
            + s4_prober(SLOW, "10.20.223.0/24", "Slow prober (S4)", slow))


def one_ttl_senders():
    """Eight S4 customers, each all run at one starting TTL 1-8 and an
    eighth of Mapper's rate: Mapper's TTL counts, but no one's ladder."""
    return "".join(t.sender(id, 4, f"10.20.{224 + k}.0/24", 40, f"TTL {k + 1} sender (S4)", t.TARGET,
                            rate=t.RATE / 8, ttl_start=k + 1)
                   for k, id in enumerate(ONE_TTL))


def tcp_mapper():
    """Mapper's ladder 8 at its rate, over TCP."""
    return t.app(t.MAPPER, 4, "10.20.220.0/24", 125, "Mapper", preset='"ping"', proto='"tcp"',
                 rate_mbps=t.RATE, peer=t.TARGET, size_bytes=64, ttl_ladder=8)


def neighbour_prober():
    """A customer at S3 laddering to Mapper at S4: a ladder 9, so S4 gets
    every TTL 0-7 in order, but in on an uplink."""
    return t.sender(NEIGHBOUR, 3, "10.20.232.0/24", 40, "Neighbour prober (S3)", t.MAPPER, ladder=9)


def split_mapper():
    """Mapper's ladder 8 at its rate, sent from hosts .125 and .126 in turn."""
    return t.sender(t.MAPPER, 4, "10.20.220.0/24", "125, 126", "Mapper", t.TARGET, ladder=8)


def low_ttl_neighbour():
    """Another S4 customer all run at a constant starting TTL 4 and
    Mapper's rate."""
    return t.sender(LOW_NEIGHBOUR, 4, "10.20.233.0/24", 40, "Low-TTL neighbour (S4)", t.TARGET, ttl_start=4)


LADDER8 = t.mapper(8)
NORMAL = t.mapper()
LOW_TTL = t.sender(t.MAPPER, 4, "10.20.220.0/24", 125, "Mapper", t.TARGET, ttl_start=3)

# (file, on, one-line description, apps, plants).
WORLDS = [
    ("run01.toml", True, "as observed: Mapper S4->S7, ladder 8 (TTL 1-8), 20 pkt/s of 64 B at load 1",
     t.apps(LADDER8) + extra(), ""),
    ("run02.toml", False, "near miss: a short ladder, ladder 5 (TTL 1-5), so S4 sees 0-4 and never 5-7",
     t.apps(t.mapper(5)) + extra(), ""),
    ("run03.toml", True, "a different target: Mapper traceroutes 'Mapper's other target' at S10 with ladder 8",
     t.apps(t.mapper(8, peer=t.TARGET10)) + extra(), ""),
    ("run04.toml", True, "as observed, plus a forwarding loop: link 1-2 down 15.7-17.8 s",
     t.apps(LADDER8) + extra(), t.LOOP_12),
    ("run05.toml", True, "as observed, plus one 1 s burst of TTL-2 packets (~195/s at load 1) from another customer at S4 at 12 s",
     t.apps(LADDER8, burst=True) + extra(), ""),
    ("run06.toml", False, "negative: Mapper at normal TTL (64), the background only",
     t.apps(NORMAL) + extra(), ""),
    ("run07.toml", False, "negative: Mapper silent; only Ping (S1->S2, same rate and size, normal TTL)",
     t.apps("") + extra(), ""),
    ("run08.toml", False, "near miss: Mapper sends all run at a constant low TTL (ttl_start = 3, so S4 sees 2), no ladder",
     t.apps(LOW_TTL) + extra(), ""),
    ("run09.toml", False, "near miss: Mapper's ladder 8 for only the first 20 s, then silent",
     t.apps(partial_mapper(20000)) + extra(), ""),
    ("run10.toml", False, "near miss: Mapper's ladder 8 for only the first 30 s, then silent",
     t.apps(partial_mapper(30000)) + extra(), ""),
    ("run11.toml", False, "near miss: another customer at S4 sends ladder 8 all run, ten times Mapper's rate (~195 pkt/s at load 1); Mapper at normal TTL",
     t.apps(NORMAL) + extra(fast=t.RATE * 10), ""),
    ("run12.toml", False, "near miss: another customer at S4 sends ladder 8 all run, a quarter of Mapper's rate (~5 pkt/s at load 1); Mapper at normal TTL",
     t.apps(NORMAL) + extra(slow=t.RATE / 4), ""),
    ("run13.toml", False, "near miss: a ladder at another switch: Probe at S10 to S14, ladder 8, 20 pkt/s; Mapper at normal TTL",
     t.apps(NORMAL, probe=8) + extra(), ""),
    ("run14.toml", False, "near miss: forwarding loops nearly all run. Link 1-2 down 2.0-38.0 s; Mapper at normal TTL",
     t.apps(NORMAL) + extra(), t.LOOP_12_LONG),
    ("run15.toml", False, "near miss: one 1 s burst of TTL-2 packets (~195/s at load 1) from another customer at S4 at 12 s; Mapper at normal TTL",
     t.apps(NORMAL, burst=True) + extra(), ""),
    ("run16.toml", False, "near miss: Mapper's ladder 7 (TTL 1-7), in order at its rate, so S4 never sees 7",
     t.apps(t.mapper(7)) + extra(), ""),
    ("run17.toml", False, "near miss: eight other customers at S4, each all run at one starting TTL 1-8 and an eighth of Mapper's rate; every TTL 0-7 lit, no ladder; Mapper at normal TTL",
     t.apps(NORMAL) + extra() + one_ttl_senders(), ""),
    ("run18.toml", False, "near miss: Mapper's ladder 8 at its rate over TCP, not UDP",
     t.apps(tcp_mapper()) + extra(), ""),
    ("run19.toml", True, "a taller ladder: ladder 10 (TTL 1-10) at Mapper's rate, so 0-7 get 8 in 10 of its packets",
     t.apps(t.mapper(10)) + extra(), ""),
    ("run20.toml", False, "near miss: a customer at S3 sends ladder 9 to Mapper all run, so S4 gets every TTL 0-7 in order but on an uplink; Mapper at normal TTL",
     t.apps(NORMAL) + extra() + neighbour_prober(), ""),
    ("run21.toml", False, "near miss: Mapper's ladder 8 on and off all run, 5 s each",
     t.apps(partial_mapper(5000, off_ms=5000)) + extra(), ""),
    ("run22.toml", True, "as observed, but Mapper starts 2 s late",
     t.apps(partial_mapper(100000, start_ms=2000)) + extra(), ""),
    ("run23.toml", False, "near miss: Mapper's ladder 8 from 10 s to the end only",
     t.apps(partial_mapper(100000, start_ms=10000)) + extra(), ""),
]

STRESS_OUT = t.ROOT / "worlds/ladder-stress"
# The egg as the user put it (a UDP customer's repeating 0-7 ladder, all
# run) in shapes neither truth run showed, where the rule's rate bounds or
# its one-sender steps are expected to break. Not part of `make check-34`.
STRESS = [
    ("run01.toml", True, "a deeper ladder: ladder 12 at Mapper's rate, so 0-7 get 8 in 12 of its packets",
     t.apps(t.mapper(12)) + extra(), ""),
    ("run02.toml", True, "a deeper ladder: ladder 16 at Mapper's rate, so 0-7 get half its packets",
     t.apps(t.mapper(16)) + extra(), ""),
    ("run03.toml", True, "Mapper's ladder 8 at half its rate",
     t.apps(t.mapper(8, rate=t.RATE / 2)) + extra(), ""),
    ("run04.toml", True, "Mapper's ladder 8 at three quarters of its rate",
     t.apps(t.mapper(8, rate=t.RATE * 3 / 4)) + extra(), ""),
    ("run05.toml", True, "Mapper's ladder 8 at twice its rate",
     t.apps(t.mapper(8, rate=t.RATE * 2)) + extra(), ""),
    ("run06.toml", True, "Mapper's ladder 8 at three times its rate",
     t.apps(t.mapper(8, rate=t.RATE * 3)) + extra(), ""),
    ("run07.toml", True, "as observed, plus another S4 customer all run at a constant starting TTL 4 and Mapper's rate",
     t.apps(LADDER8) + extra() + low_ttl_neighbour(), ""),
    ("run08.toml", True, "Mapper's ladder 8 at its rate, sent from two of its hosts in turn",
     t.apps(split_mapper()) + extra(), ""),
    ("run09.toml", False, "near miss: another S4 customer sends ladder 8 all run at Mapper's rate; Mapper at normal TTL",
     t.apps(NORMAL) + extra() + s4_prober(TWIN, "10.20.234.0/24", "Twin prober (S4)", t.RATE), ""),
]


def write(out, worlds, seed, tag, what):
    """Write `worlds` and their answers.toml into `out`."""
    out.mkdir(parents=True, exist_ok=True)
    answers = (f"# {what}s for a detector of a repeating 0-7 TTL ladder from a UDP\n"
               "# sender at S4 (Mapper) on the hidden grid: each world at loads 1.0,\n"
               "# 1.25 and 1.5.\n"
               "# Generated by scripts/make-ladder-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "TTL ladder all run (Mapper at S4)"\ncategory = "Traffic"\n\n')
    n = 0
    for i, (fname, on, desc, apps, plants) in enumerate(worlds, 1):
        title = f"Egg {EGG} {what.lower()} {i:02} ({'on' if on else 'off'}): {desc}."
        world = t.base(seed + i, f"a3-ladder-{tag}{i:02}", title, apps)
        world = world.replace("make-traceroute-worlds.py", "make-ladder-worlds.py", 1)
        world += t.BACKGROUND + plants
        world += f"[[egg]]\nn = {EGG}\non = {'true' if on else 'false'}\napp = {t.MAPPER}\nswitch = 4\n"
        (out / fname).write_text(world)
        for load in t.LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (out / "answers.toml").write_text(answers.rstrip() + "\n")


def main():
    write(OUT, WORLDS, 3400, "r", "Test world")
    write(STRESS_OUT, STRESS, 3500, "s", "Stress world")


if __name__ == "__main__":
    main()
