# Per-world round figures, partner money rows and the Markdown round-over-round diff.
import argparse
import sys
from collections import defaultdict
from dataclasses import dataclass, field, replace
from pathlib import Path

from tools.money import inputs, ledger, links
from tools.money.inputs import RoundFiles
from tools.money.rules import Rules, load_rules
from tools.money.leaks import TIER1_AS
from tools.money.summary import UNEXPECTED_ERRORS, alerts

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
        if row.neighbour == TIER1_AS:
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


@dataclass(frozen=True)
class WorldDiff:
    now: WorldRound | None
    before: WorldRound | None
    partners: list[PartnerRow] | None
    error: str | None
    world: int
    season: dict[int, float | None] = field(default_factory=dict)
    previous_error: str | None = None
    season_errors: list[str] = field(default_factory=list)


def load_round(files: RoundFiles, rules: Rules) -> WorldRound | str:
    try:
        return world_round(files, rules)
    except ledger.ReconcileError as error:
        return f"W{files.world} R{files.round}: {error}"
    except UNEXPECTED_ERRORS as error:
        return f"W{files.world} R{files.round}: {type(error).__name__}: {error} (statement {files.statement})"


def _load_partners(files: RoundFiles, rules: Rules) -> tuple[list[PartnerRow] | None, str | None]:
    try:
        return partner_rows(files, rules), None
    except UNEXPECTED_ERRORS as error:
        return None, f"W{files.world} R{files.round}: {type(error).__name__}: {error} (readings {files.readings})"


def diff_round(round_n: int, roots: list[Path], rules: Rules) -> list[WorldDiff]:
    found = {(files.world, files.round): files for files in inputs.find_rounds(roots)}
    diffs = []
    for world in sorted({world for world, number in found if number <= round_n}):
        loaded = {
            number: load_round(other, rules)
            for (other_world, number), other in sorted(found.items())
            if other_world == world and number <= round_n
        }
        season = {number: (None if isinstance(result, str) else result.score) for number, result in loaded.items()}
        season_errors = [result for result in loaded.values() if isinstance(result, str)]
        previous = loaded.get(round_n - 1)
        before = None if previous is None or isinstance(previous, str) else previous
        previous_error = previous if isinstance(previous, str) else None
        now = loaded.get(round_n)
        if now is None:
            error = f"no statement for round {round_n}"
            diffs.append(WorldDiff(None, before, None, error, world, season, previous_error, season_errors))
            continue
        partners, partner_error = (None, None)
        if not isinstance(now, str):
            partners, partner_error = _load_partners(found[(world, round_n)], rules)
        error = now if isinstance(now, str) else partner_error
        diffs.append(WorldDiff(
            None if error else now, before, None if error else partners, error, world, season,
            previous_error, season_errors,
        ))
    return diffs


def _money(value: float) -> str:
    return f"{value:.2f}"


def _signed(value: float, decimals: int = 2) -> str:
    return f"{value:+.{decimals}f}"


def _table(header: list[str], rows: list[list[str]]) -> list[str]:
    line = lambda cells: "| " + " | ".join(cells) + " |"
    return [line(header), line(["---"] * len(header))] + [line(row) for row in rows]


def _figures(world: WorldRound) -> list[float]:
    return [world.utility, world.value, world.settlements_in, world.settlements_out, world.tier1_fee]


def _figure_table(now: WorldRound, before: WorldRound | None) -> list[str]:
    header = ["", "utility", "value", "in", "out", "Tier-1 fee", "score"]
    now_row = ["now"] + [_money(figure) for figure in _figures(now)] + [f"{now.score:.1f}"]
    if before is None:
        delta_row = ["Δ"] + ["—"] * 6
    else:
        delta_row = (
            ["Δ"]
            + [_signed(a - b) for a, b in zip(_figures(now), _figures(before))]
            + [_signed(now.score - before.score, 1)]
        )
    return _table(header, [now_row, delta_row])


