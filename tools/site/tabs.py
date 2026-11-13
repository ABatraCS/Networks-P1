# Registry of the tabs the site serves: (slug, label, file path relative to the repo root).
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]

TABS: list[tuple[str, str, Path]] = [
    ("money", "Money", REPO_ROOT / "tools/site/money.html"),
    ("agreements", "Agreements", REPO_ROOT / "a4-notes/agreement-dashboard/page.html"),
    ("microwave", "Microwave map", REPO_ROOT / "a4-notes/microwave-map/page.html"),
    ("hardware", "Hardware strategy", REPO_ROOT / "a4-notes/hardware-strategy.html"),
]
