# Builds the JSON the Money tab shows: one summary per round and a season table of top leaks.
import logging
from dataclasses import asdict

from tools.money import diary, inputs, leaks, ledger, links, transit
from tools.money.rules import Rules


log = logging.getLogger(__name__)
UNEXPECTED_ERRORS = (KeyError, ValueError, TypeError, ZeroDivisionError)


def _alerts(statement: dict) -> list[str]:
    alerts = []
    if statement["program_failed"] is not None:
        alerts.append(f"program_failed: {statement['program_failed']}")
    if statement["policy_failed"] is not None:
        alerts.append(f"policy_failed: {statement['policy_failed']}")
    if statement["routes_unsettled"]:
        alerts.append(f"routes_unsettled: {statement['routes_unsettled']}")
    alerts += [f"failed[{name}]: {count}" for name, count in statement["failed"].items()]
    return alerts


def round_summary(files: inputs.RoundFiles, rules: Rules) -> dict:
    try:
        return _build_summary(files, rules)
    except ledger.ReconcileError as error:
        message = str(error)
    except UNEXPECTED_ERRORS as error:
        message = f"{type(error).__name__}: {error} (statement {files.statement})"
    log.error("W%s round %s: %s", files.world, files.round, message)
    return {"world": files.world, "round": files.round, "error": message}


def _build_summary(files: inputs.RoundFiles, rules: Rules) -> dict:
    statement = inputs.load_statement(files.statement)
    readings = inputs.load_readings(files.readings)
    lines = ledger.utility_lines(statement)
    ledger.reconcile(lines, statement)
    ledger.check_rules(statement, rules)
    drops = diary.load(files.log, statement["as_id"])
    found = (
        leaks.home_leaks(statement, rules, readings, drops)
        + leaks.company_leaks(statement, rules)
        + leaks.fee_leaks(statement, readings, rules)
    )
    link_rows = None if readings is None else links.link_table(readings, statement["as_id"], rules)
    return {
        "world": files.world,
        "round": files.round,
        "as_id": statement["as_id"],
        "utility": statement["utility"],
        "floor": statement["floor"],
        "par": statement["par"],
        "score": ledger.score(statement, rules),
        "gap_to_par": statement["par"] - statement["utility"],
        "alerts": _alerts(statement),
        "lines": [asdict(line) for line in lines],
        "leaks": [asdict(leak) for leak in sorted(found, key=lambda leak: leak.dollars, reverse=True)],
        "links": None if link_rows is None else [asdict(row) for row in link_rows],
        "settlement_history": transit.history(files, statement, link_rows),
    }


def season(files: list[inputs.RoundFiles], rules: Rules) -> dict:
    summaries = [round_summary(entry, rules) for entry in files]
    latest = max((entry.round for entry in files), default=None)
    top_leaks = [
        {"world": item["world"], "round": item["round"], **leak}
        for item in summaries
        if item["round"] == latest and "error" not in item
        for leak in item["leaks"]
    ]
    return {"rounds": summaries, "top_leaks": sorted(top_leaks, key=lambda leak: leak["dollars"], reverse=True)}
