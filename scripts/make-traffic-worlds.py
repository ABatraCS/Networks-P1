#!/usr/bin/env python3
# Build worlds/traffic/: test worlds for two traffic eggs seen in truth
# run 1 (submissions/run1/FINDINGS.md #7, #8) on the hidden 3x5 grid:
#   egg 31 "UDP flood into S2": small UDP entering at S2 jumps by ~2,000
#          pkt/s of 64 B for 15 s (15-29 s) to a destination it already
#          talks to at S7;
#   egg 32 "a customer stops for good": Login's peer (10.11.92.0/24 at S8)
#          sends TCP at 25 pkt/s of 100 B, then nothing from 18 s on.
#
#   scripts/make-traffic-worlds.py            # writes worlds/traffic/
#
# Every world is practice truth run C moved onto the grid (as
# scripts/make-asym12-worlds.py does), with the practice plants dropped,
# plus truth run 1's background (1-6 flap, 0-1 and 10-11 down, S5 down,
# 13-14 25 ms both ways, 1-2 2/30 ms one way each) and run-1-like
# customers on run 1's prefixes and switches (RUN1_APPS below). Then each
# world's own plants. Team log cap 24576 B, as in a claim.
#
# How run 1's customers are modelled (see worlds/traffic/README.md):
# - The customer list is the preset senders in address order, and our
#   logger tracks the first 15. Run 1 tracked 10.11.81 (Ping) then
#   10.13.43 (Zoom): 10.11.92 (the second Login) was not on the list, so
#   on the hidden network it is not a preset sender. It is modelled here as
#   a plain app (Login's peer) whose own traffic is a side flow, which is
#   unacknowledged like run 1's. 15 run-1 senders sit below 10.44, so Home
#   users (10.46.84, the flood's source) is untracked, as in run 1.
# - Home users (155 hosts, S2) talk UDP to Fastly (one host, S7). The
#   flood is a side flow from Home users to Fastly: same sources, same
#   destination, so no new (source, destination) pairs, as in run 1.
# - Sync (10.23.92 at S1) is an on/off customer whose first burst comes at
#   19 s (amazon preset, start_ms), in every world: background.
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "worlds/traffic"
SRC = ROOT / "worlds/practice/truth/run-c.toml"

LINKS = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
MOVE = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
LOADS = [1.0, 1.25, 1.5]

# App ids used by the plants.
LOGIN, LOGIN_PEER = 200, 201      # Login at S7, its peer (10.11.92) at S8
HOME, FASTLY = 202, 203           # Home users at S2, Fastly at S7
VAULT, VAULT_PEER = 218, 219      # Vault at S3, its peer at S7
STEAM = 104                       # practice Steam, moved to S8
BULK = 230                        # only in the TCP-bulk near miss
# Login's peer's prefix as in run 1, and the fresh one run17 deals it
# (hidden runs may deal prefixes afresh, as practice egg 22 does Spotify's).
LOGIN_PEER_PREFIX = "10.11.92.0/24"
FRESH_PEER_PREFIX = "10.37.140.0/24"


def app(id, switch, prefix, name, hosts=None, **kw):
    s = f'[[app]]\nid = {id}\nswitch = {switch}\nprefix = "{prefix}"\n'
    if hosts is not None:
        s += f"hosts = {hosts}\n"
    s += f'name = "{name}"\n'
    for k, v in kw.items():
        s += f'{k} = "{v}"\n' if isinstance(v, str) else f"{k} = {v}\n"
    return s + "\n"


