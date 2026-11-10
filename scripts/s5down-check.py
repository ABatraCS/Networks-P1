#!/usr/bin/env python3
"""Score an "S5 goes down" detector on the worlds in worlds/s5down.

    scripts/s5down-check.py --switch switch.wasm --detect detect.wasm \
        [--loads 0.5,1,1.5,2,2.5] [--only 'short-*'] [--keep DIR] [--jobs N]

Every world of worlds/s5down/answers.toml runs at every load: the switch
program writes its team log, the detector reads it, and the answer is right
when it is `true` exactly on the worlds whose answer is true (S5 down, all
its links together, for long enough). Prints one row per world with the
answer at each load, then the totals per category (positive, negative,
short, wrong-switch, partial).

--keep DIR keeps each run's team log (and its full event log, ~70 MB a
run) as DIR/<world>-<load>.team / .simlog. Without it they are deleted.

Exit 0 when every answer is right, 1 when one is wrong, 2 when a program
does not load.
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import fnmatch
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORLDS = ROOT / "worlds/s5down"
SIM = ROOT / "target/release/competitive_net_sim"
CATEGORIES = ["positive", "negative", "short", "wrong-switch", "partial"]


def read_toml(text: str) -> dict:
    """The small part of TOML answers.toml uses: `key = value` lines and
    `[[name]]` tables."""
    out: dict = {}
    table = out
    for raw in text.splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        m = re.fullmatch(r"\[\[(\w+)\]\]", line)
        if m:
            table = {}
            out.setdefault(m.group(1), []).append(table)
            continue
        key, value = (x.strip() for x in line.split("=", 1))
        table[key] = json.loads(value)
    return out


def run(cmd: list) -> subprocess.CompletedProcess:
    return subprocess.run([str(c) for c in cmd], cwd=ROOT, capture_output=True, text=True)


def loads(switch: Path, detect: Path, world: Path, work: Path) -> str | None:
    """Why a program does not load, or None."""
    v = run([SIM, "run-world", world, "--program", switch, "--until-ms", 1])
    if v.returncode != 0:
        return "the switch program does not load:\n" + (v.stderr or v.stdout).strip()[-600:]
    empty = work / "empty.team"
    empty.write_bytes(b"")
    a = run([SIM, "detect", detect, empty]).stdout.strip()
    if a.startswith("failed:"):
        return "the detector does not load: " + a.removeprefix("failed: ")
    return None


def answer(switch: Path, detect: Path, w: dict, load: float, work: Path, keep: Path | None, worlds: Path) -> dict:
    stem = Path(w["file"]).stem
    out_dir = keep or work
    team = out_dir / f"{stem}-{load}.team"
    cmd = [SIM, "run-world", worlds / w["file"], "--load-scale", load, "--program", switch, "--team-log", team]
    if keep:
        cmd += ["--log", out_dir / f"{stem}-{load}.simlog"]
    t0 = time.monotonic()
    sim = run(cmd)
    secs = time.monotonic() - t0
    meant = "true" if w["answer"] else "false"
    res = {"world": stem, "category": w["category"], "load": load, "meant": meant, "secs": secs}
    if sim.returncode != 0 or not team.exists():
        res.update(answer="no run", right=False, err=(sim.stderr or sim.stdout).strip()[-300:])
        return res
    a = run([SIM, "detect", detect, team]).stdout.strip()
    res.update(answer=a, right=a == meant)
    if not keep:
        team.unlink()
    return res


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--switch", type=Path, required=True, help="the switch.wasm that writes the team log")
    ap.add_argument("--detect", type=Path, required=True, help="the detect.wasm to score")
    ap.add_argument("--loads", default="0.5,1,1.5,2,2.5", help="comma-separated load scales (default 0.5,1,1.5,2,2.5)")
    ap.add_argument("--only", help="glob on the world's file name or stem, e.g. 'short-*'")
    ap.add_argument("--keep", type=Path, help="keep team logs and simlogs in this directory")
    ap.add_argument("--jobs", type=int, default=os.cpu_count(), help="runs at once (default: CPU count)")
    ap.add_argument("--worlds", type=Path, default=WORLDS, help="the worlds (default worlds/s5down)")
    args = ap.parse_args()

    if not SIM.exists():
        sys.exit(f"{SIM}: build the simulator first (make sim)")
    worlds = args.worlds.resolve()
    table = read_toml((worlds / "answers.toml").read_text())["world"]
    if args.only:
        table = [w for w in table if fnmatch.fnmatch(w["file"], args.only) or fnmatch.fnmatch(Path(w["file"]).stem, args.only)]
    if not table:
        sys.exit(f"no world matches {args.only!r}")
    load_list = [float(x) for x in args.loads.split(",") if x.strip()]
    switch, detect = args.switch.resolve(), args.detect.resolve()
    keep = args.keep.resolve() if args.keep else None
    if keep:
        keep.mkdir(parents=True, exist_ok=True)

    work = Path(tempfile.mkdtemp(prefix="s5down-check-"))
    why = loads(switch, detect, worlds / table[0]["file"], work)
    if why:
        print(f"INVALID  {why}")
        return 2

    jobs = [(w, l) for w in table for l in load_list]
    t0 = time.monotonic()
    # Each job is its own simulator process; threads only wait on them.
    with cf.ThreadPoolExecutor(args.jobs) as pool:
        got = list(pool.map(lambda j: answer(switch, detect, j[0], j[1], work, keep, worlds), jobs))
    wall = time.monotonic() - t0

    by = {(g["world"], g["load"]): g for g in got}
    said = {"true": "T", "false": "F", "no run": "none"}
    name_w = max(len(Path(w["file"]).stem) for w in table)
    print(f"s5down-check  {switch.name} + {detect.name}  on {len(table)} worlds x {len(load_list)} loads")
    print()
    print(f"  {'world':<{name_w}}  {'category':<12} want  " + "  ".join(f"{l:>5g}" for l in load_list))
    for w in table:
        stem = Path(w["file"]).stem
        cells = []
        for l in load_list:
            g = by[(stem, l)]
            cells.append(f"{said.get(g['answer'], '?'):>3} " + ("✓" if g["right"] else "✗"))
        print(f"  {stem:<{name_w}}  {w['category']:<12} {'T' if w['answer'] else 'F':<4}  " + "  ".join(cells))
    errs = [g for g in got if g["answer"] == "no run"]
    for g in errs:
        print(f"\n  no run: {g['world']} at {g['load']}: {g.get('err', '')}")

    print("\n  category      right")
    cats = [c for c in CATEGORIES if any(g["category"] == c for g in got)]
    cats += sorted({g["category"] for g in got} - set(cats))
    for c in cats:
        mine = [g for g in got if g["category"] == c]
        print(f"  {c:<12}  {sum(g['right'] for g in mine):>3} / {len(mine)}")
    right = sum(g["right"] for g in got)
    secs = [g["secs"] for g in got]
    print(f"  {'total':<12}  {right:>3} / {len(got)}")
    print(f"\n{len(got)} runs in {wall:.0f} s wall ({sum(secs) / len(secs):.1f} s a run, {args.jobs} at once)."
          + (f"  Logs kept in {keep}." if keep else ""))
    return 0 if right == len(got) else 1


if __name__ == "__main__":
    sys.exit(main())
