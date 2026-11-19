# Value a settlement agreement: run the practice-world simulator with and
# without it across failure scenarios and load, and print per-scenario
# utility deltas (with minus without) for our stand-in AS and its partner.
import argparse
import json
import os
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

from tools.valuation.world_variant import RunError, agreement_pairs, run, with_block, write_variant

ROOT = Path(__file__).resolve().parents[2]
FAILURE_FILES = {"none": None, "landslide": ROOT / "worlds/practice/failures/landslide.toml", "storm": ROOT / "worlds/practice/failures/storm.toml"}
VARIANT_TAG = "agreement"


@dataclass(frozen=True)
class Scenario:
    failure: str  # "none" | "landslide" | "storm"
    load: float


@dataclass(frozen=True)
class Outcome:
    scenario: Scenario
    ours: float | None
    partner: float | None
    error: str | None


SCENARIOS = tuple(Scenario(failure, load) for load in (1.0, 2.0) for failure in FAILURE_FILES)


def failed(scenario: Scenario, message: str) -> Outcome:
    return Outcome(scenario, None, None, message)


def run_scenario(path: Path, scenario: Scenario, *, program: Path, seat: int, sim: Path, runner) -> dict[int, float]:
    return runner(path, program=program, seat=seat, failures=FAILURE_FILES[scenario.failure], load_scale=scenario.load, sim=sim)


def delta(world: Path, scenario: Scenario, without: dict[int, float], with_: dict[int, float], seat: int, partner: int) -> Outcome:
    for as_id in (seat, partner):
        if as_id not in without or as_id not in with_:
            return failed(scenario, f"AS {as_id} is not in the run's statements for {world}")
    return Outcome(scenario, with_[seat] - without[seat], with_[partner] - without[partner], None)


def sweep(world: Path, block: str, *, program: Path, seat: int, partner: int, sim: Path, runner=run) -> list[Outcome]:
    world_text = world.read_text()
    if frozenset({seat, partner}) in agreement_pairs(world_text):
        raise ValueError(f"{world} already has an agreement between ASes {sorted({seat, partner})}; a second file on one pair double-bills")
    variant = write_variant(world, with_block(world_text, block), VARIANT_TAG)
    outcomes = []
    try:
        for scenario in SCENARIOS:
            try:
                without = run_scenario(world, scenario, program=program, seat=seat, sim=sim, runner=runner)
                with_ = run_scenario(variant, scenario, program=program, seat=seat, sim=sim, runner=runner)
                outcomes.append(delta(world, scenario, without, with_, seat, partner))
            except (RunError, json.JSONDecodeError) as error:
                outcomes.append(failed(scenario, str(error) or type(error).__name__))
    finally:
        variant.unlink(missing_ok=True)
    return outcomes


def render(outcomes: list[Outcome], world: Path, seat: int, partner: int) -> str:
    lines = [["failure", "load", f"AS {seat} (ours)", f"AS {partner} (partner)"]]
    for outcome in outcomes:
        head = [outcome.scenario.failure, f"{outcome.scenario.load:.1f}"]
        lines.append(head + ([f"run failed: {outcome.error}"] if outcome.error else [f"{outcome.ours:+.2f}", f"{outcome.partner:+.2f}"]))
    good = [outcome for outcome in outcomes if outcome.error is None]
    if good:
        lines.append(["mean", "", f"{sum(o.ours for o in good) / len(good):+.2f}", f"{sum(o.partner for o in good) / len(good):+.2f}"])
    widths = [max(len(line[i]) for line in lines if len(line) == 4 or i < len(line) - 1) for i in range(4)]
    table = "\n".join("  ".join(cell.ljust(widths[i]) if i < len(line) - 1 else cell for i, cell in enumerate(line)) for line in lines)
    return f"practice world {world}: AS ids are stand-ins, not game seats\n{table}"


def settle_check_block(wasm: Path, ids: str, world: Path) -> str:
    program_path = os.path.relpath(wasm, world.parent)
    argv = [str(ROOT / "target/release/a4_settle_check"), "--wasm", str(wasm), "--world-block", ids, "--program-path", program_path]
    try:
        done = subprocess.run(argv, capture_output=True, text=True)
    except OSError as error:
        raise RunError(f"cannot start a4_settle_check: {error}") from error
    if done.returncode != 0:
        lines = done.stderr.strip().splitlines()
        raise RunError(lines[-1] if lines else f"a4_settle_check exited with status {done.returncode}")
    return done.stdout


def main(argv=None, runner=run, block_for=settle_check_block) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--wasm", type=Path, required=True)
    ap.add_argument("--ids", required=True, help="comma-separated AS ids, one per party, for the world block")
    ap.add_argument("--as", dest="seat", type=int, required=True)
    ap.add_argument("--partner", type=int, required=True)
    ap.add_argument("--world", type=Path, default=ROOT / "worlds/practice/full.toml")
    ap.add_argument("--program", type=Path, default=ROOT / "submission/switch.wasm")
    ap.add_argument("--sim", type=Path, default=ROOT / "target/release/competitive_net_sim")
    args = ap.parse_args(argv)
    try:
        block = block_for(args.wasm, args.ids, args.world)
        outcomes = sweep(args.world, block, program=args.program, seat=args.seat, partner=args.partner, sim=args.sim, runner=runner)
    except (RunError, ValueError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(render(outcomes, args.world, args.seat, args.partner))
    return 1 if any(outcome.error for outcome in outcomes) else 0


if __name__ == "__main__":
    sys.exit(main())