# Run 1's customers on their prefixes and switches. Rates are read off run
# 1's log (print --detail) where it tracked them, guessed where it didn't.
def run1_apps(peer_prefix=LOGIN_PEER_PREFIX):
    return (
    # Login: 25 pkt/s of 100 B TCP from three hosts to one host at S8.
    app(LOGIN, 7, "10.22.59.0/24", "Login", "[5, 224, 113]", preset="netflix", rate_mbps=0.02,
        size_bytes=100, peer=LOGIN_PEER)
    + app(LOGIN_PEER, 8, peer_prefix, "Login", "[98]", peer=LOGIN)
    # Home users -> Fastly: many hosts, small UDP (run 1's untracked UDP at
    # S2 is ~275 pkt/s of ~194 B with Fortnite and Ping's peer).
    + app(HOME, 2, "10.46.84.0/24", "Home users", 155, preset="fortnite", rate_mbps=0.30,
          size_bytes=200, peer=FASTLY)
    + app(FASTLY, 7, "10.50.151.0/24", "Fastly", "[1]")
    # Fortnite (10.42.152 at S2) and its other end at S7.
    + app(204, 2, "10.42.152.0/24", "Fortnite", "[200]", preset="fortnite", rate_mbps=0.08,
          size_bytes=200, peer=205)
    + app(205, 7, "10.31.43.0/24", "Fortnite", "[7]", preset="fortnite", rate_mbps=0.08,
          size_bytes=200, peer=204)
    # Cloudflare users (tracked and flat in run 1): 100 B TCP.
    + app(206, 2, "10.28.6.0/24", "Cloudflare users", 8, preset="netflix", rate_mbps=0.27,
          size_bytes=100, peer=207)
    + app(207, 7, "10.28.45.0/24", "Cloudflare", "[1]")
    # Sync: 47 x 1000 B every 4 s from 19-20 s, acked at S6.
    + app(208, 1, "10.23.92.0/24", "Sync", "[3]", preset="amazon", rate_mbps=0.376,
          peer=209, on_ms=1000, off_ms=3000, start_ms=20000)
    + app(209, 6, "10.53.116.0/24", "Sync's peer", "[9]")
    # Jane Street (S2), Ping (S1) and Ping's peer (S2), Zoom x2, Mapper,
    # Vault: run-1 senders that fill the first 15 places of the list.
    + app(210, 2, "10.3.164.0/24", "Jane Street", "[11, 12]", preset="jane_street", rate_mbps=0.11,
          size_bytes=200, peer=211)
    + app(211, 7, "10.56.26.0/24", "Jane Street's peer", "[4]")
    + app(212, 1, "10.11.81.0/24", "Ping", "[2]", preset="ping", rate_mbps=0.01, size_bytes=64, peer=213)
    + app(213, 2, "10.53.189.0/24", "Ping's peer", "[2]", preset="ping", rate_mbps=0.01,
          size_bytes=64, peer=212)
    + app(214, 10, "10.13.43.0/24", "Zoom", "[6]", preset="fortnite", rate_mbps=0.18,
          size_bytes=200, peer=215)
    + app(215, 0, "10.22.154.0/24", "Zoom", "[6]", preset="fortnite", rate_mbps=0.18,
          size_bytes=200, peer=214)
    + app(216, 4, "10.20.220.0/24", "Mapper", "[1]", preset="ping", rate_mbps=0.01, size_bytes=64,
          peer=217)
    + app(217, 7, "10.23.169.0/24", "Mapper's target", "[1]")
    + app(VAULT, 3, "10.27.60.0/24", "Vault", "[4]", preset="netflix", rate_mbps=0.42, size_bytes=500,
          peer=VAULT_PEER)
    + app(VAULT_PEER, 7, "10.26.92.0/24", "Vault's peer", "[4]")
    )

# A TCP bulk transfer at S2 for the near miss: 1,000 B packets at the
# flood's byte rate (1.024 Mbit/s) for 15 s from 15 s, acknowledged.
BULK_APP = (
    app(BULK, 2, "10.57.12.0/24", "Bulk (S2)", "[40]", preset="amazon", rate_mbps=1.024,
        peer=FASTLY, on_ms=15000, off_ms=60000, start_ms=15000)
)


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


def flow(src, dst, pps, size, proto, start=None, stop=None):
    kw = dict(app=src, to=dst, rate_pps=pps, size_bytes=size, proto=f'"{proto}"')
    if start is not None:
        kw["start_ms"] = start
    if stop is not None:
        kw["stop_ms"] = stop
    return plant("side_flow", **kw)


def flood(start=15000, stop=30000, pps=2000, src=HOME, dst=FASTLY, size=64):
    return flow(src, dst, pps, size, "udp", start, stop)


def login(start=None, stop=None, pps=25):
    # Login's peer's own traffic: 100 B TCP to Login, unacknowledged.
    return flow(LOGIN_PEER, LOGIN, pps, 100, "tcp", start, stop)


LOGIN_ALL_RUN = login()

