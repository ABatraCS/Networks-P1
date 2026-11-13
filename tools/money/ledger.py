# Breaks a statement's utility into signed dollar lines and checks they sum to it.
from dataclasses import dataclass


@dataclass(frozen=True)
class Line:
    category: str
    item: str
    dollars: float


class ReconcileError(ValueError):
    pass


def utility_lines(statement: dict) -> list[Line]:
    return (
        [Line("home", name, dollars) for name, dollars in statement["homes"].items()]
        + [Line("company", name, dollars) for name, dollars in statement["companies"].items()]
        + [Line("settlement_in", asn, dollars) for asn, dollars in statement["paid_by"].items()]
        + [Line("settlement_out", asn, -dollars) for asn, dollars in statement["paid_to"].items()]
        + [Line("tier1", "Tier-1 fee", -statement["tier1_fee"])]
    )


def reconcile(lines: list[Line], statement: dict, tolerance: float = 0.01) -> None:
    total = sum(line.dollars for line in lines)
    if abs(total - statement["utility"]) > tolerance:
        raise ReconcileError(
            f"lines sum to {total:.4f} but statement utility is {statement['utility']:.4f}"
        )


def score(statement: dict, rules) -> float:
    low, high = rules.score_clamp
    raw = 100 * (statement["utility"] - statement["floor"]) / (statement["par"] - statement["floor"])
    return min(max(raw, low), high)
