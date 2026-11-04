#!/usr/bin/env python3
# Build worlds/traceroute/: test worlds for a detector of "Mapper (at S4)
# runs a traceroute" (local egg 30) on the hidden 3x5 grid of SUBMITTING.md.
#
#   scripts/make-traceroute-worlds.py            # writes worlds/traceroute/
#
# It writes run*.toml and answers.toml. worlds/traceroute/README.md is kept
# by hand, since it holds what each world measured.
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-grid-world.py does), with the practice plants dropped, plus
# truth run 1's customers that matter here and its background
# (submissions/run1/FINDINGS.md):
#   - Mapper (10.20.220.0/24, host .125) at S4, 20 UDP packets/s of 64 B at
#     load 1, to Mapper's target (10.23.169.0/24) at S7: route S4 S3 S2 S7;
#   - Ping (10.11.81.0/24, host .193) at S1, the same rate and size, to
#     Ping's peer (10.53.189.0/24, host .215) at S2, always at normal TTL;
#   - 13-14 slow both ways, 25 ms; 1-2 asymmetric, 1->2 2 ms, 2->1 30 ms;
#   - 1-6 flapping: four silences of 1.7 s between 5.9 and 19.6 s;
#   - 0-1 and 10-11 down 21.9-30.0 s;
#   - S5 down 30.9-36.0 s (its links 0-5, 5-6 and 5-10 fail).
#
# The traceroute is not a plant: the simulator has no TTL plant
# (src/sim/plant.rs). It is the app row's `ttl_ladder = n`
# (src/world.rs, src/app.rs build_packet): packet i starts at TTL
# (i mod n) + 1. The harness takes 1 at each switch before the program sees
# the packet and drops one that arrives with 0, so a TTL-k packet is seen
# with TTL 0 at the k-th switch of its path and dies at the next. Run 1's
# Mapper delivered 470 of 762 packets (61.7%); ladder 8 on a 4-switch path
# delivers TTL 4..8, 5/8 = 62.5%, and reproduces 10-14 delivered a second.
# Team log cap 24576 B, as in a claim.
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/traceroute"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]
EGG = 30

MAPPER, TARGET, PING, PING_PEER, TARGET10, PROBE, PROBE_PEER, BURST = 120, 121, 122, 123, 124, 125, 126, 127
RATE = 0.01  # Mbit/s at load 1: 10,000 / 512 bit = 19.5 packets/s of 64 B, as run 1 shows


def app(id, switch, prefix, host, name, **kw):
    s = f'[[app]]\nid = {id}\nswitch = {switch}\nprefix = "{prefix}"\nhosts = [{host}]\nname = "{name}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


def sender(id, switch, prefix, host, name, peer, rate=RATE, ladder=None, ttl_start=None):
    kw = dict(preset='"ping"', proto='"udp"', rate_mbps=rate, peer=peer, size_bytes=64)
    if ladder:
        kw["ttl_ladder"] = ladder
    if ttl_start:
        kw["ttl_start"] = ttl_start
    return app(id, switch, prefix, host, name, **kw)


def apps(mapper="", ping=True, probe=None, burst=False):
    """The run-1 customers of this egg. `mapper` is Mapper's own row
    (empty: Mapper only receives). `probe` is a ladder for the S10 probe."""
    s = mapper or app(MAPPER, 4, "10.20.220.0/24", 125, "Mapper")
    s += app(TARGET, 7, "10.23.169.0/24", 1, "Mapper's target")
    s += app(TARGET10, 10, "10.23.170.0/24", 1, "Mapper's other target")
    if ping:
        s += sender(PING, 1, "10.11.81.0/24", 193, "Ping", PING_PEER)
    else:
        s += app(PING, 1, "10.11.81.0/24", 193, "Ping")
    s += app(PING_PEER, 2, "10.53.189.0/24", 215, "Ping's peer")
    if probe:
        s += sender(PROBE, 10, "10.66.10.0/24", 7, "Probe", PROBE_PEER, ladder=probe)
    else:
        s += app(PROBE, 10, "10.66.10.0/24", 7, "Probe")
    s += app(PROBE_PEER, 14, "10.66.14.0/24", 9, "Probe's peer")
    if burst:
        # One 1 s burst of TTL-2 packets, ~195 a second at load 1.
        s += app(BURST, 4, "10.20.221.0/24", 33, "Burst (S4)", preset='"amazon"', proto='"udp"',
                 rate_mbps=0.1, peer=TARGET, size_bytes=64, ttl_start=2,
                 on_ms=1000, off_ms=100000, start_ms=12000)
    else:
        s += app(BURST, 4, "10.20.221.0/24", 33, "Burst (S4)")
    return s


def mapper(ladder=None, rate=RATE, peer=TARGET):
    return sender(MAPPER, 4, "10.20.220.0/24", 125, "Mapper", peer, rate=rate, ladder=ladder)


def plant(kind, **kw):
    s = f'[[plant]]\nkind = "{kind}"\n'
    for k, v in kw.items():
        s += f"{k} = {v}\n"
    return s + "\n"


BACKGROUND = (
    plant("link_delay", a=13, b=14, a_to_b_us=25000, b_to_a_us=25000)
    + plant("link_delay", a=1, b=2, a_to_b_us=2000, b_to_a_us=30000)
    + "".join(plant("fail", a=1, b=6, at_ms=t, for_ms=1700) for t in (5900, 9900, 13900, 17900))
    + plant("fail", a=0, b=1, at_ms=21900, for_ms=8100)
    + plant("fail", a=10, b=11, at_ms=21900, for_ms=8100)
    + "".join(plant("fail", a=a, b=b, at_ms=30900, for_ms=5100) for a, b in ((0, 5), (5, 6), (5, 10)))
)

