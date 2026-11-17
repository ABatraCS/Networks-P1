# Sampled drop causes from a round's switch log, decoded by tools/a4_replay's a4_diary (cached by log hash).
import csv
import hashlib
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
DECODER = REPO_ROOT / "tools/a4_replay/target/release/a4_diary"
CACHE = REPO_ROOT / "target/money-diary"
POLICY = "policy"


@dataclass(frozen=True)
class DropSamples:
    """Sampled traces dropped this round, per class (lower-case diary names: web, video, calls, trading)."""

    drop_classes: frozenset[str]  # classes our switch drops at a Tier-1 exit (diary tier1_drop record)
    intentional: dict[str, int] = field(default_factory=dict)  # our own policy drops of those classes
    other: dict[str, int] = field(default_factory=dict)  # every other sampled drop, anywhere

    def intentional_share(self, class_name: str) -> float | None:
        key = class_name.lower()
        mine, rest = self.intentional.get(key, 0), self.other.get(key, 0)
        return None if mine + rest == 0 else mine / (mine + rest)


def from_csv(diary_csv: Path, drop_causes_csv: Path, as_id: int) -> DropSamples:
    drop_classes: set[str] = set()
    with open(diary_csv, newline="") as handle:
        for row in csv.DictReader(handle):
            if row["record"] == "tier1_drop" and row["detail"].startswith("classes="):
                drop_classes.update(name for name in row["detail"][len("classes="):].split("/") if name)
    last: dict[tuple[str, str, str, str], tuple[str, int]] = {}  # counts are cumulative per logging switch
    with open(drop_causes_csv, newline="") as handle:
        for row in csv.DictReader(handle):
            key = (row["switch"], row["class"], row["drop_switch"], row["reason"])
            last[key] = (row["drop_as"], int(row["count"]))
    intentional: dict[str, int] = {}
    other: dict[str, int] = {}
    for (_, class_name, _, reason), (drop_as, count) in last.items():
        ours = reason == POLICY and drop_as == str(as_id) and class_name in drop_classes
        bucket = intentional if ours else other
        bucket[class_name] = bucket.get(class_name, 0) + count
    return DropSamples(frozenset(drop_classes), intentional, other)


def load(log: Path | None, as_id: int) -> DropSamples | None:
    """Decode `log` with a4_diary (once per log content) and read its drop causes; None if no log or no decoder."""
    if log is None or not DECODER.exists():
        return None
    digest = hashlib.sha256(Path(log).read_bytes()).hexdigest()[:16]
    out = CACHE / digest
    if not (out / "drop_causes.csv").exists():
        result = subprocess.run([str(DECODER), "--log", str(log), "--out", str(out)], capture_output=True, text=True)
        if result.returncode != 0:
            raise ValueError(f"a4_diary failed on {log}: {result.stderr.strip()[-300:]}")
    return from_csv(out / "diary.csv", out / "drop_causes.csv", as_id)