def _on_time_table(now: WorldRound, before: WorldRound | None) -> list[str]:
    names = sorted(set(now.on_time_share) | set(before.on_time_share if before else {}))
    rows = []
    for name in names:
        current = now.on_time_share.get(name)
        earlier = before.on_time_share.get(name) if before else None
        share = f"{current * 100:.1f}%" if current is not None else "—"
        delta = _signed((current - earlier) * 100, 1) + " pp" if current is not None and earlier is not None else "—"
        rows.append([name, share, delta])
    return _table(["class", "on time", "Δ"], rows)


def _price(row: PartnerRow) -> str:
    megabits = row.mb_in + row.mb_out
    return _money((row.received + row.paid) / megabits) if megabits else "—"


def partner_table(rows: list[PartnerRow]) -> list[str]:
    header = ["AS", "team", "received", "paid", "net", "Mb in", "Mb out", "$/Mb", "review"]
    body = [
        [
            str(row.as_id), row.team, _money(row.received), _money(row.paid),
            _signed(row.received - row.paid), f"{row.mb_in:.1f}", f"{row.mb_out:.1f}", _price(row),
            f"review (R33): {row.review}" if row.review else "",
        ]
        for row in rows
    ]
    return _table(header, body)


def render_world(diff: WorldDiff) -> str:
    lines = [f"## World {diff.world}", ""]
    if diff.error or diff.now is None:
        return "\n".join(lines + [f"error: {diff.error}"]) + "\n"
    lines += _figure_table(diff.now, diff.before) + [""]
    if diff.previous_error:
        lines += [f"previous round: {diff.previous_error}", ""]
    if diff.now.on_time_share or (diff.before and diff.before.on_time_share):
        lines += _on_time_table(diff.now, diff.before) + [""]
    if diff.now.flags:
        lines += [f"flags: {'; '.join(diff.now.flags)}", ""]
    if diff.partners is None:
        lines += ["partners: no readings"]
    elif diff.partners:
        lines += partner_table(diff.partners)
    else:
        lines += ["partners: none"]
    return "\n".join(lines) + "\n"


def _season_table(diffs: list[WorldDiff]) -> list[str]:
    rounds = sorted({number for diff in diffs for number in diff.season})
    rows = []
    grand_total = 0.0
    for diff in sorted(diffs, key=lambda entry: entry.world):
        scores = [diff.season.get(number) for number in rounds]
        total = sum(score for score in scores if score is not None)
        grand_total += total
        rows.append([str(diff.world)] + [f"{score:.1f}" if score is not None else "—" for score in scores] + [f"{total:.1f}"])
    rows.append(["total"] + [""] * len(rounds) + [f"{grand_total:.1f}"])
    return _table(["world"] + [f"R{number}" for number in rounds] + ["total"], rows)


def render(diffs: list[WorldDiff], round_n: int) -> str:
    sections = [f"# Round {round_n} vs Round {round_n - 1}\n"]
    sections += [render_world(diff) for diff in diffs]
    season_errors = [f"season: {error}" for diff in diffs for error in diff.season_errors]
    sections.append("\n".join(["## Season so far", ""] + _season_table(diffs) + [""] + season_errors).rstrip() + "\n")
    return "\n".join(sections)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Round-over-round diff of statements and partner money.")
    parser.add_argument("--round", type=int, required=True)
    parser.add_argument("--roots", type=Path, nargs="+", default=[Path("runs")])
    parser.add_argument("--rules", type=Path, default=Path("rules.json"))
    parser.add_argument("--out", type=Path)
    args = parser.parse_args(argv)
    diffs = diff_round(args.round, args.roots, load_rules(args.rules))
    if not diffs:
        print(f"no statements for round {args.round} under {', '.join(map(str, args.roots))}", file=sys.stderr)
        return 1
    text = render(diffs, args.round)
    if args.out:
        args.out.write_text(text)
    else:
        print(text)
    return 1 if any(diff.error or diff.previous_error or diff.season_errors for diff in diffs) else 0


if __name__ == "__main__":
    sys.exit(main())