# Link 1-2 down 15.7-17.8 s, between the 1-6 flaps: S1<->S6 and S2<->S7 loop
# (examples/our_logger/NOTES.md, "Forwarding loops").
LOOP_12 = plant("fail", a=1, b=2, at_ms=15700, for_ms=2100)
# Link 1-2 down 2.0-38.0 s: the same loops nearly all run, as long as
# Mapper's ladder lasts.
LOOP_12_LONG = plant("fail", a=1, b=2, at_ms=2000, for_ms=36000)
# Link 2-7 down 2.0-5.8 s, before the first 1-6 flap, on Mapper's own path:
# S2's backup toward S7 is S1, whose shortest path to S7 ties between S2
# and S6 and takes S2.
LOOP_27 = plant("fail", a=2, b=7, at_ms=2000, for_ms=3800)

# (file, on, one-line description, apps, plants).
WORLDS = [
    ("run01.toml", True, "as observed: Mapper S4->S7, ladder 8 (TTL 1-8), 20 pkt/s of 64 B at load 1",
     apps(mapper(8)), ""),
    ("run02.toml", True, "short ladder: ladder 5 (TTL 1-5), 4 of 5 probes expire",
     apps(mapper(5)), ""),
    ("run03.toml", True, "long ladder at half the rate: ladder 16, 10 pkt/s",
     apps(mapper(16, rate=RATE / 2)), ""),
    ("run04.toml", True, "long ladder, few losses: ladder 20 at 20 pkt/s, so each hop sees one TTL-0 probe a second and 85% are delivered",
     apps(mapper(20)), ""),
    ("run05.toml", True, "a different target: Mapper traceroutes 'Mapper's other target' at S10 (6 hops) with ladder 8",
     apps(mapper(8, peer=TARGET10)), ""),
    ("run06.toml", True, "as observed, plus a forwarding loop: ladder 8, and link 1-2 down 15.7-17.8 s",
     apps(mapper(8)), LOOP_12),
    ("run07.toml", False, "negative: Mapper at normal TTL (64), the background only",
     apps(mapper()), ""),
    ("run08.toml", False, "near miss: Mapper silent; only Ping (S1->S2, same rate and size, normal TTL)",
     apps(""), ""),
    ("run09.toml", False, "near miss: forwarding loops only. Link 1-2 down 15.7-17.8 s, so S1<->S6 and S2<->S7 loop and drain TTL to 0; Mapper at normal TTL",
     apps(mapper()), LOOP_12),
    ("run10.toml", False, "near miss: a loop on Mapper's own path. Link 2-7 down 2.0-5.8 s, so Mapper's packets loop S2<->S1 and die of TTL; Mapper at normal TTL",
     apps(mapper()), LOOP_27),
    ("run11.toml", False, "near miss: one 1 s burst of TTL-2 packets (~195/s at load 1) from another customer at S4 toward Mapper's target, at 12 s; Mapper at normal TTL",
     apps(mapper(), burst=True), ""),
    ("run12.toml", False, "near miss: a traceroute by another customer at another switch: Probe at S10 to S14, ladder 8, 20 pkt/s; Mapper at normal TTL",
     apps(mapper(), probe=8), ""),
    ("run13.toml", False, "near miss: forwarding loops nearly all run. Link 1-2 down 2.0-38.0 s, so S1<->S6 and S2<->S7 loop the whole time; Mapper at normal TTL",
     apps(mapper()), LOOP_12_LONG),
]


def base(seed: int, name: str, title: str, extra_apps: str) -> str:
    text = SRC.read_text()
    head, rest = text.split("[[switch]]", 1)
    body = rest[rest.index("[[app]]"):]
    body = body[: body.index("[[plant]]")] if "[[plant]]" in body else body
    body = re.sub(r"^switch = (\d+)$", lambda m: f"switch = {MOVE[int(m.group(1))]}", body, flags=re.M)
    body = body.replace("[workload]", extra_apps + "[workload]", 1)
    body = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", body, flags=re.M)
    head = head[head.index("[world]"):]
    head = re.sub(r'^name = ".*"$', f'name = "{name}"', head, count=1, flags=re.M)
    head = re.sub(r"^seed = \d+$", f"seed = {seed}", head, count=1, flags=re.M)
    topo = "".join(f"[[switch]]\nid = {i}\n\n" for i in range(15))
    topo += "".join(f"[[link]]\na = {a}\nb = {b}\n\n" for a, b in LINKS)
    comment = (f"# {title}\n# Generated by scripts/make-traceroute-worlds.py: do not edit. The answer is\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n\n"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a detector of Mapper's traceroute (Mapper at S4) on the\n"
               "# hidden grid, as the practice answers are laid out: each world at loads\n"
               "# 1.0, 1.25 and 1.5. Generated by scripts/make-traceroute-worlds.py: do not\n"
               "# edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "Traceroute (Mapper at S4)"\ncategory = "Traffic"\n\n')
    n = 0
    for i, (fname, on, desc, extra, plants) in enumerate(WORLDS, 1):
        world = base(3000 + i, f"a3-traceroute-r{i:02}",
                     f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}.", extra)
        world += BACKGROUND + plants
        world += f"[[egg]]\nn = {EGG}\non = {'true' if on else 'false'}\napp = {MAPPER}\nswitch = 4\n"
        (OUT / fname).write_text(world)
        for load in LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")


if __name__ == "__main__":
    main()
