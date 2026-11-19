# Write a variant of a world file with an extra agreement, and run the kit
# simulator on it, returning each AS's utility.
import json
import subprocess
import tempfile
import tomllib
from pathlib import Path


class RunError(Exception):
    """A simulator run failed; the message is the last line of its stderr."""


def agreement_pairs(world_text: str) -> set[frozenset[int]]:
    tables = tomllib.loads(world_text).get("a4", {}).get("agreement", [])
    return {frozenset(table["parties"]) if "parties" in table else frozenset({table["a"], table["b"]}) for table in tables}


def with_block(world_text: str, block: str) -> str:
    existing = agreement_pairs(world_text)
    for parties in agreement_pairs(block):
        if parties in existing:
            raise ValueError(f"world already has an agreement between ASes {sorted(parties)}")
    return world_text.rstrip("\n") + "\n\n" + block


def write_variant(world: Path, text: str, tag: str) -> Path:
    path = world.parent / f".sweep-{tag}.toml"
    path.write_text(text)
    return path


def utilities(statements: list[dict]) -> dict[int, float]:
    return {statement["as_id"]: statement["utility"] for statement in statements}


def run(world: Path, *, program: Path, seat: int, failures: Path | None, load_scale: float, sim: Path) -> dict[int, float]:
    with tempfile.NamedTemporaryFile(suffix=".json") as out:
        argv = [str(sim), "run-a4", str(world), "--json", out.name, "--load-scale", str(load_scale), "--program", str(program), "--as", str(seat)]
        if failures is not None:
            argv += ["--failures", str(failures)]
        try:
            done = subprocess.run(argv, capture_output=True, text=True)
        except OSError as error:
            raise RunError(f"cannot start {sim}: {error}") from error
        if done.returncode != 0:
            lines = done.stderr.strip().splitlines()
            raise RunError(lines[-1] if lines else f"{sim} exited with status {done.returncode}")
        return utilities(json.loads(Path(out.name).read_text()))
