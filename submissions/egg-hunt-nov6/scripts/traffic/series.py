"""Print per-second packet series for customers whose name matches argv[2].

Usage: python3 -I series.py <run.print.txt> <name-substring>
"""
import sys

sys.path.insert(0, sys.argv[0].rsplit("/", 1)[0])
from printout_local import table  # noqa: E402

for idx, (name, classes) in enumerate(table(sys.argv[1])):
    if sys.argv[2] not in name:
        continue
    for cls, d in classes.items():
        series = " ".join(f"{d[s][0] if s in d else '.':>4}" for s in range(39))
        sizes = sorted({v[2] for v in d.values()})
        print(f"[{idx}] {name:22s} {cls:8s} B={sizes}\n    {series}")