# (file, egg 31 on, egg 32 on, one-line description, plants, extra apps).
# Each world's plants include Login's peer's traffic, which runs all
# run unless the world says otherwise.
WORLDS = [
    ("run01.toml", True, True, "both, as observed in truth run 1: UDP flood from Home users (S2) to Fastly (S7), "
     "2000 pkt/s of 64 B, 15-30 s; Login's peer (S8) stops for good at 18 s",
     flood() + login(stop=18000), ""),
    ("run02.toml", False, False, "neither: background and run-1 customers only (Sync's late start included)",
     LOGIN_ALL_RUN, ""),
    ("run03.toml", True, False, "flood as observed (2000 pkt/s of 64 B, 15-30 s), Login normal",
     flood() + LOGIN_ALL_RUN, ""),
    ("run04.toml", True, False, "flood earlier and shorter: 8 s, 8-16 s, 2000 pkt/s of 64 B",
     flood(8000, 16000) + LOGIN_ALL_RUN, ""),
    ("run05.toml", True, False, "flood at half the rate: 1000 pkt/s of 64 B, 15-30 s",
     flood(pps=1000) + LOGIN_ALL_RUN, ""),
    ("run06.toml", False, True, "Login's peer stops for good at 18 s, as observed; no flood",
     login(stop=18000), ""),
    ("run07.toml", False, True, "Login's peer stops for good early, at 10 s",
     login(stop=10000), ""),
    ("run08.toml", False, True, "Login's peer stops for good late, at 30 s",
     login(stop=30000), ""),
    ("run09.toml", False, False, "near miss 31: the same flood all run (2000 pkt/s of 64 B, 0-40 s): high but steady",
     flood(start=0, stop=None) + LOGIN_ALL_RUN, ""),
    ("run10.toml", False, False, "near miss 31: the same flood entering at S8, not S2 (Login's peer, also "
     "untracked, to Login at S7), 15-30 s",
     flood(src=LOGIN_PEER, dst=LOGIN) + LOGIN_ALL_RUN, ""),
    ("run11.toml", False, False, "near miss 31: a 2 s burst, 15-17 s, 2000 pkt/s of 64 B",
     flood(15000, 17000) + LOGIN_ALL_RUN, ""),
    ("run12.toml", False, False, "near miss 31: a TCP bulk transfer at S2 of the flood's byte rate "
     "(1.024 Mbit/s of 1000 B, acked) to Fastly, 15-30 s",
     LOGIN_ALL_RUN, BULK_APP),
    ("run13.toml", False, False, "near miss 32: Login's peer pauses 8 s (10-18 s) and comes back",
     login(stop=10000) + login(start=18000), ""),
    ("run14.toml", False, False, "near miss 32: a different customer at S8 stops for good: Steam paused from 18 s "
     "past the end of the run",
     LOGIN_ALL_RUN + plant("pause", app=STEAM, at_ms=18000, for_ms=60000), ""),
    ("run15.toml", False, False, "near miss 32: Login's peer slows from 25 to 5 pkt/s at 18 s but never stops",
     login(stop=18000) + login(start=18000, pps=5), ""),
    ("run16.toml", False, False, "near miss 32: a late starter at S8: Login's peer silent until 19 s, then 25 pkt/s "
     "(the mirror of Sync's late start)",
     login(start=19000), ""),
    ("run17.toml", False, True, f"Login's peer on a fresh prefix ({FRESH_PEER_PREFIX}, not 10.11.92) stops for "
     "good at 18 s, as observed; no flood",
     login(stop=18000), ""),
]
# Worlds whose Login's peer is not on run 1's prefix.
PEER_PREFIX = {"run17.toml": FRESH_PEER_PREFIX}


def base(seed: int, name: str, title: str, extra_apps: str, peer_prefix: str) -> str:
    text = SRC.read_text()
    head, rest = text.split("[[switch]]", 1)
    body = rest[rest.index("[[app]]"):]
    body = body[: body.index("[[plant]]")] if "[[plant]]" in body else body
    body = re.sub(r"^switch = (\d+)$", lambda m: f"switch = {MOVE[int(m.group(1))]}", body, flags=re.M)
    body = body.replace("[workload]", run1_apps(peer_prefix) + extra_apps + "[workload]", 1)
    body = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", body, flags=re.M)
    head = head[head.index("[world]"):]
    head = re.sub(r'^name = ".*"$', f'name = "{name}"', head, count=1, flags=re.M)
    head = re.sub(r"^seed = \d+$", f"seed = {seed}", head, count=1, flags=re.M)
    topo = "".join(f"[[switch]]\nid = {i}\n\n" for i in range(15))
    topo += "".join(f"[[link]]\na = {a}\nb = {b}\n\n" for a, b in LINKS)
    comment = (f"# {title}\n# Generated by scripts/make-traffic-worlds.py: do not edit. The answers are\n"
               "# in answers.toml. Team log cap 24576 B, as in a claim.\n")
    return comment + head + topo + body.rstrip() + "\n\n\n"


