"""Print second-0 cells of the "packets with no sequence number" table.

    python3 -I seq0_cells.py <printout> <column prefix> [<column prefix> ...]

Each printout row is "pkts (mean B/pkt)" in 14-character columns after the
"  sec" gutter. Prints the printout line of each matching cell so the
evidence can be linked. Exits non-zero if the section or a prefix is missing.
"""
import sys

WIDTH = 14
TITLE = "== packets with no sequence number"


def section_tables(lines):
    """Yield (header line index, row-0 line index) for each sub-table."""
    in_section = False
    for index, line in enumerate(lines):
        if line.startswith("== "):
            in_section = line.startswith(TITLE)
        elif in_section and line.startswith("  sec"):
            yield index, index + 1


def cells(header, row):
    names = [header[k:k + WIDTH].strip() for k in range(5, len(header), WIDTH)]
    values = [row[k:k + WIDTH].strip() for k in range(5, len(row), WIDTH)]
    return zip(names, values)


def main(path, prefixes):
    lines = open(path, encoding="utf-8").read().split("\n")
    tables = list(section_tables(lines))
    if not tables:
        sys.exit(f"{path}: no '{TITLE}' section")
    found = {
        prefix: [(row + 1, name, value)
                 for head, row in tables
                 for name, value in cells(lines[head], lines[row])
                 if name.startswith(prefix)]
        for prefix in prefixes
    }
    missing = [prefix for prefix, hits in found.items() if not hits]
    if missing:
        sys.exit(f"{path}: no column starting with {missing}")
    for hits in found.values():
        for line_number, name, value in hits:
            print(f"{path}:{line_number}  {name:14s} sec 0 = {value}")


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2:])
