#!/usr/bin/env python3
"""Compare a netflix_burst pair with C19's archived pair on worlds/netflix-burst.

    scripts/netflix-burst-diff.py --switch switch.wasm --detect detect.wasm

The new pair may answer differently from C19's
(runs/submit/claim-netflix-burst/) only on the near misses that
answers.toml tags `closes`. On those, C19 must say yes and the new pair
no, so each such world really reproduces the false YES it is meant to
close. Exit 0 when that holds, 1 when it does not, 2 when a pair cannot
be scored.
"""

import argparse
import importlib.util
import re
import subprocess
import sys
from pathlib import Path

spec = importlib.util.spec_from_file_location("check", Path(__file__).with_name("practice-check.py"))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

ROOT = Path(__file__).resolve().parent.parent
WORLDS = ROOT / "worlds/netflix-burst"
C19 = ROOT / "runs/submit/claim-netflix-burst"
EGG = 37
ROW = re.compile(r"^\s*(\d+)\s+\S+\s+(?:yes|no)\s+(\S+)\s+(?:ok|WRONG)$", re.M)


def said(table: str) -> dict[int, str]:
    """Each run's answer in a practice-check table."""
    return {int(run): answer for run, answer in ROW.findall(table)}


def problems(old: dict[int, str], new: dict[int, str], closes: dict[int, str]) -> list[str]:
    """Every run that breaks the rule above, as one line each."""
    def wrong(run):
        if run in closes:
            return (old.get(run), new.get(run)) != ("yes", "no")
        return run not in old or run not in new or old[run] != new[run]
    return [f"run {run}: C19 {old.get(run, 'missing')}, new {new.get(run, 'missing')}, "
            f"closes {closes.get(run, 'nothing')}"
            for run in sorted(set(old) | set(new) | set(closes)) if wrong(run)]


def score(switch: Path, detect: Path) -> dict[int, str]:
    out = subprocess.run([sys.executable, ROOT / "scripts/practice-check.py", "--worlds", WORLDS,
                          "--switch", switch, "--detect", detect, "--egg", str(EGG)],
                         capture_output=True, text=True)
    answers = said(out.stdout)
    if out.returncode == 2 or not answers:
        print(f"cannot score {switch} + {detect}:\n{out.stdout}{out.stderr}")
        sys.exit(2)
    return answers


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--switch", type=Path, required=True, help="the new switch.wasm")
    ap.add_argument("--detect", type=Path, required=True, help="the new detect.wasm")
    args = ap.parse_args()
    runs = check.read_toml((WORLDS / "answers.toml").read_text())["run"]
    closes = {r["run"]: r["closes"] for r in runs if "closes" in r}
    worlds = {r["run"]: r["world"] for r in runs}
    old, new = score(C19 / "switch.wasm", C19 / "detect.wasm"), score(args.switch, args.detect)
    if set(old) != set(worlds):
        print("C19's table does not cover every run in answers.toml")
        return 1
    found = problems(old, new, closes)
    for line in found:
        print(line)
    changed = sorted(run for run in new if old.get(run) != new[run])
    print(f"{len(changed)} of {len(new)} runs differ from C19 "
          f"({', '.join(sorted({worlds[run] for run in changed})) or 'none'}); "
          f"{len(closes)} runs are tagged closes")
    print("OK: the pair differs from C19 only where a tagged near miss closes a false YES" if not found
          else f"FAIL: {len(found)} runs break the comparison")
    return 0 if not found else 1


if __name__ == "__main__":
    sys.exit(main())
