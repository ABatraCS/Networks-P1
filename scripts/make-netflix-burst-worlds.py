#!/usr/bin/env python3
# Build worlds/netflix-burst/: test worlds for the "repeated ~2 s TCP
# bursts" rule of examples/netflix_burst (egg 37): some source's TCP data
# into S3's host ports is on 1.5-2.5 s, off 1.5-2.5 s, seven bursts in a
# row, beside a steady Netflix-like source in its /24.
#
#   scripts/make-netflix-burst-worlds.py   # writes worlds/netflix-burst/
#
# It writes run*.toml, answers.toml and README.md. Labels are the rule's,
# authored here, not the hidden grader's. A near miss that C19 read YES
# names the hypothesis of examples/netflix_burst/PLAN.md it closes
# (`closes`), so scripts/netflix-burst-diff.py can check that C19's pair
# is wrong on exactly those runs.
#
# Every world is worlds/truth-like/run1.toml with its Netflix live row
# (S3, 1.872 Mbit/s of 1000 B TCP, 2 s on / 2 s off from 0 s, as truth
# runs show: submissions/egg-hunt-nov6/CANDIDATES.md #5) or its S3
# neighbours edited. On worlds move what a hidden run may re-deal (rate,
# address, host, size) or stress the path; near misses keep the burst but
# break one part of the rule (timing, count, transport, switch,
# direction, /24), or keep the sender steady and make the path bursty.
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
NETFLIX = dict(prefix='"10.17.72.0/25"', hosts="[115]", name='"Netflix"', preset='"netflix"',
               rate_mbps=2.616, size_bytes=988, peer=136)
VAULT = dict(prefix='"10.27.60.0/24"', hosts="[13]", name='"Vault"', preset='"netflix"',
             rate_mbps=0.42, size_bytes=500, peer=129)
STEADY = dict(preset='"netflix"', on_ms=None, off_ms=None, start_ms=None)
NETFLIX_LIVE_APP, NETFLIX_APP, NETFLIX_PEER, VAULT_PEER = 114, 113, 136, 129
TRUTH_DROPBOX = 'name = "Dropbox"\npreset = "amazon"\nrate_mbps = 1.76\non_ms = 2000\noff_ms = 4000\n'
S3_LINKS = ((2, 3), (3, 4), (3, 8))
TALKER, TALKER_PEER, VAULT_LIVE = 160, 161, 162


def block(fields):
    return "".join(f"{k} = {v}\n" for k, v in fields.items() if v is not None)


def row(fields):
    """Edits of the truth-like row `fields`: row(fields)(**changes), None drops a field."""
    return lambda **changes: lambda text: text.replace(block(fields), block({**fields, **changes}), 1)


live, netflix, vault = row(LIVE), row(NETFLIX), row(VAULT)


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


def vault_live(hosts="72"):
    """Netflix live's 2/2 sender in Vault's upper /25, as Netflix live is in Netflix's."""
    return t.app(VAULT_LIVE, 3, "10.27.60.128/25", hosts, "Vault live", preset='"amazon"',
                 rate_mbps=1.872, on_ms=2000, off_ms=2000, start_ms=0, peer=VAULT_PEER)


def paused_from(at_ms):
    """Netflix live stops for the rest of the run at `at_ms`."""
    return t.plant("pause", app=NETFLIX_LIVE_APP, at_ms=at_ms, for_ms=40000 - at_ms)


# Egg 1's channel (C14): small TCP packets from Netflix's own host, about 7.5 a second.
SIDE_CHANNEL = t.plant("side_flow", app=NETFLIX_APP, to=NETFLIX_PEER, rate_pps=8, size_bytes=400, proto='"tcp"')


def squeeze(mbps=3):
    return "".join(t.plant("link_capacity", a=a, b=b, steps=f"[[0, {mbps}]]") for a, b in S3_LINKS)


OUTAGES = t.plant("fail", a=3, b=8, at_ms=10000, for_ms=5000) + t.plant("fail", a=2, b=3, at_ms=22000, for_ms=5000)
# Every S3 uplink down 2 s of every 4 s, 4-36 s: the path is bursty, the sender is not.
FLAPS = "".join(t.plant("fail", a=a, b=b, at_ms=at, for_ms=2000)
                for at in range(4000, 36000, 4000) for a, b in S3_LINKS)

