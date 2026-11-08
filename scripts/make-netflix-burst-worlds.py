#!/usr/bin/env python3
# Build worlds/netflix-burst/: test worlds for the "repeated 1-4 s TCP
# bursts" rule of examples/netflix_burst (egg 37): some source's TCP data
# into S3's host ports is on 1-4 s, off 1-4 s, three bursts in a row.
#
#   scripts/make-netflix-burst-worlds.py   # writes worlds/netflix-burst/
#
# It writes run*.toml, answers.toml and README.md. Labels are the copied
# rule's, authored here, not the hidden grader's.
#
# Every world is worlds/truth-like/run1.toml with its Netflix live row
# (S3, 1.872 Mbit/s of 1000 B TCP, 2 s on / 2 s off from 0 s, as truth
# runs show: submissions/egg-hunt-nov6/CANDIDATES.md #5) edited. On worlds
# move what a hidden run may re-deal (start, rate, address, size) or
# stress the path; near misses keep the burst but break one part of the
# rule (timing, count, transport, switch, direction), or keep the sender
# steady and make the path bursty.
import importlib.util
import re
from pathlib import Path

spec = importlib.util.spec_from_file_location("trace", Path(__file__).with_name("make-traceroute-worlds.py"))
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)

OUT = t.ROOT / "worlds/netflix-burst"
TRUTH_LIKE = t.ROOT / "worlds/truth-like/run1.toml"
EGG = 37
LIVE = dict(prefix='"10.17.72.128/25"', hosts="[72]", name='"Netflix live"', preset='"amazon"',
            rate_mbps=1.872, on_ms=2000, off_ms=2000, start_ms=0, peer=137)
STEADY = dict(preset='"netflix"', on_ms=None, off_ms=None, start_ms=None)
TRUTH_DROPBOX = 'name = "Dropbox"\npreset = "amazon"\nrate_mbps = 1.76\non_ms = 2000\noff_ms = 4000\n'
S3_LINKS = ((2, 3), (3, 4), (3, 8))
TALKER, TALKER_PEER = 160, 161


def block(fields):
    return "".join(f"{k} = {v}\n" for k, v in fields.items() if v is not None)


def live(**changes):
    """Netflix live's row with `changes` (None drops a field)."""
    return lambda text: text.replace(block(LIVE), block({**LIVE, **changes}), 1)


def dropbox_2_2(text):
    return text.replace(TRUTH_DROPBOX, TRUTH_DROPBOX.replace("off_ms = 4000", "off_ms = 2000"), 1)


def both(*edits):
    def edit(text):
        for e in edits:
            text = e(text)
        return text
    return edit


def strip_plants(text):
    return text[:text.index("[[plant]]")]


def talker(proto="tcp"):
    """A 2/2 sender at S8 whose receiver is at S3: only acks enter S3's host ports."""
    return (t.app(TALKER, 8, "10.160.0.0/24", 9, "Talker", preset='"amazon"', proto=f'"{proto}"',
                  rate_mbps=1.872, on_ms=2000, off_ms=2000, start_ms=0, peer=TALKER_PEER)
            + t.app(TALKER_PEER, 3, "10.161.0.0/24", 9, "Talker's peer"))


def squeeze(mbps=3):
    return "".join(t.plant("link_capacity", a=a, b=b, steps=f"[[0, {mbps}]]") for a, b in S3_LINKS)


OUTAGES = t.plant("fail", a=3, b=8, at_ms=10000, for_ms=5000) + t.plant("fail", a=2, b=3, at_ms=22000, for_ms=5000)
# Every S3 uplink down 2 s of every 4 s, 4-36 s: the path is bursty, the sender is not.
FLAPS = "".join(t.plant("fail", a=a, b=b, at_ms=at, for_ms=2000)
                for at in range(4000, 36000, 4000) for a, b in S3_LINKS)

