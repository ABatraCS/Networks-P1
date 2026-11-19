# Per-world round figures and partner money rows for the round diff.
from collections import defaultdict
from dataclasses import dataclass, replace

from tools.money import inputs, ledger, links
from tools.money.inputs import RoundFiles
from tools.money.rules import Rules
from tools.money.summary import alerts

TIER1_TEAM = "Tier-1"
UNKNOWN_TEAM = "?"


@dataclass(frozen=True)
class WorldRound:
    world: int
    round: int
    utility: float
    value: float
    settlements_in: float
    settlements_out: float
    tier1_fee: float
    score: float
    on_time_share: dict[str, float]
    flags: list[str]


@dataclass(frozen=True)
class PartnerRow:
    world: int
    as_id: int
    team: str
    received: float
    paid: float
    mb_in: float
    mb_out: float
    review: str | None


def world_round(files: RoundFiles, rules: Rules) -> WorldRound:
    statement = inputs.load_statement(files.statement)
    ledger.reconcile(ledger.utility_lines(statement), statement)
    return WorldRound(
        world=files.world,
        round=files.round,
        utility=statement["utility"],
        value=statement["value"],
        settlements_in=sum(statement["paid_by"].values()),
        settlements_out=sum(statement["paid_to"].values()),
        tier1_fee=statement["tier1_fee"],
        score=ledger.score(statement, rules),
        on_time_share={
            name: statement["on_time_mb"].get(name, 0.0) / offered
            for name, offered in statement["offered_mb"].items()
            if offered > 0
        },
        flags=alerts(statement),
    )


def partner_rows(files: RoundFiles, rules: Rules) -> list[PartnerRow] | None:
    readings = inputs.load_readings(files.readings)
    if readings is None:
        return None
    statement = inputs.load_statement(files.statement)
    teams: dict[int, str] = {}
    megabits: dict[int, dict[str, float]] = defaultdict(lambda: {"in": 0.0, "out": 0.0})
    for row in links.link_table(readings, statement["as_id"], rules):
        if row.team == TIER1_TEAM:
            continue
        teams[row.neighbour] = row.team
        megabits[row.neighbour][row.direction] += row.mb
    received = {int(asn): dollars for asn, dollars in statement["paid_by"].items()}
    paid = {int(asn): dollars for asn, dollars in statement["paid_to"].items()}
    partners = sorted(set(teams) | set(received) | set(paid))
    rows = [
        PartnerRow(
            world=files.world,
            as_id=asn,
            team=teams.get(asn, UNKNOWN_TEAM),
            received=received.get(asn, 0.0),
            paid=paid.get(asn, 0.0),
            mb_in=megabits[asn]["in"],
            mb_out=megabits[asn]["out"],
            review=None,
        )
        for asn in partners
    ]
    return [replace(row, review=r33_reason(row, rules)) for row in rows]


def r33_reason(row: PartnerRow, rules: Rules) -> str | None:
    money = row.received + row.paid
    megabits = row.mb_in + row.mb_out
    if money > 0 and megabits == 0:
        return f"${money:.2f} with no metered traffic"
    if megabits > 0 and money / megabits > rules.tier1_fee_per_mb:
        return f"${money / megabits:.2f}/Mb above the Tier-1 fee ${rules.tier1_fee_per_mb:.2f}/Mb"
    return None
