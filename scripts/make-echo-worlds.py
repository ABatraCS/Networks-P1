#!/usr/bin/env python3
# Build worlds/echo/: test worlds for the "every data packet sent twice"
# rule of examples/echo (local egg 35): some host port's runs of repeated
# (seq, size) data packets, split by any ack heading back out that port,
# are nearly all even, interval after interval.
#
#   scripts/make-echo-worlds.py   # writes worlds/echo/
#
# It writes run*.toml, answers.toml and README.md. Labels are the copied
# rule's, authored here, not the hidden grader's.
#
# Grid worlds are practice truth run C moved onto the hidden grid with run
# 1's background plants (scripts/make-traceroute-worlds.py, imported here),
# plus a Vault-like customer at S3 sending 500 B TCP to S7, as truth runs
# 1-2 show (submissions/egg-hunt-nov6/CANDIDATES.md #2). Truth-like worlds
# are worlds/truth-like/run1.toml with its Vault edited. The near misses
# are TCP flows whose retransmits repeat a seq: loss, outages, congestion,
# and the spurious-retransmit band (RTT between 1x and 1.5x the pacing
# interval, entered by a failover and restore) that sends s, s, s+1, s+1.
import importlib.util
import re
from pathlib import Path

spec = importlib.util.spec_from_file_location("trace", Path(__file__).with_name("make-traceroute-worlds.py"))
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)

OUT = t.ROOT / "worlds/echo"
TRUTH_LIKE = t.ROOT / "worlds/truth-like/run1.toml"
EGG = 35
VAULT, VAULT_PEER, OTHER, OTHER_PEER = 160, 161, 162, 163
TRUTH_VAULT = 'name = "Vault"\npreset = "netflix"\nrate_mbps = 0.42\n'
TRUTH_LEDGER = 'name = "Ledger"\npreset = "netflix"\nrate_mbps = 0.84\n'
# Vault's two shortest paths to S7 leave S3 on 2-3 and 3-8.
VAULT_LINKS = ((2, 3), (3, 8))


def vault(rate=0.21, echo=True):
    """Grid Vault: S3 host 9, 500 B TCP to S7 host 1."""
    s = t.app(VAULT, 3, "10.117.0.0/24", 9, "Vault", preset='"netflix"', rate_mbps=rate,
              size_bytes=500, peer=VAULT_PEER, **({"echo": "true"} if echo else {}))
    return s + t.app(VAULT_PEER, 7, "10.129.0.0/24", 1, "Vault's peer")


def other(switch, peer_switch, name, preset, rate, size, echo=True):
    s = t.app(OTHER, switch, "10.162.0.0/24", 9, name, preset=f'"{preset}"', rate_mbps=rate,
              size_bytes=size, peer=OTHER_PEER, **({"echo": "true"} if echo else {}))
    return s + t.app(OTHER_PEER, peer_switch, "10.163.0.0/24", 9, f"{name}'s peer")


def archive(rate):
    """A slow 1000 B TCP flow S12 -> S14, across the 25 ms link 13-14."""
    return other(12, 14, "Archive", "netflix", f"{rate:.3f}", 1000, echo=False)


def loss(pct, links=VAULT_LINKS):
    return "".join(t.plant("wire_loss", a=a, b=b, loss_pct=pct) for a, b in links)


def squeeze(mbps=3):
    return "".join(t.plant("link_capacity", a=a, b=b, steps=f"[[0, {mbps}]]") for a, b in VAULT_LINKS)


OUTAGES = t.plant("fail", a=3, b=8, at_ms=10000, for_ms=5000) + t.plant("fail", a=2, b=3, at_ms=22000, for_ms=5000)
DELAY = "".join(t.plant("link_delay", a=a, b=b, a_to_b_us=10000, b_to_a_us=10000) for a, b in VAULT_LINKS)


def failover(a, b):
    """The link fails at 8 s for 3 s and comes back."""
    return t.plant("fail", a=a, b=b, at_ms=8000, for_ms=3000)


def ECHO_TRUTH(text):
    """Truth runs 1-2's Vault: half the rate, every packet twice."""
    return text.replace(TRUTH_VAULT, 'name = "Vault"\npreset = "netflix"\nrate_mbps = 0.21\necho = true\n', 1)


def LEDGER_ECHO(text):
    return text.replace(TRUTH_LEDGER, TRUTH_LEDGER + "echo = true\n", 1)


