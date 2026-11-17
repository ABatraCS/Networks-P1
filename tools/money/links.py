# Sums meter readings per neighbour, direction and class, ranked by missed dollars.
from collections import defaultdict
from dataclasses import dataclass

from tools.money.inputs import Reading
from tools.money.rules import Rules


@dataclass(frozen=True)
class LinkRow:
    neighbour: int
    team: str
    direction: str
    class_name: str
    mb: float
    on_time_mb: float
    late_mb: float
    lost_mb: float
    returned_mb: float
    missed_dollars: float


def link_table(readings: list[Reading], as_id: int, rules: Rules) -> list[LinkRow]:
    totals: dict[tuple, list[float]] = defaultdict(lambda: [0.0] * 5)
    for reading in readings:
        if reading.dst == as_id:
            key = (reading.src, reading.src_team, "in", reading.class_name)
        elif reading.src == as_id:
            key = (reading.dst, reading.dst_team, "out", reading.class_name)
        else:
            raise ValueError(f"reading {reading} does not touch AS {as_id}")
        values = (reading.mb, reading.on_time_mb, reading.late_mb, reading.lost_mb, reading.returned_mb)
        totals[key] = [total + value for total, value in zip(totals[key], values)]
    rows = []
    for (neighbour, team, direction, class_name), (mb, on_time, late, lost, returned) in totals.items():
        if class_name not in rules.classes:
            raise ValueError(f"unknown class {class_name!r} in readings")
        price = rules.classes[class_name].home_price_per_mb
        rows.append(LinkRow(neighbour, team, direction, class_name, mb, on_time, late, lost, returned, (late + lost) * price))
    return sorted(rows, key=lambda row: row.missed_dollars, reverse=True)
