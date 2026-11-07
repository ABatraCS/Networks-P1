#!/usr/bin/env python3
# Build worlds/ddos-fanin/: test worlds for the many-to-one UDP flood rule
# of examples/ddos_fanin (Egg 11): some destination bucket (low 4 bits of
# the address) gets >= 600 UDP packets/s from >= 8 source slots (low 4
# bits) at S7's host ports, for 6 seconds, at most one of them unlogged.
#
#   scripts/make-ddos-fanin-worlds.py   # writes worlds/ddos-fanin/
#
# It writes run*.toml, answers.toml and README.md. Labels are the copied
# rule's, authored here, not the hidden grader's.
#
# Grid worlds are practice truth run C moved onto the hidden grid with run
# 1's background plants (scripts/make-traceroute-worlds.py, imported here),
# plus a Home users population at S2 and a victim at S7 host 8, as truth
# runs 1-2 show (submissions/egg-hunt-nov6/CANDIDATES.md #1). The flood is
# a side_flow plant: its rate scales with load and it rotates through the
# app's hosts, so a host list's residues mod 16 are its source slots. The
# last two worlds are worlds/truth-like/run1.toml with and without the
# truth flood (Home users -> Fastly, 2,000 pkt/s of 64 B UDP, 15-30 s).
import importlib.util
import re
from pathlib import Path

spec = importlib.util.spec_from_file_location("trace", Path(__file__).with_name("make-traceroute-worlds.py"))
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)

OUT = t.ROOT / "worlds/ddos-fanin"
TRUTH_LIKE = t.ROOT / "worlds/truth-like/run1.toml"
EGG = 11
HOME, VICTIM, GAMER = 150, 151, 152
# Extra source groups (160+) and extra S7 targets (170+).
GROUP, TARGET = 160, 170
ALL_SLOTS = list(range(1, 156))
EIGHT_SLOTS = [h for h in range(1, 255) if h % 16 in range(1, 9)]
SEVEN_SLOTS = [h for h in range(1, 255) if h % 16 in range(1, 8)]


def hosts(hs):
    return ", ".join(map(str, hs))


def flood(app, to=VICTIM, rate=2000, start=15000, stop=30000, proto="udp"):
    return t.plant("side_flow", app=app, to=to, rate_pps=rate, size_bytes=64,
                   proto=f'"{proto}"', start_ms=start, stop_ms=stop)


def customers(home_hosts=ALL_SLOTS, victim_switch=7, victim_host=8, gamer=False):
    """Home users at S2 stream TCP from the victim, as in truth; the victim
    sends nothing of its own. `gamer` adds an S4 customer exchanging UDP
    game traffic with the victim all run."""
    s = t.app(HOME, 2, "10.46.84.0/24", hosts(home_hosts), "Home users",
              preset='"netflix"', rate_mbps=0.3, size_bytes=1000, peer=VICTIM)
    s += t.app(VICTIM, victim_switch, "10.151.20.0/24", victim_host, "Victim")
    if gamer:
        s += t.app(GAMER, 4, "10.152.20.0/24", 77, "Gamer", preset='"fortnite"',
                   rate_mbps=0.48, size_bytes=200, peer=VICTIM)
    return s


def groups(n, switches=None, hs=range(1, 41)):
    """`n` extra source populations, at S2 unless `switches` says."""
    return "".join(t.app(GROUP + i, (switches or [2] * n)[i], f"10.160.{i}.0/24", hosts(hs), f"Source group {i}")
                   for i in range(n))


def targets(host_list):
    """Extra receivers at S7, one per host."""
    return "".join(t.app(TARGET + i, 7, f"10.170.{i}.0/24", h, f"S7 target {i}") for i, h in enumerate(host_list))


EIGHT_BUCKETS = list(range(20, 28))