# (on, description, apps, plants, edit, the PLAN.md hypothesis a near miss closes)
WORLDS = [
    (True, "truth-like as it is: Netflix live 2 s on / 2 s off from 0 s", "", "", None, None),
    (True, "the bursts start at 1.35 s, off the 100 ms grid", "", "", live(start_ms=1350), None),
    (True, "the bursts start at 12.5 s: seven whole bursts before 39 s (the limit)", "", "",
     live(start_ms=12500), None),
    (True, "Netflix live at 0.3x rate (0.562 Mbit/s)", "", "", live(rate_mbps=0.562), None),
    (True, "Netflix live at 0.6x rate (1.123 Mbit/s)", "", "", live(rate_mbps=1.123), None),
    (True, "Netflix live at 1.4x rate (2.621 Mbit/s)", "", "", live(rate_mbps=2.621), None),
    (True, "Netflix and Netflix live re-addressed together to 10.88.3.0/24", "", "",
     both(netflix(prefix='"10.88.3.0/25"'), live(prefix='"10.88.3.128/25"')), None),
    (True, "Netflix live at another host, 10.17.72.228", "", "", live(hosts="[100]"), None),
    (True, "Netflix live sends 500 B packets", "", "", live(size_bytes=500), None),
    (True, "Netflix live under AIMD", "", "", live(law='"aimd"'), None),
    (True, "S3's uplinks 2-3, 3-4 and 3-8 squeezed to 3 Mbit/s", "", squeeze(), None, None),
    (True, "3-8 down 10-15 s and 2-3 down 22-27 s", "", OUTAGES, None, None),
    (True, "Netflix live sends from two hosts in turn", "", "", live(hosts="[72, 73]"), None),
    (True, "every plant removed", "", "", strip_plants, None),
    (True, "Netflix at 0.75x rate (1.962 Mbit/s)", "", "", netflix(rate_mbps=1.962), None),
    (True, "Netflix also sends 8 pkt/s of 400 B TCP, as egg 1's channel does", "", SIDE_CHANNEL, None, None),
    (False, "negative: Netflix live steady at its mean rate (0.936 Mbit/s)", "", "",
     live(rate_mbps=0.936, **STEADY), None),
    (False, "negative: Netflix live steady at 1.872 Mbit/s", "", "", live(**STEADY), None),
    (False, "negative: Netflix live only receives", "", "",
     live(preset=None, rate_mbps=None, on_ms=None, off_ms=None, start_ms=None, peer=None), None),
    (False, "near miss: 8 s on / 8 s off", "", "", live(on_ms=8000, off_ms=8000), None),
    (False, "near miss: 2 s on / 4 s off (Dropbox's timing)", "", "", live(off_ms=4000), None),
    (False, "near miss: 1 s on / 3 s off (Sync's timing)", "", "", live(on_ms=1000, off_ms=3000), None),
    (False, "near miss: 4 s on / 4 s off", "", "", live(on_ms=4000, off_ms=4000), None),
    (False, "near miss: the 2/2 bursts over UDP", "", "", live(proto='"udp"'), None),
    (False, "near miss: Dropbox at S11 bursts 2/2; Netflix live steady", "", "",
     both(dropbox_2_2, live(**STEADY)), None),
    (False, "near miss: a 2/2 TCP sender at S8 whose receiver is at S3; Netflix live steady",
     talker(), "", live(**STEADY), None),
    (False, "near miss: every S3 uplink down 2 s of every 4 s; Netflix live steady", "", FLAPS,
     live(**STEADY), None),
    (False, "near miss: every S3 uplink down 2 s of every 4 s; Netflix live steady under AIMD",
     "", FLAPS, live(law='"aimd"', **STEADY), None),
    (False, "near miss: the bursts start at 31.5 s, two whole bursts before 39 s", "", "",
     live(start_ms=31500), None),
    (False, "near miss: the bursts start at 26.5 s, three whole bursts (C19's minimum)", "", "",
     live(start_ms=26500), "H1"),
    (False, "near miss: the bursts start at 21.1 s, the latest practice moment: four whole bursts", "", "",
     live(start_ms=21100), "H1"),
    (False, "near miss: bursts from 0 s, stopped at 19 s: four whole bursts", "", paused_from(19000),
     None, "H1"),
    (False, "near miss: bursts from 0 s, stopped at 27 s: six whole bursts, the most that reads NO", "",
     paused_from(27000), None, "H1"),
    (False, "near miss: a 2/2 sender of 1000 B TCP at 10.27.60.200 in Vault's /24; Netflix live steady",
     vault_live(), "", both(vault(prefix='"10.27.60.0/25"'), live(**STEADY)), "H2"),
    (False, "near miss: Vault bursts 2/2; Netflix live steady", "", "",
     both(vault(preset='"amazon"', on_ms=2000, off_ms=2000, start_ms=0), live(**STEADY)), "H2"),
    (False, "near miss: two 2/2 senders of 1000 B TCP at 10.27.60.200-201, anchoring each other; "
     "Netflix live steady", vault_live("72, 73"), "", both(vault(prefix='"10.27.60.0/25"'), live(**STEADY)), "H2"),
]