# (file, on, description, apps, plants, edit)
WORLDS = [
    ("run01.toml", True, "truth-like as it is: Netflix live 2 s on / 2 s off from 0 s", "", "", None),
    ("run02.toml", True, "the bursts start at 1.35 s, off the 100 ms grid", "", "", live(start_ms=1350)),
    ("run03.toml", True, "the bursts start at 21.1 s, the latest practice moment", "", "", live(start_ms=21100)),
    ("run04.toml", True, "the bursts start at 26.5 s: three whole bursts before 39 s", "", "", live(start_ms=26500)),
    ("run05.toml", True, "Netflix live at 0.3x rate (0.562 Mbit/s)", "", "", live(rate_mbps=0.562)),
    ("run06.toml", True, "Netflix live at 0.6x rate (1.123 Mbit/s)", "", "", live(rate_mbps=1.123)),
    ("run07.toml", True, "Netflix live at 1.4x rate (2.621 Mbit/s)", "", "", live(rate_mbps=2.621)),
    ("run08.toml", True, "Netflix live re-addressed to 10.88.3.77", "", "",
     live(prefix='"10.88.3.0/24"', hosts="[77]")),
    ("run09.toml", True, "Netflix live sends 500 B packets", "", "", live(size_bytes=500)),
    ("run10.toml", True, "Netflix live under AIMD", "", "", live(law='"aimd"')),
    ("run11.toml", True, "S3's uplinks 2-3, 3-4 and 3-8 squeezed to 3 Mbit/s", "", squeeze(), None),
    ("run12.toml", True, "3-8 down 10-15 s and 2-3 down 22-27 s", "", OUTAGES, None),
    ("run13.toml", True, "Netflix live sends from two hosts in turn", "", "", live(hosts="[72, 73]")),
    ("run14.toml", True, "every plant removed", "", "", strip_plants),
    ("run15.toml", False, "negative: Netflix live steady at its mean rate (0.936 Mbit/s)", "", "",
     live(rate_mbps=0.936, **STEADY)),
    ("run16.toml", False, "negative: Netflix live steady at 1.872 Mbit/s", "", "", live(**STEADY)),
    ("run17.toml", False, "negative: Netflix live only receives", "", "",
     live(preset=None, rate_mbps=None, on_ms=None, off_ms=None, start_ms=None, peer=None)),
    ("run18.toml", False, "near miss: 8 s on / 8 s off", "", "", live(on_ms=8000, off_ms=8000)),
    ("run19.toml", True, "2 s on / 4 s off (Dropbox's timing)", "", "", live(off_ms=4000)),
    ("run20.toml", True, "1 s on / 3 s off (Sync's timing): the shortest burst", "", "",
     live(on_ms=1000, off_ms=3000)),
    ("run21.toml", True, "4 s on / 4 s off: the longest burst and gap", "", "", live(on_ms=4000, off_ms=4000)),
    ("run22.toml", False, "near miss: the bursts start at 31.5 s, two whole bursts before 39 s", "", "",
     live(start_ms=31500)),
    ("run23.toml", False, "near miss: the 2/2 bursts over UDP", "", "", live(proto='"udp"')),
    ("run24.toml", False, "near miss: Dropbox at S11 bursts 2/2; Netflix live steady", "", "",
     both(dropbox_2_2, live(**STEADY))),
    ("run25.toml", False, "near miss: a 2/2 TCP sender at S8 whose receiver is at S3; Netflix live steady",
     talker(), "", live(**STEADY)),
    ("run26.toml", False, "near miss: every S3 uplink down 2 s of every 4 s; Netflix live steady", "", FLAPS,
     live(**STEADY)),
    ("run27.toml", False, "near miss: every S3 uplink down 2 s of every 4 s; Netflix live steady under AIMD",
     "", FLAPS, live(law='"aimd"', **STEADY)),
    ("run28.toml", False, "near miss: 0.5 s on / 0.5 s off, bursts and gaps too short", "", "",
     live(on_ms=500, off_ms=500)),
    ("run29.toml", False, "near miss: 5 s on / 2 s off, bursts too long", "", "", live(on_ms=5000)),
    ("run30.toml", False, "near miss: 2 s on / 5 s off, gaps too long", "", "", live(off_ms=5000)),
    ("run31.toml", True, "2 s on / 1 s off: the shortest gap", "", "", live(off_ms=1000)),
]


def truth_like(seed, name, title, apps, edit):
    source = TRUTH_LIKE.read_text()
    assert block(LIVE) in source and TRUTH_DROPBOX in source, "truth-like Netflix live or Dropbox row changed"
    text = (edit or (lambda x: x))(source)
    assert edit is None or text != source, f"{name}: the edit changed nothing"
    text = re.sub(r"^log_cap_bytes = \d+$", "log_cap_bytes = 24576", text, flags=re.M)
    text = re.sub(r'^name = ".*"$', f'name = "{name}"', text, count=1, flags=re.M)
    text = re.sub(r"^seed = \d+$", f"seed = {seed}", text, count=1, flags=re.M)
    assert "[workload]" in text, "truth-like world has no [workload] table"
    text = text.replace("[workload]", apps + "[workload]", 1)
    return (f"# {title}\n# Generated by scripts/make-netflix-burst-worlds.py from worlds/truth-like/run1.toml:\n"
            "# do not edit. Team log cap 24576 B, as in a claim.\n" + text.rstrip() + "\n\n\n")


MEASURED = """## Measured (claim build, every run audited against the full trace)

- Every on world: Netflix live's longest chain is 9 bursts or more (12
  at 2 s on / 1 s off, run31), except 6 at 2 s on / 4 s off (run19), 4
  at 4 s on / 4 s off (run21) and when the bursts start at 21.1 s
  (run03), and 3 when they start at 26.5 s (run04, the limit). The rule
  needs 3.
- Every off world: no S3 source chains more than 2 bursts (run22, two
  bursts by design), then 1 (run30, 2 s on / 5 s off). Every other
  source chains 0, including 0.5 s on / 0.5 s off (run28) and 5 s on /
  2 s off (run29).
- Squeezes, outages, flaps and removed plants leave an open-loop sender's
  ingress at S3 unchanged. Under AIMD with every S3 uplink down 2 s in 4
  (run27), the steady sender still chains 0.
- Largest team log: 1,578 B (run13, two hosts; cap 24,576 B)."""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a customer that sends TCP in repeated 1-4 s bursts (egg 37):\n"
               "# each world at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-netflix-burst-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "Repeated TCP bursts (Netflix live)"\ncategory = "Customer"\n\n')
    readme = ["# Netflix burst test worlds (egg 37)", "",
              "Generated by `scripts/make-netflix-burst-worlds.py` from `worlds/truth-like/run1.toml`.",
              "Labels are the copied rule's, authored locally, not the hidden grader's.",
              "Each world runs at loads 1.0, 1.25 and 1.5.", "",
              "| World | Egg | What |", "|---|---|---|"]
    n = 0
    for i, (fname, on, desc, apps, plants, edit) in enumerate(WORLDS, 1):
        title = f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}."
        (OUT / fname).write_text(truth_like(3700 + i, f"a3-netflix-burst-r{i:02}", title, apps, edit) + plants)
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
