"""Per app port: packets/s between successive cumulative snapshots (ingress from host, or offered to host), and repeat counts per interval."""
import json
import sys
from collections import defaultdict
from pathlib import Path

from run3_load import owner

rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
direction = sys.argv[2] if len(sys.argv) > 2 else "ingress"

names = defaultdict(set)
for row in rows:
    if row["kind"] == "source_port":
        names[(row["switch"], row["port"])].add(owner(row["src"]))


def series(kind, value_field, filter_fn):
    """Return {(switch, port): [(cutoff_s, value)]} with duplicate cutoffs collapsed to the latest value."""
    points = defaultdict(dict)
    for row in rows:
        if row["kind"] == kind and filter_fn(row) and row["port"] >= 100:
            points[(row["switch"], row["port"])][row["cutoff_ns"]] = row[value_field]
    return {key: sorted((ns / 1e9, value) for ns, value in by_cut.items()) for key, by_cut in points.items()}


def rates(points):
    return [(t1, (v1 - v0) / (t1 - t0)) for (t0, v0), (t1, v1) in zip(points, points[1:]) if t1 > t0]


if direction == "repeats":
    for key, points in sorted(series("repeat_cumulative", "equal", lambda row: True).items()):
        below = dict(series("repeat_cumulative", "below", lambda row: True)[key])
        if points[-1][1] or below[points[-1][0]]:
            cells = " ".join(f"{t:.0f}:{v}/{below[t]}" for t, v in points)
            print(f"S{key[0]} p{key[1]} {', '.join(sorted(names[key]))}\n   cumulative equal/below at cutoff s: {cells}")
    sys.exit()

basic = series("basic", "packets", lambda row: row["direction"] == direction)
for key, points in sorted(basic.items()):
    interval = rates(points)
    cells = " ".join(f"{rate:6.0f}" for _, rate in interval)
    print(f"S{key[0]:<2} p{key[1]} {', '.join(sorted(names[key]))[:28]:28} {cells}")
print("interval ends (s):", " ".join(f"{t:6.1f}" for t, _ in rates(next(iter(basic.values())))))
