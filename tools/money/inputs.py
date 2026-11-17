# Finds round downloads on disk and loads statements and meter readings.
import csv
import json
import re
from dataclasses import dataclass
from pathlib import Path

STATEMENT_NAME = re.compile(r"^statement-w(\d+)-r(\d+)\.json$")
MB_PER_BYTE = 8 / 1e6


@dataclass(frozen=True)
class RoundFiles:
    world: int
    round: int
    statement: Path
    readings: Path | None
    log: Path | None = None


@dataclass(frozen=True)
class Reading:
    src: int
    src_team: str
    dst: int
    dst_team: str
    epoch: int
    class_name: str
    mb: float
    on_time_mb: float
    late_mb: float
    lost_mb: float
    returned_mb: float


def find_rounds(roots: list[Path], log_roots: list[Path] = ()) -> list[RoundFiles]:
    """Rounds from statements under roots; a log is beside its statement or anywhere under log_roots."""
    found: dict[tuple[int, int], RoundFiles] = {}
    for root in roots:
        for statement in sorted(Path(root).rglob("statement-w*-r*.json")):
            match = STATEMENT_NAME.match(statement.name)
            if not match:
                continue
            world, round_number = int(match[1]), int(match[2])
            readings = statement.with_name(f"readings-w{world}-r{round_number}.csv")
            entry = RoundFiles(
                world, round_number, statement,
                readings if readings.exists() else None,
                _find_log(statement.parent, log_roots, f"log-w{world}-r{round_number}.log"),
            )
            earlier = found.get((world, round_number))
            if earlier:
                raise ValueError(
                    f"duplicate world {world} round {round_number}: "
                    f"{earlier.statement} and {statement}"
                )
            found[(world, round_number)] = entry
    return sorted(found.values(), key=lambda entry: (entry.round, entry.world))


def _find_log(beside: Path, log_roots: list[Path], name: str) -> Path | None:
    candidates = [beside / name] + [path for root in log_roots for path in sorted(Path(root).rglob(name))]
    return next((path for path in candidates if path.exists()), None)


def load_statement(path: Path) -> dict:
    try:
        return json.loads(Path(path).read_text())
    except (OSError, ValueError) as error:
        raise ValueError(f"cannot load statement {path}: {error!r}") from error


def load_readings(path: Path | None) -> list[Reading] | None:
    if path is None:
        return None
    try:
        with open(path, newline="") as handle:
            return [_reading_from_row(row) for row in csv.DictReader(handle)]
    except (OSError, KeyError, ValueError) as error:
        raise ValueError(f"cannot load readings {path}: {error!r}") from error


def _reading_from_row(row: dict[str, str]) -> Reading:
    def mb(column: str) -> float:
        return int(row[column]) * MB_PER_BYTE

    return Reading(
        src=int(row["from"]),
        src_team=row["from_team"],
        dst=int(row["to"]),
        dst_team=row["to_team"],
        epoch=int(row["epoch"]),
        class_name=row["class_name"],
        mb=mb("bytes"),
        on_time_mb=mb("on_time"),
        late_mb=mb("late"),
        lost_mb=mb("lost"),
        returned_mb=mb("returned"),
    )
