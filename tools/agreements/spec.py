# Loads an agreement spec JSON, returns its template body and lints it.
# Limits mirror the asserts in the SDK's agreement_program! macro.
import difflib
import json
import re
from dataclasses import dataclass
from decimal import Decimal
from pathlib import Path

KINDS = ("transit", "peering", "paid_peering", "backup_oneway", "joint_bid")
TEMPLATE_DIR = Path(__file__).parent / "templates"
REQUIRED_FIELDS = ("group", "name", "kind", "world", "doc", "parties", "links", "cap", "rounds", "terms", "reads")


@dataclass(frozen=True)
class Spec:
    group: str
    name: str
    kind: str
    world: int
    doc: str
    parties: list
    links: list  # (party, party, label)
    cap: int
    rounds: int
    terms: list  # (name, unit, value) with value an int or the Decimal as written
    reads: list


@dataclass(frozen=True)
class Finding:
    level: str  # "error" | "warning"
    message: str


def load(path: Path) -> Spec:
    raw = json.loads(Path(path).read_text(), parse_float=Decimal)
    missing = [field for field in REQUIRED_FIELDS if field not in raw]
    if missing:
        raise ValueError(f"{path}: missing field(s) {', '.join(missing)}")
    if raw["kind"] not in KINDS:
        raise ValueError(f"{path}: kind {raw['kind']!r} is not one of {', '.join(KINDS)}")
    return Spec(
        **{field: raw[field] for field in REQUIRED_FIELDS if field not in ("links", "terms")},
        links=[tuple(link) for link in raw["links"]],
        terms=[tuple(term) for term in raw["terms"]],
    )


def template_body(kind: str) -> str:
    if kind not in KINDS:
        raise ValueError(f"unknown agreement kind {kind!r}; expected one of {', '.join(KINDS)}")
    return (TEMPLATE_DIR / f"{kind}.rs.in").read_text()


def template_term_names(kind: str) -> list:
    body = template_body(kind)
    literal_terms = re.findall(r'input\.term\("(\w+)"\)', body)
    price_table = re.search(r"const PRICES[^=]*=\s*\[(.*?)\];", body, re.S)
    table_terms = re.findall(r'\(\d+,\s*"(\w+)"\)', price_table.group(1)) if price_table else []
    return list(dict.fromkeys(literal_terms + table_terms))


def _forms_of(value) -> set:
    if isinstance(value, Decimal):
        return {str(value), format(value.normalize(), "f")}
    return {str(value)}


def _value_in_reads(value, reads: list) -> bool:
    patterns = [rf"(?<![\d.]){re.escape(form)}(?!\d|\.\d)" for form in _forms_of(value)]
    return any(re.search(pattern, line) for pattern in patterns for line in reads)


def _limit_errors(spec: Spec) -> list:
    checks = [
        (not 2 <= len(spec.parties) <= 4, f"{len(spec.parties)} parties; the SDK allows 2-4"),
        (len(spec.terms) > 16, f"{len(spec.terms)} terms; the SDK allows at most 16"),
        (not 1 <= len(spec.reads) <= 8, f"{len(spec.reads)} reads lines; the SDK allows 1-8"),
        (not 1 <= spec.world <= 4, f"world {spec.world}; the SDK allows 1-4"),
        (not 1 <= spec.rounds <= 9, f"rounds {spec.rounds}; the SDK allows 1-9"),
    ]
    return [Finding("error", message) for failed, message in checks if failed]


def _link_errors(spec: Spec) -> list:
    return [
        Finding("error", f"link {link} names {party!r}, which is not in parties")
        for link in spec.links
        for party in link[:2]
        if party not in spec.parties
    ]


def _term_errors(spec: Spec) -> list:
    if spec.kind == "joint_bid":
        return _joint_bid_errors(spec)
    have = {name for name, _, _ in spec.terms}
    return [
        Finding("error", f"{spec.kind} template reads term {name!r}, which the spec lacks")
        for name in template_term_names(spec.kind)
        if name not in have
    ]


def _joint_bid_errors(spec: Spec) -> list:
    terms = {name: value for name, _, value in spec.terms}
    expected = [f"share_{index}" for index in range(1, len(spec.parties) + 1)]
    found = sorted(name for name in terms if re.fullmatch(r"share_\d+", name))
    errors = []
    if spec.links:
        errors.append(Finding("error", "a joint bid has no traffic, so links must be empty"))
    if "bid" not in terms:
        errors.append(Finding("error", "joint bid needs a term named 'bid'"))
    if sorted(expected) != found:
        errors.append(Finding(
            "error", f"joint bid with {len(spec.parties)} parties needs share terms "
            f"{', '.join(expected)}; the spec has {', '.join(found) or 'none'}"))
    elif "bid" in terms and sum(terms[name] for name in expected) != terms["bid"]:
        errors.append(Finding(
            "error", f"share terms sum to {sum(terms[name] for name in expected)}, not the bid {terms['bid']}"))
    return errors


def _team_findings(spec: Spec, state) -> list:
    if state is None:
        return [Finding("warning", "no runs/state.json state; team names were not checked against the map")]
    world_map = state.get("worlds", {}).get(str(spec.world), {}).get("map")
    if not world_map:
        return [Finding("warning", f"state (as_of {state.get('as_of')}) has no map for world {spec.world}; "
                                   "team names were not checked")]
    names = [seat["team"] for seat in world_map if seat.get("team")]
    findings = []
    for party in spec.parties:
        if party in names:
            continue
        close = difflib.get_close_matches(party, names, n=1, cutoff=0.6)
        hint = f"; did you mean {close[0]!r}?" if close else ""
        findings.append(Finding("error", f"party {party!r} is not in the world {spec.world} map "
                                         f"(as_of {state.get('as_of')}){hint}"))
    return findings


def _reads_warnings(spec: Spec) -> list:
    return [
        Finding("warning", f"term {name!r} value {value} does not appear in any reads line")
        for name, _, value in spec.terms
        if not _value_in_reads(value, spec.reads)
    ]


def lint(spec: Spec, state) -> list:
    return (_limit_errors(spec) + _link_errors(spec) + _term_errors(spec)
            + _team_findings(spec, state) + _reads_warnings(spec))
