# Parses a4-notes/round-decisions.md into per-round tables and notes.
# Cells split on "|" only outside backticks and markdown links.
import re
from dataclasses import dataclass

ROUND_HEADING = re.compile(r"^## Round (\d+)\b")
ID_OR_RANGE = re.compile(r"#(\d+)(?:\s*[–-]\s*#(\d+))?")


@dataclass(frozen=True)
class Table:
    heading: str
    columns: list[str]
    rows: list[dict[str, str]]


@dataclass(frozen=True)
class RoundLog:
    round: int
    title: str
    tables: list[Table]
    notes: list[str]  # bullet lines outside tables


def split_cells(line: str) -> list[str]:
    cells, current = [], []
    in_code, link_depth = False, 0
    for index, char in enumerate(line):
        if char == "`":
            in_code = not in_code
        elif not in_code and char == "[":
            link_depth += 1
        elif not in_code and char == "]" and link_depth:
            link_depth -= 1
        elif not in_code and char == "(" and line[index - 1 : index] == "]":
            link_depth += 1
        elif not in_code and char == ")" and link_depth:
            link_depth -= 1
        if char == "|" and not in_code and not link_depth:
            cells.append("".join(current).strip())
            current = []
        else:
            current.append(char)
    cells.append("".join(current).strip())
    return cells[1:-1] if line.strip().endswith("|") else cells[1:]


def build_table(heading: str, numbered_lines: list[tuple[int, str]]) -> Table:
    first_number = numbered_lines[0][0]
    if len(numbered_lines) < 2:
        raise ValueError(f"line {first_number}: table has no separator row")
    columns = split_cells(numbered_lines[0][1])
    rows = []
    for number, line in numbered_lines[2:]:
        cells = split_cells(line)
        if len(cells) != len(columns):
            raise ValueError(f"line {number}: {len(cells)} cells, header has {len(columns)}")
        rows.append(dict(zip(columns, cells)))
    return Table(heading, columns, rows)


def parse(text: str) -> dict[int, RoundLog]:
    rounds: dict[int, RoundLog] = {}
    current: RoundLog | None = None
    heading = ""
    table_lines: list[tuple[int, str]] = []
    open_note: list[str] | None = None

    def close_table():
        nonlocal table_lines
        if table_lines and current is not None:
            current.tables.append(build_table(heading, table_lines))
        table_lines = []

    def close_note():
        nonlocal open_note
        if open_note is not None and current is not None:
            current.notes.append(" ".join(open_note))
        open_note = None

    for number, line in enumerate(text.splitlines(), start=1):
        round_match = ROUND_HEADING.match(line)
        if line.startswith("|"):
            close_note()
            table_lines.append((number, line))
            continue
        close_table()
        if round_match:
            close_note()
            current = RoundLog(int(round_match.group(1)), line[3:].strip(), [], [])
            if current.round in rounds:
                raise ValueError(f"line {number}: duplicate Round {current.round}")
            rounds[current.round] = current
            heading = ""
        elif line.startswith("### "):
            close_note()
            heading = line[4:].strip()
        elif line.startswith("- "):
            close_note()
            open_note = [line[2:].strip()]
        elif open_note is not None and line.startswith((" ", "\t")) and line.strip():
            open_note.append(line.strip())
        else:
            close_note()
    close_table()
    close_note()
    return rounds


def agreement_ids(cell: str) -> list[int]:
    ids: list[int] = []
    for match in ID_OR_RANGE.finditer(cell):
        first = int(match.group(1))
        last = int(match.group(2)) if match.group(2) else first
        if last < first:
            raise ValueError(f"reversed id range {match.group(0)!r} in {cell!r}")
        ids.extend(range(first, last + 1))
    return ids
