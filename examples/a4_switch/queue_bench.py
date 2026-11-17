#!/usr/bin/env python3
"""Actual-WASM queue experiments with heterogeneous peers and offered loads.

This is local simulator tooling, never website automation. Run after
`make practice-programs`; also build examples/agreements/transit. A scenario
changes only AS 1's candidate: peer binaries are snapshotted and fixed across
variants. Statements retain absolute volumes, per-class rates and payments.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
SIM = ROOT / "target/release/competitive_net_sim"
STARTER = ROOT / "examples/a4_starter/target/wasm32-unknown-unknown/release/a4_starter.wasm"
FAILURE = ROOT / "worlds/practice/failures/landslide.toml"


def snapshot(path, out):
    data = path.read_bytes()
    out.write_bytes(data)
    return {"path": str(out), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def agreement(kind, a, b, price=0.0):
    template = {"peer": "peering", "transit": "transit", "backup": "backup"}[kind]
    wasm = ROOT / f"examples/agreements/{template}/target/wasm32-unknown-unknown/release/agreement_{template}.wasm"
    if not wasm.is_file():
        raise FileNotFoundError(f"Build {wasm.parent.parent.parent.parent / 'Cargo.toml'} first")
    return (f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "{kind}"]]\n'
            f'program = "{wasm}"\nterms = {{ price = {price} }}\ncaps = [100000, 100000]\n')


def program_for(text, as_id, program):
    pattern = rf'(\[\[a4.as\]\]\nid = {as_id}\n.*?program = ")[^"]+("|$)'
    text, count = re.subn(pattern, lambda m: m[1] + str(program) + m[2], text, count=1, flags=re.S)
    assert count == 1, f"No AS {as_id}"
    return text


def scenarios(peer, starter):
    base = (ROOT / "worlds/practice/practice.toml").read_text().replace('"../../examples/', f'"{ROOT}/examples/')
    base = base.replace(str(STARTER), str(starter))
    # Explicit fixed FIFO and DRR neighbors; nobody has to speak our hello.
    base = program_for(base, 2, starter)
    base = program_for(base, 3, peer)
    base = program_for(base, 4, starter)
    yield "tier1", base, False
    yield "tier1-landslide", base, True
    peers = base + agreement("peer", 1, 2) + agreement("peer", 1, 3) + agreement("peer", 1, 4)
    yield "mixed-peers", peers, False
    yield "mixed-peers-landslide", peers, True
    # AS 1 buys transit from DRR AS 3, which peers with FIFO AS 5.
    buyer = base + agreement("transit", 1, 3, 0.2) + agreement("peer", 3, 5)
    yield "transit-buyer", buyer, False
    # FIFO AS 2 buys transit from us, and we peer with DRR AS 3 / FIFO AS 5.
    seller = base + agreement("transit", 2, 1, 0.2) + agreement("peer", 1, 3) + agreement("peer", 1, 5)
    yield "transit-seller", seller, False
    yield "backup-mixed-landslide", peers + agreement("backup", 1, 3), True
    # Congestion control: keep topology fixed and double Calls' offered rate.
    calls = re.sub(r'(\[\[a4.app\]\]\nid = \d+\nclass = 3\nrate_mbps = )([\d.]+)',
                   lambda m: m[1] + str(float(m[2]) * 2), peers)
    assert calls != peers
    yield "calls-heavy-mixed-peers", calls, False


def tune_variants(out, source):
    """Build queue-only source copies, never mutate the submission checkout."""
    variants = {}
    # Caps for a normal 12,500-B port. Upgrade capacity goes to bulk queues.
    for name, caps, weights in [
        ("balanced12", [1, 1, 2, 4, 4], [1, 1]),
        ("calls12", [1, 1, 3, 3, 4], [1, 1]),
        ("video12", [1, 1, 2, 3, 5], [1, 2]),
    ]:
        crate = out / name
        (crate / "src").mkdir(parents=True, exist_ok=True)
        for path in source.glob("*.rs"):
            shutil.copyfile(path, crate / "src" / path.name)
        manifest = (HERE / "Cargo.toml").read_text().replace('name = "a4_switch"', f'name = "queue_{name}"')
        manifest = manifest.replace('path = "../../switch_program_sdk"', f'path = "{ROOT / "switch_program_sdk"}"')
        (crate / "Cargo.toml").write_text(manifest)
        lock = (HERE / "Cargo.lock").read_text().replace('name = "a4_switch"', f'name = "queue_{name}"')
        (crate / "Cargo.lock").write_text(lock)
        queues = (crate / "src/queues.rs").read_text()
        start = queues.index("pub fn specs(")
        queues = queues[:start] + f'''pub fn specs(queue_bytes: u64) -> Vec<QueueSpec> {{
    let extra = ((queue_bytes / 1000).saturating_sub(12)).min(u32::MAX as u64 - 12) as u32;
    vec![QueueSpec::new({caps[0]}).weight(u32::MAX),
         QueueSpec::new({caps[1]}).weight(u32::MAX),
         QueueSpec::new({caps[2]}).weight(u32::MAX),
         QueueSpec::new({caps[3]} + extra / 2).weight({weights[0]}),
         QueueSpec::new({caps[4]} + extra - extra / 2).weight({weights[1]})]
}}
'''
        (crate / "src/queues.rs").write_text(queues)
        subprocess.run(["cargo", "build", "--locked", "--offline", "--release", "--target", "wasm32-unknown-unknown",
                        "--manifest-path", str(crate / "Cargo.toml"), "--target-dir", str(out / "build")],
                       cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
        variants[name] = out / f"{name}.wasm"
        shutil.copyfile(out / f"build/wasm32-unknown-unknown/release/queue_{name}.wasm", variants[name])
    return variants


def run(name, text, failure, load, program, out, sim=SIM):
    folder = out / name
    folder.mkdir(parents=True, exist_ok=True)
    world = folder / "world.toml"
    statement = folder / "statement.json"
    world.write_text(text)
    cmd = [str(sim), "run-a4", str(world), "--as", "1", "--program", str(program),
           "--load-scale", str(load), "--json", str(statement)]
    if failure:
        cmd += ["--failures", str(FAILURE)]
    result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=180)
    (folder / "run.log").write_text(result.stdout + result.stderr)
    if result.returncode or "; 0 programs stopped" not in result.stdout:
        raise RuntimeError(f"Simulation failed: {folder / 'run.log'}")
    statements = json.loads(statement.read_text())
    for row in statements:
        assert not row["policy_failed"] and not row["routes_unsettled"] and not row["failed"], row
        assert math.isfinite(row["utility"]), row
        for klass, mb in row["on_time_mb"].items():
            # Offered delivery to a specific destination is estimated from
            # uniform splitting; Poisson draws can exceed that estimate.
            assert math.isfinite(mb) and mb >= 0 and row["offered_mb"][klass] >= 0, row
        # Transfers conserve money, even when the customer gets poor delivery.
        for payer, amount in row["paid_by"].items():
            partner = next(s for s in statements if s["as_id"] == int(payer))
            assert abs(partner["paid_to"][str(row["as_id"])] - amount) < 1e-6
    own = next(s for s in statements if s["as_id"] == 1)
    return {key: own[key] for key in ("utility", "tier1_fee", "homes", "companies", "q",
                                     "offered_mb", "on_time_mb", "paid_to", "paid_by")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, default=ROOT / "submission/switch.wasm")
    parser.add_argument("--baseline", type=Path, default=STARTER)
    parser.add_argument("--peer", type=Path, help="Fixed DRR peer binary; defaults to the candidate snapshot")
    parser.add_argument("--out", type=Path, default=HERE / "target/queue-bench")
    parser.add_argument("--loads", default="0.5,1,1.5,2")
    parser.add_argument("--seeds", default="0", help="Comma-separated workload seeds")
    parser.add_argument("--cases", help="Comma-separated scenario subset")
    parser.add_argument("--tune", action="store_true", help="Also build queue-only variants from a source snapshot")
    parser.add_argument("--source", type=Path, default=HERE / "src", help="Source snapshot for --tune")
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    peer = (args.peer or args.candidate).resolve()
    programs = {"baseline": args.baseline.resolve(), "candidate": args.candidate.resolve()}
    metadata = {name: snapshot(path, out / f"{name}.wasm") for name, path in programs.items()}
    metadata["fixed_peer"] = snapshot(peer, out / "peer.wasm")
    metadata["starter"] = snapshot(STARTER, out / "starter.wasm")
    programs = {name: Path(data["path"]) for name, data in metadata.items() if name in programs}
    # Other agents may rebuild the simulator while a sweep is running.
    sim = out / "simulator"
    shutil.copy2(SIM, sim)
    metadata["simulator"] = {"path": str(sim), "sha256": hashlib.sha256(sim.read_bytes()).hexdigest()}
    if args.tune:
        source = out / "source"
        source.mkdir(exist_ok=True)
        for path in args.source.glob("*.rs"):
            shutil.copyfile(path, source / path.name)
        programs.update(tune_variants(out, source))
        for name, path in programs.items():
            if name not in metadata:
                data = path.read_bytes()
                metadata[name] = {"path": str(path), "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    (out / "artifacts.json").write_text(json.dumps(metadata, indent=2) + "\n")
    results = []
    selected = set(args.cases.split(",")) if args.cases else None
    cases = list(scenarios(out / "peer.wasm", out / "starter.wasm"))
    if selected and selected - {name for name, *_ in cases}:
        parser.error(f"Unknown cases: {selected - {name for name, *_ in cases}}")
    for case, world, failure in cases:
        if selected and case not in selected:
            continue
        for seed in map(int, args.seeds.split(",")):
            seeded, replacements = re.subn(r'(?m)^seed = \d+$', f'seed = {seed}', world, count=1)
            assert replacements == 1
            for load in map(float, args.loads.split(",")):
                for variant, program in programs.items():
                    metrics = run(f"{case}-seed{seed}-{load:g}-{variant}", seeded, failure, load, program, out, sim)
                    results.append({"case": case, "seed": seed, "load": load, "variant": variant, **metrics})
                    (out / "summary.json").write_text(json.dumps(results, indent=2) + "\n")
                    print(f"{case} seed={seed} load={load:g} {variant}: utility={metrics['utility']:.2f} "
                          f"Zoom q={metrics['q'].get('Zoom', 0):.4f}", flush=True)
    print(f"Validated {len(results)} runs. Results: {out / 'summary.json'}")


if __name__ == "__main__":
    main()
