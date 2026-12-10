# Registry of the tabs the site serves: (slug, label, file path relative to the repo root).
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]

TABS: list[tuple[str, str, Path]] = [
    ("money", "Money", REPO_ROOT / "tools/site/money.html"),
    ("urgent", "Urgent!", REPO_ROOT / "tools/site/urgent.html"),
    ("agreements", "Agreements", REPO_ROOT / "tools/site/agreements.html"),
    ("agreement-traffic", "Agreement traffic", REPO_ROOT / "tools/site/agreement-traffic.html"),
    ("hardware", "Hardware", REPO_ROOT / "tools/site/hardware.html"),
    ("traffic", "Traffic 3D", REPO_ROOT / "tools/site/traffic.html"),
    ("trading", "Trading", REPO_ROOT / "tools/site/trading.html"),
    ("network", "Network", REPO_ROOT / "tools/site/network.html"),
    ("reach", "Route map", REPO_ROOT / "tools/site/reach.html"),
    ("microwave", "Microwave map", REPO_ROOT / "a4-notes/microwave-map/page.html"),
]
