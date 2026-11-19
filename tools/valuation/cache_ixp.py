# Compare a shared cache at the west or east IXP against no cache, per AS,
# under three failure scenarios, with the kit simulator.
import argparse
import json
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

from tools.valuation.world_variant import RunError, run

ROOT = Path(__file__).resolve().parents[2]
FAILURES = (("none", None), ("landslide", ROOT / "worlds/practice/failures/landslide.toml"), ("storm", ROOT / "worlds/practice/failures/storm.toml"))
SIDES = ("west", "east")


@dataclass(frozen=True)
class CacheRow:
    failure: str
    side: str  # "baseline", "west" or "east"
    utility: dict[int, float]
    error: str | None
    served: tuple[int, ...] = ()


def build_variant(world: Path, owner: int, side: str, partners: list[int]) -> Path:
    out = world.parent / f".sweep-cache-{side}.toml"
    item = f"shared-cache@{side}=" + ",".join(str(partner) for partner in partners)
    argv = [sys.executable, str(ROOT / "tools/try-hardware.py"), str(world), str(out), "--as", str(owner), item]
    done = subprocess.run(argv, capture_output=True, text=True)
    if done.returncode != 0:
        lines = done.stderr.strip().splitlines()
        raise RunError(lines[-1] if lines else f"try-hardware exited with status {done.returncode}")
    return out


def compare(world: Path, *, owner: int, west_partners: list[int], east_partners: list[int], program: Path, sim: Path, runner=run, build=build_variant) -> list[CacheRow]:
    partners = {"west": west_partners, "east": east_partners}
    shown = sorted({owner, *west_partners, *east_partners})
    built: dict[str, Path] = {}
    try:
        for side in SIDES:
            built[side] = build(world, owner, side, partners[side])
        rows = []
        for failure, failures_file in FAILURES:
            for side, path in (("baseline", world), ("west", built["west"]), ("east", built["east"])):
                served = () if side == "baseline" else tuple(sorted({owner, *partners[side]}))
                try:
                    utility = runner(path, program=program, seat=owner, failures=failures_file, load_scale=1.0, sim=sim)
                    rows.append(CacheRow(failure, side, {a: utility[a] for a in shown if a in utility}, None, served))
                except (RunError, json.JSONDecodeError) as error:
                    rows.append(CacheRow(failure, side, {}, str(error) or type(error).__name__, served))
        return rows
    finally:
        for path in built.values():
            path.unlink(missing_ok=True)


def render(rows: list[CacheRow], owner: int) -> str:
    ases = sorted({a for row in rows for a in row.utility}, key=lambda a: (a != owner, a))
    header = ["failure", "side", "served"] + [f"AS {a}" + (" (owner)" if a == owner else "") for a in ases]
    lines = [header]
    for row in rows:
        if row.side == "baseline":
            continue
        base = next(r for r in rows if r.failure == row.failure and r.side == "baseline")
        served = ",".join(map(str, row.served))
        if row.error is not None:
            lines.append([row.failure, row.side, served, f"run failed: {row.error}"])
        elif base.error is not None:
            lines.append([row.failure, row.side, served, "no baseline"])
        else:
            cells = []
            for a in ases:
                cell = f"{row.utility[a] - base.utility[a]:+.2f}" if a in row.utility and a in base.utility else "n/a"
                cells.append(cell if a in row.served else f"{cell} not served")
            lines.append([row.failure, row.side, served] + cells)
    widths = [max(len(line[i]) for line in lines if i < len(line) - 1 or len(line) == len(header)) for i in range(len(header))]
    return "\n".join("  ".join(cell.ljust(widths[i]) if i < len(line) - 1 else cell for i, cell in enumerate(line)) for line in lines)


def parse_ids(text: str) -> list[int]:
    return [int(part) for part in text.split(",") if part.strip()]


def main(argv=None, runner=run) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--as", dest="owner", type=int, required=True)
    ap.add_argument("--west", type=parse_ids, default=[], help="comma-separated partner AS ids at the west IXP")
    ap.add_argument("--east", type=parse_ids, default=[], help="comma-separated partner AS ids at the east IXP")
    ap.add_argument("--world", type=Path, default=ROOT / "worlds/practice/full.toml")
    ap.add_argument("--program", type=Path, default=ROOT / "submission/switch.wasm")
    ap.add_argument("--sim", type=Path, default=ROOT / "target/release/competitive_net_sim")
    args = ap.parse_args(argv)
    try:
        rows = compare(args.world, owner=args.owner, west_partners=args.west, east_partners=args.east, program=args.program, sim=args.sim, runner=runner)
    except RunError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(f"practice world {args.world}: AS ids are stand-ins, not game seats")
    print(render(rows, args.owner))
    return 1 if any(row.error for row in rows) else 0


if __name__ == "__main__":
    sys.exit(main())