# (file, on, description, kind, apps, plants, edit); kind "grid" or "truth".
# `edit` rewrites the truth-like text before apps and plants are added.
WORLDS = [
    ("run01.toml", True, "grid: Vault at S3 sends 0.21 Mbit/s of 500 B TCP to S7, every packet twice (as truth)",
     "grid", vault(), "", None),
    ("run02.toml", True, "grid: the echo on another customer and switch, 0.3 Mbit/s of 1000 B TCP S12 -> S14 across the 25 ms link",
     "grid", vault(0.42, echo=False) + other(12, 14, "Archive", "netflix", 0.3, 1000), "", None),
    ("run03.toml", True, "grid: the echo on UDP, a 0.18 Mbit/s game of 200 B at S5 -> S1",
     "grid", vault(0.42, echo=False) + other(5, 1, "Game", "fortnite", 0.18, 200), "", None),
    ("run04.toml", True, "grid: a slow echo, 0.06 Mbit/s (15 pairs/s at load 1)",
     "grid", vault(0.06), "", None),
    ("run05.toml", True, "grid: the echo with 30% wire loss both ways on 2-3 and 3-8; every retransmit is echoed too",
     "grid", vault(), loss(30), None),
    ("run06.toml", True, "grid: the echo with 10 ms more each way on 2-3 and 3-8",
     "grid", vault(), DELAY, None),
    ("run07.toml", True, "truth-like: Vault 0.21 Mbit/s with echo, as truth runs 1-2",
     "truth", "", "", ECHO_TRUTH),
    ("run08.toml", True, "truth-like: the echo with S3's uplinks 2-3 and 3-8 squeezed to 3 Mbit/s (queue drops, retransmits)",
     "truth", "", squeeze(), ECHO_TRUTH),
    ("run09.toml", True, "truth-like: the echo with 3-8 down 10-15 s and 2-3 down 22-27 s",
     "truth", "", OUTAGES, ECHO_TRUTH),
    ("run10.toml", True, "truth-like: the echo on Ledger (S9, 0.84 Mbit/s) and Vault plain",
     "truth", "", "", LEDGER_ECHO),
    ("run11.toml", False, "negative: grid with Vault plain at 0.42 Mbit/s",
     "grid", vault(0.42, echo=False), "", None),
    ("run12.toml", False, "near miss: grid, Vault plain with 30% wire loss both ways on 2-3 and 3-8",
     "grid", vault(0.42, echo=False), loss(30), None),
    ("run13.toml", False, "near miss: grid, Vault plain with 60% wire loss both ways on 2-3 and 3-8",
     "grid", vault(0.42, echo=False), loss(60), None),
    ("run14.toml", False, "near miss: grid, a slow plain Vault (0.06 Mbit/s) with 30% wire loss",
     "grid", vault(0.06, echo=False), loss(30), None),
    ("run15.toml", False, "negative: truth-like as it is (Vault plain at 0.42 Mbit/s)",
     "truth", "", "", None),
    ("run16.toml", False, "near miss: truth-like, Vault plain with S3's uplinks squeezed to 3 Mbit/s",
     "truth", "", squeeze(), None),
    ("run17.toml", False, "near miss: truth-like, Vault plain with 3-8 down 10-15 s and 2-3 down 22-27 s",
     "truth", "", OUTAGES, None),
    ("run18.toml", False, "near miss: truth-like, 30% wire loss on Dropbox's link 11-12 (on/off TCP)",
     "truth", "", loss(30, [(11, 12)]), None),
    ("run19.toml", False, "near miss: spurious-retransmit band, Archive 0.120 Mbit/s S12 -> S14, 13-14 down 8-11 s",
     "truth", archive(0.120), failover(13, 14), None),
    ("run20.toml", False, "near miss: spurious-retransmit band, Archive 0.150 Mbit/s, 13-14 down 8-11 s",
     "truth", archive(0.150), failover(13, 14), None),
    ("run21.toml", False, "near miss: spurious-retransmit band, Archive 0.180 Mbit/s, 13-14 down 8-11 s",
     "truth", archive(0.180), failover(13, 14), None),
]


def truth_like(seed, name, title, apps, edit):
    text = TRUTH_LIKE.read_text()
    assert TRUTH_VAULT in text and TRUTH_LEDGER in text, "truth-like Vault or Ledger row changed"
    text = (edit or (lambda x: x))(text)
    text = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", text, flags=re.M)
    text = re.sub(r'^name = ".*"$', f'name = "{name}"', text, count=1, flags=re.M)
    text = re.sub(r"^seed = \d+$", f"seed = {seed}", text, count=1, flags=re.M)
    assert "[workload]" in text, "truth-like world has no [workload] table"
    text = text.replace("[workload]", apps + "[workload]", 1)
    return (f"# {title}\n# Generated by scripts/make-echo-worlds.py from worlds/truth-like/run1.toml:\n"
            "# do not edit. Team log cap 24576 B, as in a claim.\n" + text.rstrip() + "\n\n\n")


MEASURED = """## Measured (claim build, every run audited against the full trace)

- Every on world: the echo port passes 9-10 of its 10 intervals; its
  worst judged interval has 3.4% of its runs odd (run09 at 1.25, the
  echo through two outages). The rule needs 3 intervals, at most 20% odd.
- Every off world: no port passes an interval. The lowest odd share in
  any judged interval is 0.596 (run14 at 1.5, a slow lossy plain flow),
  then 0.875 (run21 at 1.5, the spurious-retransmit band).
- Without the ack split, run19 at 1.5, run20 at 1.25 and run21 at 1.0
  pass 3-7 intervals and read true: the band sends s, s, s+1, s+1.
- Largest team log: 3,475 B (cap 24,576 B)."""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a customer that sends every data packet twice (local egg 35):\n"
               "# each world at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-echo-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "Every data packet sent twice (echo)"\ncategory = "Customer"\n\n')
    readme = ["# Echo test worlds (local egg 35)", "",
              "Generated by `scripts/make-echo-worlds.py`. Labels are the copied rule's,",
              "authored locally, not the hidden grader's. Each world runs at loads 1.0, 1.25 and 1.5.", "",
              "| World | Egg | What |", "|---|---|---|"]
    n = 0
    for i, (fname, on, desc, kind, apps, plants, edit) in enumerate(WORLDS, 1):
        title = f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}."
        if kind == "truth":
            world = truth_like(3500 + i, f"a3-echo-r{i:02}", title, apps, edit) + plants
        else:
            world = t.base(3500 + i, f"a3-echo-r{i:02}", title, apps)
            world = world.replace("make-traceroute-worlds.py", "make-echo-worlds.py", 1)
            world += t.BACKGROUND + plants
        (OUT / fname).write_text(world)
        readme.append(f"| [{fname}]({fname}) | {'on' if on else 'off'} | {desc} |")
        for load in t.LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    readme += ["", MEASURED]
    (OUT / "README.md").write_text("\n".join(readme) + "\n")
    print(f"wrote {len(WORLDS)} worlds, {n} runs to {OUT}")


if __name__ == "__main__":
    main()