def onoff(b):
    return "ON" if b else "off"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for two traffic eggs on the hidden grid: 31, a UDP flood\n"
               "# into S2, and 32, a customer (Login's peer at S8) that stops for good.\n"
               "# Each world at loads 1.0, 1.25 and 1.5, once per egg. Generated by\n"
               "# scripts/make-traffic-worlds.py: do not edit.\n\n"
               '[[egg]]\nn = 31\nname = "UDP flood into S2"\ncategory = "Traffic"\n\n'
               '[[egg]]\nn = 32\nname = "A customer stops for good"\ncategory = "Traffic"\n\n')
    rows = {31: [], 32: []}
    for i, (fname, on31, on32, desc, plants, extra) in enumerate(WORLDS, 1):
        world = base(3100 + i, f"a3-traffic-r{i:02}",
                     f"Traffic test world {i:02} (egg 31 {onoff(on31)}, egg 32 {onoff(on32)}): {desc}.", extra,
                     PEER_PREFIX.get(fname, LOGIN_PEER_PREFIX))
        world += BACKGROUND + plants
        world += f"[[egg]]\nn = 31\non = {'true' if on31 else 'false'}\nswitch = 2\n\n"
        world += f"[[egg]]\nn = 32\non = {'true' if on32 else 'false'}\napp = {LOGIN_PEER}\n"
        (OUT / fname).write_text(world)
        for egg, on in ((31, on31), (32, on32)):
            for load in LOADS:
                rows[egg].append((on, load, fname))
    for egg in (31, 32):
        for n, (on, load, fname) in enumerate(rows[egg], 1):
            answers += (f"[[run]]\negg = {egg}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    readme = README_HEAD
    for i, (fname, on31, on32, desc, _, _) in enumerate(WORLDS, 1):
        readme += f"| `{fname}` | {onoff(on31)} | {onoff(on32)} | {desc} |\n"
    readme += README_MEASURED
    (OUT / "README.md").write_text(readme)


README_HEAD = """# Eggs 31 and 32 test worlds: a UDP flood into S2, a customer that stops

Generated by `scripts/make-traffic-worlds.py`: do not edit. Each world is
practice truth run C on the hidden 3x5 grid (practice plants dropped), plus
truth run 1's background and run-1-like customers, then its own plants.
Every world is listed for both eggs at loads 1.0, 1.25 and 1.5
(`answers.toml`, 51 runs per egg). Log cap 24576 B, as in a claim.

The claim build is `make logger-traffic` (feature `traffic`): **S3 logs,
and only S2 and S8 send TRAFFIC** (both are S3's neighbours). So the
worlds put everything the eggs are about at S2 (the flood) and S8 (the
customer that stops), and a near miss that happens anywhere else (S3
included: S3 does not send its own TRAFFIC) is invisible to the claim.

    scripts/practice-check.py --worlds worlds/traffic --egg 31 \\
        --switch examples/our_logger/target/traffic/wasm32-unknown-unknown/release/our_logger.wasm \\
        --detect examples/our_detectors/target/wasm32-unknown-unknown/release/egg31_udp_flood_s2.wasm
    (and --egg 32 with egg32_login_stops.wasm)

## Background, in every world

- 13-14 25 ms both ways; 1-2 2 ms 1->2 and 30 ms 2->1; 1-6 down four times
  for 1.7 s (5.9-19.6 s); 0-1 and 10-11 down 21.9-30.0 s; S5's links down
  30.9-36.0 s.
- Run 1's customers on run 1's prefixes and switches (ids 200-219):
  - **Login** 10.22.59.0/24 at S7 (hosts .5, .224, .113): 25 pkt/s of
    100 B TCP to **Login's peer** 10.11.92.98 at S8, acked.
  - **Login's peer** 10.11.92.0/24 at S8 (the second Login) is a plain
    app (no preset). Its own traffic back to Login, 25 pkt/s of 100 B
    TCP, is a `side_flow`: unacknowledged, as in run 1. Egg 32 is this
    flow ending. Why no preset: 10.11.92 would sort 6th in run 1's
    CUSTOMERS list, but it isn't there, and CUSTOMERS appears to hold
    only apps with a preset. An app with no preset that sends only
    through a plant reproduces that: it is never on the list, here or
    (we believe) on the hidden network.
  - **Home users** 10.46.84.0/24 at S2 (155 hosts), 0.30 Mbit/s of 200 B
    UDP to **Fastly** 10.50.151.1 at S7. Egg 31 is a `side_flow` of 64 B
    UDP from Home users to Fastly: the same sources and destination, so it
    opens no new (source, destination) pairs.
  - **Fortnite** 10.42.152 (S2) <-> 10.31.43 (S7), **Cloudflare users**
    10.28.6 (S2, 100 B TCP to S7), **Jane Street** 10.3.164 (S2),
    **Ping** 10.11.81 (S1) <-> **Ping's peer** 10.53.189 (S2), **Zoom**
    10.13.43 (S10) <-> 10.22.154 (S0), **Mapper** 10.20.220 (S4),
    **Vault** 10.27.60 (S3, 500 B TCP to S7).
  - **Sync** 10.23.92.0/24 at S1: an on/off sender (amazon preset), 1 s
    on / 3 s off at 0.376 Mbit/s, first burst at 20 s, acked at S6. So
    every world has run 1's "late starter".
- **Who is tracked.** The customer list is the preset senders in address
  order; our logger tracks the first 15. As in run 1, that ends at
  Fortnite 10.42.152: **Home users and 10.11.92 are untracked ("unknown",
  customer 0)**, so the flood is unknown UDP at S2 and Login's peer is
  unknown TCP at S8. Run 1's CUSTOMERS list went straight from 10.11.81
  (Ping) to 10.13.43 (Zoom), so on the hidden network 10.11.92 is not a
  preset customer either: a detector cannot rely on it being tracked.
- **Login's peer's prefix.** The claim build counts 10.11.92.0/24 on its
  own, and egg 32's detector pins it; if that prefix sends nothing it
  falls back to S8's unknown TCP. Hidden runs may deal prefixes afresh
  (practice egg 22 gives Spotify a new prefix every run), so run17 puts
  Login's peer on 10.37.140.0/24 and stops it at 18 s: only the
  fallback can find it.
- **The late stop.** run08 stops Login's peer at 30 s, which leaves under
  10 silent seconds before the log ends (the last TRAFFIC second is
  about 38-39). It is kept as a positive on purpose: it marks where the
  edge is, and a miss there says how late a stop the detector can call.
  The first-pass detector misses it at all three loads (see Measured).

## What the simulator can't reproduce

- **Login's peer's packets read seq 0 in run 1** (class 0x81 at S8, every
  packet, all 18 s), and are never acked. Here they are a plant, which the
  harness renumbers 0, 1, 2 ... in the program's copy, so they log as
  plain TCP (class 1). Don't key a detector on seq 0.
- Run 1's load is unknown. Plants scale with the load: the observed flood
  is 2,000 pkt/s at 1.0, 2,500 at 1.25 and 3,000 at 1.5.

## Sync: a late starter, not egg 32

Sync's first packet comes at 19 s and its first burst (46 x 1000 B) at
20 s, then one every 4 s. The simplest fit is an on/off customer whose
first burst is offset (`start_ms` of the amazon preset). A Pause from ~1 s
to ~19 s on an on/off sender would look the same, so the shape alone can't
rule the Pause mechanism out. What does: run 1's untracked Sync
(10.45.163, at S1) does the same thing, and two instances of one customer
behaving alike is that customer's habit, not a planted egg. And it is the
opposite of egg 32: a customer that starts late, not one that stops. So
we treat it as background, not as a separate "late starter" egg.
It is in every world here, including the negative (run02), which
therefore already covers "Sync's late start alone"; run16 adds the same
shape on Login's peer at S8.

## The worlds

| World | Egg 31 | Egg 32 | What and why |
|---|---|---|---|
"""

README_MEASURED = """
## Measured

`practice-check` with the traffic claim build (`logger-traffic`) and the
first-pass detectors (det/egg32-login-stops e6e1d84), all 17 worlds at
1.0, 1.25 and 1.5. Each egg: 48 of 51. Every miss is one world at all
three loads:

- **Egg 31 misses run05**, the flood at half the rate (1000 pkt/s of
  64 B). It finds run01, run03 and run04 (2000 pkt/s) and stays quiet on
  every near miss, run10 (the same flood at S8) included.
- **Egg 32 misses run08**, the stop at 30 s: the late-stop edge. It finds
  run01, run06, run07 and **run17 (fresh prefix, through the S8 unknown
  fallback)**, and stays quiet on every near miss. run10's UDP flood from
  Login's peer at S8 does not trip it (it counts TCP only).
"""


if __name__ == "__main__":
    main()
