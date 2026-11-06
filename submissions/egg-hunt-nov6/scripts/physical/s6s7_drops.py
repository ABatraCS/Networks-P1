"""Summarise S6->S7 customer drops per second from logger printouts.

    python3 -I s6s7_drops.py <label>=<printout> [<label>=<printout> ...]

Reads "packets refused at egress, every port and second". Seconds with no
drops have no row. "secs >= 60" is claim 11's per-second floor (MIN_DROPS
in its detector at b5da286). Exits non-zero if the section is missing.
"""
import re
import statistics
import sys

TITLE = "== packets refused at egress, every port and second"
ROW = re.compile(r"^\s+(\d+) s\s+S6\s+p\d+->S7\s+(\d+) / \d+\s*$")
C11_MIN_DROPS = 60


def per_second_drops(path):
    lines = open(path, encoding="utf-8").read().split("\n")
    start = next((i for i, line in enumerate(lines) if line.startswith(TITLE)), None)
    if start is None:
        sys.exit(f"{path}: no '{TITLE}' section")
    section = []
    for line in lines[start + 1:]:
        if line.startswith("=="):
            break
        section.append(line)
    return [int(match.group(2)) for match in map(ROW.match, section) if match]


def main(pairs):
    print(f"{'run':16s} {'secs':>4s} {'secs>=60':>8s} {'median/s':>8s} {'total':>6s}")
    for label, path in (pair.split("=", 1) for pair in pairs):
        drops = per_second_drops(path)
        median = statistics.median(drops) if drops else 0
        floor = sum(count >= C11_MIN_DROPS for count in drops)
        print(f"{label:16s} {len(drops):4d} {floor:8d} {median:8.0f} {sum(drops):6d}")


if __name__ == "__main__":
    if len(sys.argv) < 2 or any("=" not in arg for arg in sys.argv[1:]):
        sys.exit(__doc__)
    main(sys.argv[1:])
