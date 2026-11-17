# Saves each finished round's statement and readings from the read API (harness/tools/na4.py) as round files.
import argparse
import json
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]


def fetch_rounds(out_dir: Path, get) -> list[tuple[int, int]]:
    """Write statement-wW-rR.json for every statement in /api/state, and readings-wW-rR.csv unless already saved."""
    out_dir.mkdir(parents=True, exist_ok=True)
    written = []
    for entry in get("/api/state")["statements"]:
        world, round_number = int(entry["world"]), int(entry["round"])
        if "statement" not in entry:
            raise ValueError(f"API statement for world {world} round {round_number} has no body")
        (out_dir / f"statement-w{world}-r{round_number}.json").write_text(json.dumps(entry["statement"], indent=1))
        readings = out_dir / f"readings-w{world}-r{round_number}.csv"
        if not readings.exists():  # finished rounds never change: one request each, ever
            readings.write_text(get(f"/api/readings.csv?r={round_number}&w={world}"))
        written.append((world, round_number))
    return written


def main():
    parser = argparse.ArgumentParser(description="Save round statements and readings from the read API.")
    parser.add_argument("--out", type=Path, default=REPO_ROOT / "runs/api")
    args = parser.parse_args()
    sys.path.insert(0, str(REPO_ROOT / "harness/tools"))
    import na4  # reads NA4_KEY from the environment; exits with its own message on any API error

    written = fetch_rounds(args.out, na4.get)
    print(f"saved {len(written)} rounds to {args.out}: " + ", ".join(f"W{w} R{r}" for w, r in written))


if __name__ == "__main__":
    main()
