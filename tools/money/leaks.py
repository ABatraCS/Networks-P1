# Ranks where a round's dollars were lost, each leak with the statement or reading values behind it.
import math
from dataclasses import dataclass

from tools.money import company_share
from tools.money.diary import DropSamples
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


HOME_ACCIDENTAL = "home_accidental"
HOME_INTENTIONAL = "home_intentional"


def home_leaks(statement: dict, rules: Rules, readings: list[Reading] | None = None, drops: DropSamples | None = None) -> list[Leak]:
    """Missed home revenue per class, split into our deliberate Tier-1 drop and everything else.

    Late or lost Mb on a metered border link are accidental. The rest never crossed a meter: it is split by the
    switch log's sampled drop causes, our own policy drops of the Tier-1 drop classes being intentional. Without
    a decoded log the whole shortfall is one `home` line, as before.
    """
    found = []
    fee = rules.tier1_fee_per_mb
    for class_name, offered in statement["offered_mb"].items():
        if class_name not in rules.classes:
            raise ValueError(f"class {class_name!r} not in rules")
        price = rules.classes[class_name].home_price_per_mb
        on_time = statement["on_time_mb"][class_name]
        missed = offered - on_time
        if price == 0 or missed <= 0:  # zero-loss and unpriced classes are omitted
            continue
        base = f"offered_mb {offered:.2f} - on_time_mb {on_time:.2f}"
        if drops is None:
            found.append(Leak("home", class_name, missed * price, f"{base} at ${price}/Mb (no decoded switch log: not split)"))
            continue
        metered = 0.0 if readings is None else sum(r.late_mb + r.lost_mb for r in readings if r.class_name == class_name)
        metered = min(metered, missed)
        share = drops.intentional_share(class_name) or 0.0
        intentional = (missed - metered) * share
        accidental = missed - intentional
        if intentional > 0:
            found.append(Leak(HOME_INTENTIONAL, class_name, intentional * price,
                f"our Tier-1 drop: {intentional:.2f} of {base} = {missed:.2f} Mb, {share:.0%} of unmetered sampled drops; "
                f"avoided ${intentional * fee:.2f} in Tier-1 fee if sent"))
        if accidental > 0:
            source = "no readings" if readings is None else f"{metered:.2f} Mb late/lost on metered links"
            found.append(Leak(HOME_ACCIDENTAL, class_name, accidental * price,
                f"late, lost or dropped by accident: {accidental:.2f} of {missed:.2f} Mb ({source}) at ${price}/Mb"))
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