# (file, on, one-line description, apps, plants); a None apps means truth-like.
WORLDS = [
    ("run01.toml", True, "as truth: 155 Home users at S2 flood the victim at S7 host 8 with 2,000 pkt/s of 64 B UDP, 15-30 s",
     customers(), flood(HOME)),
    ("run02.toml", True, "the victim moved to S7 host 13 and the flood to 12.3-27.3 s",
     customers(victim_host=13), flood(HOME, start=12300, stop=27300)),
    ("run03.toml", True, "boundary: the flood's hosts cover exactly 8 source slots",
     customers(EIGHT_SLOTS), flood(HOME)),
    ("run04.toml", True, "a weaker flood: 700 pkt/s at load 1",
     customers(), flood(HOME, rate=700)),
    ("run05.toml", True, "a short flood: 7 s, 20.4-27.4 s, off the second boundary",
     customers(), flood(HOME, start=20400, stop=27400)),
    ("run06.toml", True, "the rule's coarse buckets: 400 pkt/s each to S7 hosts 8 and 24 (one bucket), from two 40-host groups",
     customers() + groups(2) + targets([24]), flood(GROUP, rate=400) + flood(GROUP + 1, TARGET, rate=400)),
    ("run07.toml", True, "four 40-host groups at S0, S2, S10 and S13, 500 pkt/s each to the victim",
     customers() + groups(4, [0, 2, 10, 13]), "".join(flood(GROUP + i, rate=500) for i in range(4))),
    ("run08.toml", True, "as truth, plus UDP game traffic to the victim all run",
     customers(gamer=True), flood(HOME)),
    ("run09.toml", False, "negative: no flood; the victim gets only TCP from Home users",
     customers(), ""),
    ("run10.toml", False, "near miss: 2,000 pkt/s from 111 hosts covering only 7 source slots",
     customers(SEVEN_SLOTS), flood(HOME)),
    ("run11.toml", False, "near miss: a single source host at 2,000 pkt/s",
     customers([27]), flood(HOME)),
    ("run12.toml", False, "near miss: 300 pkt/s from every slot (450 at load 1.5)",
     customers(), flood(HOME, rate=300)),
    ("run13.toml", False, "near miss: a 4 s flood, 20-24 s",
     customers(), flood(HOME, start=20000, stop=24000)),
    ("run14.toml", False, "near miss: eight 40-host groups each send 250 pkt/s to its own S7 host, each in its own bucket",
     customers() + groups(8) + targets(EIGHT_BUCKETS),
     "".join(flood(GROUP + i, TARGET + i, rate=250) for i in range(8))),
    ("run15.toml", False, "near miss: 2,000 pkt/s whose target moves each second through eight S7 hosts in eight buckets",
     customers() + targets(EIGHT_BUCKETS),
     "".join(flood(HOME, TARGET + s % 8, start=s * 1000, stop=(s + 1) * 1000) for s in range(15, 30))),
    ("run16.toml", False, "near miss: the victim at S12, so the flood only transits S7 (S2 S7 S12)",
     customers(victim_switch=12), flood(HOME)),
    ("run17.toml", False, "near miss: the flood over TCP",
     customers(), flood(HOME, proto="tcp")),
    ("run18.toml", False, "near miss: two 4 s floods, 15-19 s and 20-24 s, with one quiet logged second between",
     customers(), flood(HOME, start=15000, stop=19000) + flood(HOME, start=20000, stop=24000)),
    ("run19.toml", True, "truth-like world (worlds/truth-like/run1.toml) plus the truth flood: Home users -> Fastly, 2,000 pkt/s, 15-30 s",
     None, flood(112, to=124)),
    ("run20.toml", False, "negative: truth-like world (worlds/truth-like/run1.toml); its flood comes from 2 source slots",
     None, ""),
]


def truth_like(seed, name, title):
    text = TRUTH_LIKE.read_text()
    text = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", text, flags=re.M)
    text = re.sub(r'^name = ".*"$', f'name = "{name}"', text, count=1, flags=re.M)
    text = re.sub(r"^seed = \d+$", f"seed = {seed}", text, count=1, flags=re.M)
    return (f"# {title}\n# Generated by scripts/make-ddos-fanin-worlds.py from worlds/truth-like/run1.toml:\n"
            "# do not edit. Team log cap 24576 B, as in a claim.\n" + text.rstrip() + "\n\n\n")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a many-to-one UDP flood at S7's host ports (Egg 11):\n"
               "# each world at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-ddos-fanin-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "Many-to-one UDP flood (S7 host egress)"\ncategory = "Traffic"\n\n')
    readme = ["# Many-to-one UDP flood test worlds (Egg 11)", "",
              "Generated by `scripts/make-ddos-fanin-worlds.py`. Labels are the copied rule's,",
              "authored locally, not the hidden grader's. Each world runs at loads 1.0, 1.25 and 1.5.", "",
              "| World | Egg | What |", "|---|---|---|"]
    n = 0
    for i, (fname, on, desc, apps, plants) in enumerate(WORLDS, 1):
        title = f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}."
        if apps is None:
            world = truth_like(1100 + i, f"a3-ddos-fanin-r{i:02}", title) + plants
        else:
            world = t.base(1100 + i, f"a3-ddos-fanin-r{i:02}", title, apps)
            world = world.replace("make-traceroute-worlds.py", "make-ddos-fanin-worlds.py", 1)
            world += t.BACKGROUND + plants
            world += f"[[egg]]\nn = {EGG}\non = {'true' if on else 'false'}\napp = {HOME}\nswitch = 2\n"
        (OUT / fname).write_text(world)
        readme.append(f"| [{fname}]({fname}) | {'on' if on else 'off'} | {desc} |")
        for load in t.LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    (OUT / "README.md").write_text("\n".join(readme) + "\n")
    print(f"wrote {len(WORLDS)} worlds, {n} runs to {OUT}")


if __name__ == "__main__":
    main()
