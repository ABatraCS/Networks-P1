"""Read the per-customer, class and second table out of a team-log printout.

The printout is what `examples/our_logger/target/release/print team.log
--names customers.txt --detail` writes (see regen.sh). Both truth runs'
printouts share this table's shape:

    == per customer, class and second: pkts / kbit/s / B per pkt ==
      <customer name>
        sec    <class> in    <class> out ...
          0    pkts / kbit / Bpp     .   ...

`table(path)` returns a list of (customer, {class: {sec: (pkts, kbit, bpp)}}),
in printout order (names repeat: two Zooms, two Syncs, ...).
"""
import re
import sys

CELL = re.compile(r"(\d+) / (\d+) / (\d+)")


def sections(path):
    """{section title: [lines]} for every '== title ==' block."""
    out, cur = {}, None
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("== "):
            cur = line.strip("= ").strip()
            out.setdefault(cur, [])
            continue
        if cur is not None:
            out[cur].append(line)
    return out


def find(secs, prefix):
    for k, v in secs.items():
        if k.startswith(prefix):
            return v
    raise KeyError(prefix)


def table(path):
    lines = find(sections(path), "per customer, class and second")
    custs = []
    cols = None
    for line in lines:
        if not line.strip() or line.startswith("   ") and not line.startswith("    "):
            # a note line (3 spaces) or blank
            if line.startswith("   in =") or not line.strip():
                continue
        if line.startswith("  ") and not line.startswith("   "):
            custs.append((line.strip(), {}))
            cols = None
            continue
        s = line.strip()
        if s.startswith("sec"):
            # column titles are separated by 2+ spaces
            cols = re.split(r"\s{2,}", s)[1:]
            for c in cols:
                custs[-1][1].setdefault(c, {})
            continue
        if cols is None or not s or not s[0].isdigit():
            continue
        sec = int(s.split()[0])
        rest = s[len(s.split()[0]):]
        # cells: either 'a / b / c' or '.'
        cells = re.findall(r"\d+ / \d+ / \d+|\.", rest)
        for c, cell in zip(cols, cells):
            if cell == ".":
                continue
            p, k, b = map(int, CELL.match(cell).groups())
            custs[-1][1][c][sec] = (p, k, b)
    return custs


if __name__ == "__main__":
    for name, classes in table(sys.argv[1]):
        tot = {c: sum(v[0] for v in d.values()) for c, d in classes.items()}
        print(f"{name:24s} " + "  ".join(f"{c}={n}" for c, n in tot.items()))
