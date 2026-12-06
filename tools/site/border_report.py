"""Border report (border-wW-rR.csv, from Round 5): per border direction and class, what one AS handed another,
what was lost inside the receiver and how long it spent there (Round-6-update-agent-pickup.md, section 1).

Flags a neighbour that drops or delays the traffic we hand it, from the rows where we are `from`.
"""
import csv
from dataclasses import dataclass
from pathlib import Path

from tools.money.inputs import MB_PER_BYTE

DROP_SHARE = 0.25  # a class is dropped when more than this share of what we handed them was lost inside them
SLOW_RATIO, SLOW_EXTRA_MS = 2.0, 10.0  # slow: ours spends 2x as long inside them as others' traffic, and 10 ms more,
SLOW_TARGET_SHARE = 0.5  # or the time inside them alone uses half the class's target_ms


@dataclass(frozen=True)
class BorderRow:
    src: int
    dst: int
    class_id: int
    class_name: str
    mb: float
    lost_mb: float
    inside_ms: float | None
    others_inside_ms: float | None


def load(path: Path) -> list[BorderRow]:
    try:
        with open(path, newline="") as handle:
            return [_row(row) for row in csv.DictReader(handle)]
    except (OSError, KeyError, ValueError) as error:
        raise ValueError(f"cannot load border report {path}: {error!r}") from error


def _ms(text: str) -> float | None:
    return float(text) if text else None


def _row(row: dict[str, str]) -> BorderRow:
    return BorderRow(
        src=int(row["from"]), dst=int(row["to"]), class_id=int(row["class"]), class_name=row["class_name"],
        mb=int(row["bytes"]) * MB_PER_BYTE, lost_mb=int(row["lost_inside"]) * MB_PER_BYTE,
        inside_ms=_ms(row["inside_ms"]), others_inside_ms=_ms(row["others_inside_ms"]),
    )


def _slow(row: BorderRow, target_ms: float) -> bool:
    if row.inside_ms is None:
        return False
    others = row.others_inside_ms
    worse_than_others = (others is not None and row.inside_ms >= SLOW_RATIO * others
                         and row.inside_ms - others >= SLOW_EXTRA_MS)
    return worse_than_others or row.inside_ms >= SLOW_TARGET_SHARE * target_ms


def flags(rows: list[BorderRow], as_id: int, neighbour: int, target_ms: dict[int, float]) -> list[str]:
    """At most one drop flag and one slow flag for what we handed `neighbour`, each naming its classes."""
    ours = [row for row in rows if row.src == as_id and row.dst == neighbour and row.mb > 0]
    dropped = [f"{row.class_name} {row.lost_mb / row.mb:.0%} ({row.lost_mb:.1f} of {row.mb:.1f} Mb)"
               for row in ours if row.lost_mb / row.mb > DROP_SHARE]
    slow = [f"{row.class_name} {row.inside_ms:.1f} ms ("
            + (f"others' {row.others_inside_ms:.1f} ms" if row.others_inside_ms is not None else "no others' traffic")
            + f", target {target_ms[row.class_id]:g} ms)"
            for row in ours if _slow(row, target_ms[row.class_id])]
    return ([f"Drops our traffic inside them: {'; '.join(dropped)}"] if dropped else []) + \
           ([f"Slow inside them: {'; '.join(slow)}"] if slow else [])
