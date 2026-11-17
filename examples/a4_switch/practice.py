#!/usr/bin/env python3
"""Compare AS 1's A4 starting point with the supplied starter, offline.

Run `make practice` to build prerequisites first. Full statements and logs
are retained under this example's ignored target/practice directory.
"""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "examples/a4_switch/target/practice"
SIM = ROOT / "target/release/competitive_net_sim"
CANDIDATE = ROOT / "submission/switch.wasm"
STARTER = ROOT / "examples/a4_starter/target/wasm32-unknown-unknown/release/a4_starter.wasm"
LANDSLIDE = ROOT / "worlds/practice/failures/landslide.toml"


def agreement(kind, a, b):
    template = "peering" if kind == "peer" else "backup"
    wasm = ROOT / f"examples/agreements/{template}/target/wasm32-unknown-unknown/release/agreement_{template}.wasm"
    return (f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "{kind}"]]\n'
            f'program = "{wasm}"\nterms = {{}}\ncaps = [1000, 1000]\n')


def world(name):
    text = (ROOT / f"worlds/practice/{name}.toml").read_text()
    return text.replace('"../../examples/', f'"{ROOT}/examples/')


def scenarios():
    for name in ("practice", "full"):
        for failure in (False, True):
            yield f"{name}-tier1-{'landslide' if failure else 'healthy'}", world(name), failure
    peers = world("practice") + agreement("peer", 1, 3) + agreement("peer", 1, 4)
    yield "practice-peers-healthy", peers, False
    yield "practice-peers-landslide", peers, True

    # Backup sellers must implement the forwarding promise. Keep AS 3 on
    # our program in BOTH variants, varying only the buyer AS 1.
    backup = world("practice") + agreement("backup", 1, 3)
    section = backup.index("[[a4.as]]\nid = 3\n")
    at = backup.index(str(STARTER), section)
    backup = backup[:at] + str(CANDIDATE) + backup[at + len(str(STARTER)):]
    yield "practice-backup-landslide", backup, True

    # The API guide's microwave plus far-port buffer upgrade and peerings.
    microwave = world("full") + '\n[[switch]]\nid = 15\nas_id = 1\nqueue_capacity_bytes = 25000\n'
    microwave += '\n[[link]]\na = 11\nb = 15\ncapacity_mbps = 5\nlatency_us = 12000\n'
    for hub in (171, 181, 191, 201, 132, 142, 152, 162):
        microwave += f'\n[[link]]\na = 15\nb = {hub}\ncapacity_mbps = 20\nlatency_us = 1000\n'
    microwave += agreement("peer", 1, 17) + agreement("peer", 1, 13)
    yield "full-microwave-healthy", microwave, False


def run(name, text, failure, program, variant):
    path = OUT / f"{name}.toml"
    path.write_text(text)
    statement = OUT / f"{name}-{variant}.json"
    cmd = [str(SIM), "run-a4", str(path), "--program", str(program), "--as", "1", "--json", str(statement)]
    if failure:
        cmd += ["--failures", str(LANDSLIDE)]
    result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=120)
    log = OUT / f"{name}-{variant}.log"
    log.write_text(result.stdout + result.stderr)
    if result.returncode or "; 0 programs stopped" not in result.stdout:
        raise RuntimeError(f"{name}/{variant} failed; see {log}")
    rows = json.loads(statement.read_text())
    assert all(not s["policy_failed"] and not s["routes_unsettled"] and not s["failed"] for s in rows), log
    row = next(s for s in rows if s["as_id"] == 1)
    offered = sum(row["offered_mb"].values())
    return {
        "utility": row["utility"],
        "home_on_time_pct": 100 * sum(row["on_time_mb"].values()) / offered if offered else 0,
        "calls_q": row["q"].get("Calls", row["q"].get("Zoom")),
        "tier1_fee": row["tier1_fee"],
    }


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    metadata = {"candidate_sha256": hashlib.sha256(CANDIDATE.read_bytes()).hexdigest(),
                "candidate_bytes": CANDIDATE.stat().st_size}
    (OUT / "artifact.json").write_text(json.dumps(metadata, indent=2) + "\n")
    results = []
    for name, text, failure in scenarios():
        baseline = run(name, text, failure, STARTER, "starter")
        candidate = run(name, text, failure, CANDIDATE, "candidate")
        row = {"scenario": name, "starter": baseline, "candidate": candidate}
        results.append(row)
        print(f"{name}: utility ${baseline['utility']:.2f} -> ${candidate['utility']:.2f}; "
              f"home on time {baseline['home_on_time_pct']:.1f}% -> {candidate['home_on_time_pct']:.1f}%", flush=True)
        (OUT / "summary.json").write_text(json.dumps(results, indent=2) + "\n")
    print(f"All {len(results) * 2} runs completed with no stopped programs or policy/settlement failures.")
    print(f"Results: {OUT / 'summary.json'}")


if __name__ == "__main__":
    main()
