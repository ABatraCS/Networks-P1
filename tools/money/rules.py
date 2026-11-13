# Loads prices, company contracts and score clamp from rules.json.
import json
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class ClassRule:
    name: str
    company: str
    home_price_per_mb: float
    contract: float
    target_ms: int


@dataclass(frozen=True)
class Rules:
    classes: dict[str, ClassRule]
    by_company: dict[str, ClassRule]
    tier1_fee_per_mb: float
    score_clamp: tuple[float, float]


def load_rules(path: Path) -> Rules:
    try:
        raw = json.loads(Path(path).read_text())
        class_rules = [
            ClassRule(
                name=entry["name"],
                company=entry["company"],
                home_price_per_mb=entry["home_price_per_mb"],
                contract=entry["company_contract_per_sector"],
                target_ms=entry["target_ms"],
            )
            for entry in raw["classes"]
        ]
        low, high = raw["scoring"]["score_clamp"]
        return Rules(
            classes={rule.name: rule for rule in class_rules},
            by_company={rule.company: rule for rule in class_rules},
            tier1_fee_per_mb=raw["tier1_fee_per_mb"],
            score_clamp=(low, high),
        )
    except (OSError, KeyError, ValueError) as error:
        raise ValueError(f"cannot load rules from {path}: {error!r}") from error
