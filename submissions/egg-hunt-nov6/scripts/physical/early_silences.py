"""Print the "link silence" rows before a cut-off, in printout order.

    python3 -I early_silences.py <cutoff ms> <label>=<printout> [...]

Exits non-zero if a printout has no "link silence" section.
"""
import re
import sys

TITLE = "== link silence"
ROW = re.compile(r"^\s+(\d+) ms\s+(S\d+ port \d+ \(toward S\d+\))\s+(SILENT|heard again)\s*$")


def silences(path):
    lines = open(path, encoding="utf-8").read().split("\n")
    start = next((i for i, line in enumerate(lines) if line.startswith(TITLE)), None)
    if start is None:
        sys.exit(f"{path}: no '{TITLE}' section")
    section = []
    for line in lines[start + 1:]:
        if line.startswith("=="):
            break
        section.append(line)
    return [(int(m.group(1)), m.group(2), m.group(3)) for m in map(ROW.match, section) if m]


def main(cutoff_ms, pairs):
    for label, path in (pair.split("=", 1) for pair in pairs):
        print(f"## {label}")
        for at_ms, port, state in silences(path):
            if at_ms < cutoff_ms:
                print(f"{at_ms:6d} ms  {port:24s} {state}")


if __name__ == "__main__":
    if len(sys.argv) < 3 or any("=" not in arg for arg in sys.argv[2:]):
        sys.exit(__doc__)
    main(int(sys.argv[1]), sys.argv[2:])
