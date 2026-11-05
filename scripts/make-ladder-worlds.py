#!/usr/bin/env python3
# Build worlds/ladder/: test worlds for a detector of "a UDP sender at S4
# (Mapper) walks a repeating 0-7 TTL ladder all run" (local egg 34) on the
# hidden 3x5 grid.
#
#   scripts/make-ladder-worlds.py            # writes worlds/ladder/
#
# It writes run*.toml and answers.toml. worlds/ladder/README.md is kept by
# hand, since it holds what each world measured.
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


def partial_mapper(on_ms):
    """Mapper's ladder (8 at 20 pkt/s) for the first `on_ms`, then silent.
    Only the `amazon` preset takes an on/off schedule (src/world.rs)."""
    return t.app(t.MAPPER, 4, "10.20.220.0/24", 125, "Mapper", preset='"amazon"', proto='"udp"',
                 rate_mbps=t.RATE, peer=t.TARGET, size_bytes=64, ttl_ladder=8,
                 on_ms=on_ms, off_ms=100000, start_ms=0)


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
]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a detector of a repeating 0-7 TTL ladder from a UDP\n"
               "# sender at S4 (Mapper) on the hidden grid: each world at loads 1.0,\n"
               "# 1.25 and 1.5.\n"
               "# Generated by scripts/make-ladder-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "TTL ladder all run (Mapper at S4)"\ncategory = "Traffic"\n\n')
    n = 0
    for i, (fname, on, desc, apps, plants) in enumerate(WORLDS, 1):
        title = f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}."
        world = t.base(3400 + i, f"a3-ladder-r{i:02}", title, apps)
        world = world.replace("make-traceroute-worlds.py", "make-ladder-worlds.py", 1)
        world += t.BACKGROUND + plants
        world += f"[[egg]]\nn = {EGG}\non = {'true' if on else 'false'}\napp = {t.MAPPER}\nswitch = 4\n"
        (OUT / fname).write_text(world)
        for load in t.LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")


if __name__ == "__main__":
    main()