def truth_like(seed, name, title, apps, edit):
    source = TRUTH_LIKE.read_text()
    rows = [block(LIVE), block(NETFLIX), block(VAULT), TRUTH_DROPBOX]
    assert all(r in source for r in rows), "truth-like Netflix live, Netflix, Vault or Dropbox row changed"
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

- Every on world: Netflix live's longest chain is 9 bursts, and 7 when
  the bursts start at 12.5 s (run03, the limit). The rule needs 7.
- The anchor: Netflix chains 0 and logs at least 9,682 packets with a
  mean of 974 B or more (run15, run16). It needs 390 and 750 B.
- Off worlds that burst for part of the run chain 2 (run29), 3 (run30),
  4 (run31, run32) and 6 (run33). Every other off-world S3 source
  chains 0, except 1 on run21.
- The H2 bursters (run34-run36) chain 9 but have no steady anchor: the
  only other source logged is Vault, with a 500 B mean.
- Largest team log: 2,391 B (run13, run36, three sources; cap 24,576 B)."""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    answers = ("# Test worlds for a customer that sends TCP in repeated ~2 s bursts (egg 37):\n"
               "# each world at loads 1.0, 1.25 and 1.5.\n"
               "# Generated by scripts/make-netflix-burst-worlds.py: do not edit.\n\n"
               f'[[egg]]\nn = {EGG}\nname = "Repeated TCP bursts (Netflix live)"\ncategory = "Customer"\n\n')
    readme = ["# Netflix burst test worlds (egg 37)", "",
              "Generated by `scripts/make-netflix-burst-worlds.py` from `worlds/truth-like/run1.toml`.",
              "Labels are the copied rule's, authored locally, not the hidden grader's.",
              "Each world runs at loads 1.0, 1.25 and 1.5.", "",
              "| World | Egg | What | Closes |", "|---|---|---|---|"]
    n = 0
    for i, (on, desc, apps, plants, edit, closes) in enumerate(WORLDS, 1):
        fname = f"run{i:02}.toml"
        title = f"Egg {EGG} test world {i:02} ({'on' if on else 'off'}): {desc}."
        (OUT / fname).write_text(truth_like(3700 + i, f"a3-netflix-burst-r{i:02}", title, apps, edit) + plants)
        readme.append(f"| [{fname}]({fname}) | {'on' if on else 'off'} | {desc} | {closes or ''} |")
        for load in t.LOADS:
            n += 1
            answers += (f"[[run]]\negg = {EGG}\nrun = {n}\non = {'true' if on else 'false'}\n"
                        f"load = {load}\nworld = \"{fname}\"\n"
                        + (f'closes = "{closes}"\n' if closes else "") + "\n")
    (OUT / "answers.toml").write_text(answers.rstrip() + "\n")
    readme += ["", MEASURED]
    (OUT / "README.md").write_text("\n".join(readme) + "\n")
    print(f"wrote {len(WORLDS)} worlds, {n} runs to {OUT}")


if __name__ == "__main__":
    main()
