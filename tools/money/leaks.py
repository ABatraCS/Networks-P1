# Ranks where a round's dollars were lost, each leak with the statement or reading values behind it.
import math
from dataclasses import dataclass

from tools.money import company_share
from tools.money.inputs import Reading
from tools.money.rules import Rules

TIER1_AS = 100
COMPANY_SHARES = 4


@dataclass(frozen=True)
class Leak:
    category: str
    item: str
    dollars: float
    evidence: str


def home_leaks(statement: dict, rules: Rules) -> list[Leak]:
    found = []
    for class_name, offered in statement["offered_mb"].items():
        if class_name not in rules.classes:
            raise ValueError(f"class {class_name!r} not in rules")
        price = rules.classes[class_name].home_price_per_mb
        on_time = statement["on_time_mb"][class_name]
        dollars = (offered - on_time) * price
        if price == 0 or dollars <= 0:  # zero-loss and unpriced classes are omitted
            continue
        found.append(Leak("home", class_name, dollars, f"offered_mb {offered:.2f} - on_time_mb {on_time:.2f} at ${price}/Mb"))
    return sorted(found, key=lambda leak: leak.dollars, reverse=True)


def company_leaks(statement: dict, rules: Rules) -> list[Leak]:
    found = []
    for company, earned in statement["companies"].items():
        if company not in rules.by_company:
            raise ValueError(f"company {company!r} not in rules")
        contract = rules.by_company[company].contract
        q = statement["q"][company]
        dollars = max(0.0, contract / COMPANY_SHARES - earned)  # company leaks are kept even at 0
        others = company_share.others_q2(contract, earned, q)
        if others is None:
            detail = "others' q unknown"
        else:
            gain = company_share.gain_for_dq(contract, q, others)
            detail = f"others' avg q {math.sqrt(others / 3):.3f}, +0.1 q gains ${gain:.2f}"
        found.append(Leak("company", company, dollars, f"earned ${earned:.2f} of ${contract / COMPANY_SHARES:.2f} equal share, q {q:.3f}, {detail}"))
    return sorted(found, key=lambda leak: leak.dollars, reverse=True)


def fee_leaks(statement: dict, readings: list[Reading] | None, rules: Rules) -> list[Leak]:
    fee = rules.tier1_fee_per_mb
    found = [Leak("tier1", "Tier-1 fee", statement["tier1_fee"], f"tier1_mb {statement['tier1_mb']:.2f} at ${fee}/Mb")]
    found += [
        Leak("settlement_out", neighbour, paid, f"paid_to[{neighbour}] ${paid:.2f}")
        for neighbour, paid in statement["paid_to"].items()
    ]
    if readings is not None:
        metered = sum(r.mb for r in readings if TIER1_AS in (r.src, r.dst))
        unmetered = statement["tier1_mb"] - metered
        found.append(Leak("control", "Control traffic on Tier-1", unmetered * fee, f"tier1_mb {statement['tier1_mb']:.2f} - metered {metered:.2f} = {unmetered:.2f} Mb at ${fee}/Mb (part of the Tier-1 fee)"))
    return found
