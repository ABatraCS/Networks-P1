#!/usr/bin/env python3
"""Kit runs for mutual transit between AS 1 (our switch) and AS 3 (starter).

Every world keeps the peerings 1-2 and 3-4, so each side has a peer the
other cannot reach without the deal. Scenarios:

  base      the two peerings only
  peer13    plus free peering 1-3 (the plain alternative)
  mt-plain  plus mutual transit 1-3, our default switch (AS 1 listed first)
  mt        plus mutual transit 1-3, our switch built with A4_MUTUAL_TRANSIT=1:3
  mt-nocap  as mt, with a cap that never binds

`--only mt,mt-nocap` runs some scenarios; other arguments name worlds.

Seeds 0, 17, 42 x load 1.5, 2: six runs per world and scenario, printed per
run, never summed. Needs `make practice-programs` first. Output goes to the
ignored target/bench directory beside this file.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "target/bench"
SIM = ROOT / "target/release/competitive_net_sim"
REL = "target/wasm32-unknown-unknown/release"
PEERING = ROOT / f"examples/agreements/peering/{REL}/agreement_peering.wasm"
MUTUAL = HERE / f"{REL}/agreement_mutual_transit.wasm"
SEEDS, LOADS = (0, 17, 42), (1.5, 2.0)
TERMS = "{ price = 0.30, min_on_time = 0.90, refund = 10.0, min_mb = 5.0 }"


def cargo(manifest, target_dir=None, env=None):
    cmd = ["cargo", "build", "--offline", "--locked", "--release", "--target", "wasm32-unknown-unknown",
           "--manifest-path", str(manifest)]
    if target_dir:
        cmd += ["--target-dir", str(target_dir)]
    clean = {k: v for k, v in os.environ.items() if not k.startswith("A4_")}
    subprocess.run(cmd, check=True, env={**clean, **(env or {})})


def switches():
    """Our default switch and the mutual build, each in its own target dir."""
    manifest = ROOT / "examples/a4_switch/Cargo.toml"
    plain_dir, mutual_dir = OUT / "switch-plain", OUT / "switch-mutual"
    cargo(manifest, plain_dir)
    cargo(manifest, mutual_dir, {"A4_MUTUAL_TRANSIT": "1:3"})
    cargo(HERE / "Cargo.toml")
    return {name: d / "wasm32-unknown-unknown/release/a4_switch.wasm" for name, d in (("plain", plain_dir), ("mutual", mutual_dir))}


def peer(a, b):
    return (f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "peer"]]\n'
            f'program = "{PEERING}"\nterms = {{}}\ncaps = [1000, 1000]\n')


def mutual(a, b, cap=60):
    return (f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "transit"], [{b}, {a}, "transit"]]\n'
            f'program = "{MUTUAL}"\nterms = {TERMS}\ncaps = [{cap}, {cap}]\n')


def world(name, seed, extra):
    text = (ROOT / f"worlds/practice/{name}.toml").read_text()
    text = text.replace('"../../examples/', f'"{ROOT}/examples/')
    text = re.sub(r"(?m)^seed = \d+$", f"seed = {seed}", text, count=1)
    return text + peer(1, 2) + peer(3, 4) + extra


SCENARIOS = {
    "base": ("plain", ""),
    "peer13": ("plain", peer(1, 3)),
    "mt-plain": ("plain", mutual(1, 3)),
    "mt": ("mutual", mutual(1, 3)),
    # The same with a cap that never binds: what the rule itself would pay.
    "mt-nocap": ("mutual", mutual(1, 3, cap=100000)),
}


def run(name, scenario, seed, load, program):
    tag = f"{name}-{scenario}-s{seed}-l{load}"
    path = OUT / f"{tag}.toml"
    path.write_text(world(name, seed, SCENARIOS[scenario][1]))
    statement, settled = OUT / f"{tag}.json", OUT / f"{tag}.agreements.json"
    cmd = [str(SIM), "run-a4", str(path), "--program", str(program), "--as", "1",
           "--load-scale", str(load), "--json", str(statement), "--agreements-json", str(settled)]
    result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=600)
    (OUT / f"{tag}.log").write_text(result.stdout + result.stderr)
    if result.returncode:
        raise RuntimeError(f"{tag} failed; see {OUT / (tag + '.log')}")
    rows = {s["as_id"]: s for s in json.loads(statement.read_text())}
    assert all(not s["policy_failed"] and not s["routes_unsettled"] and not s["failed"] for s in rows.values()), tag
    deals = json.loads(settled.read_text())
    mt = [d for d in deals if sorted(d["parties"]) == [1, 3]]
    errors = [d.get("error") for d in deals if d.get("error")]
    assert not errors, (tag, errors)
    return {
        "as1": rows[1]["utility"], "as3": rows[3]["utility"],
        "as1_tier1": rows[1]["tier1_fee"], "as3_tier1": rows[3]["tier1_fee"],
        "pay_1_to_3": mt[0]["pay"][mt[0]["parties"].index(1)] if mt else 0.0,
    }


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    programs = switches()
    args = sys.argv[1:]
    only = list(SCENARIOS)
    if "--only" in args:
        i = args.index("--only")
        only = args[i + 1].split(",")
        args = args[:i] + args[i + 2:]
    worlds = args or ["practice", "full"]
    results = []
    for name in worlds:
        for seed in SEEDS:
            for load in LOADS:
                row = {"world": name, "seed": seed, "load": load}
                for scenario in only:
                    switch = SCENARIOS[scenario][0]
                    r = run(name, scenario, seed, load, programs[switch])
                    row.update({f"{scenario}.{k}": v for k, v in r.items()})
                results.append(row)
                print(json.dumps(row), flush=True)
    (OUT / f"results-{'-'.join(only)}.json").write_text(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
