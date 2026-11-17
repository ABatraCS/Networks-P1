#!/usr/bin/env python3
"""Offline, evidence-constrained Round 1 worlds; never contacts the game site."""
import argparse
import collections
import copy
import csv
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor

try:
    import toml
except ImportError:
    raise SystemExit("Install the Python 'toml' package (used to read/write world files).")

ROOT = Path(__file__).resolve().parents[2]
ROUND1_REV = "e69c860d722a9a4be24cd0de77ea9be447fc7c0f"
REL = {1: "customer", 2: "peer", 3: "provider", 4: "backup", 5: "tier1"}
CONTRACT = {"Amazon": 200, "Netflix": 600, "Zoom": 1600, "Jane Street": 800}


def run(cmd, **kwargs):
    return subprocess.run([str(x) for x in cmd], cwd=ROOT, check=True,
                          text=True, capture_output=True, **kwargs)


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def read_csv(path):
    with path.open() as stream:
        return list(csv.DictReader(stream))


def prepare_programs(out, program):
    """Build committed Round 1 source separately; never overwrite submission/."""
    run(["cargo", "build", "--offline", "--release", "--bin", "competitive_net_sim",
         "--example", "a4_round1_snapshot"])
    run(["cargo", "build", "--offline", "--release", "--manifest-path",
         "tools/a4_replay/Cargo.toml", "--bin", "a4_diary"])
    for crate in ("a4_starter", "a4_tier1", "settlements/peering", "settlements/transit"):
        run(["cargo", "build", "--offline", "--release", "--target", "wasm32-unknown-unknown",
             "--manifest-path", ROOT / "examples" / crate / "Cargo.toml"])
    if program:
        return program.resolve(), {"kind": "user-supplied candidate", "sha256": digest(program)}
    src = out / "historical-src"
    paths = run(["git", "ls-tree", "-r", "--name-only", ROUND1_REV, "examples/a4_switch",
                 "switch_program_sdk", "switch_program_types"]).stdout.splitlines()
    for name in paths:
        target = src / name
        target.parent.mkdir(parents=True, exist_ok=True)
        blob = subprocess.run(["git", "show", f"{ROUND1_REV}:{name}"], cwd=ROOT,
                              check=True, capture_output=True).stdout
        if not target.exists() or target.read_bytes() != blob:
            target.write_bytes(blob)
    env = dict(os.environ, A4_BUILD="11101941")
    run(["cargo", "build", "--offline", "--release", "--target", "wasm32-unknown-unknown",
         "--manifest-path", src / "examples/a4_switch/Cargo.toml",
         "--target-dir", out / "historical-build"], env=env)
    wasm = out / "historical-build/wasm32-unknown-unknown/release/a4_switch.wasm"
    return wasm, {"kind": "rebuilt committed Round 1 source; uploaded binary hash unavailable",
                  "revision": ROUND1_REV, "build_tag": 11101941, "sha256": digest(wasm)}


def observations(source, out):
    observed = {}
    for w in range(1, 5):
        dest = out / "observed" / f"w{w}"
        log = source / f"log-w{w}-r1.log"
        statement = source / f"statement-w{w}-r1.json"
        result = run([ROOT / "tools/a4_replay/target/release/a4_diary", "--log", log, "--out", dest])
        (dest / "decode.txt").write_text(result.stdout + result.stderr)
        diary = read_csv(dest / "diary.csv")
        if any(r["record"] in ("full", "log_full", "cut") for r in diary):
            raise ValueError(f"W{w}: incomplete log; cannot assume the border inventory is complete")
        ports = read_csv(dest / "ports.csv")
        routes = read_csv(dest / "routes_offered.csv")
        st = json.loads(statement.read_text())
        relations = {}
        for p in ports:
            if p["rel"] != "tier1":
                peer = int(p["peer_as"])
                if peer in relations and relations[peer] != p["rel"]:
                    raise ValueError("multiple relationships need explicit agreement handling")
                relations[peer] = p["rel"]
        # Local observations only: status records duplicate another switch's news.
        events = [r for r in diary if r["record"] == "link" and not r["origin"]]
        observed[w] = dict(statement=st, ports=ports, routes=routes, relations=relations,
                           events=events, switches=sorted({int(r["switch"]) for r in diary
                                                          if r["record"] == "header"}),
                           headers=[r["detail"] for r in diary if r["record"] == "header"],
                           last_record_ms=max(int(r["t_ms"]) for r in diary),
                           coverage=read_csv(dest / "coverage.csv"),
                           remote_link_down_samples=[r for r in read_csv(dest / "drop_causes.csv")
                               if r["reason"] == "link_down" and int(r["d_count"]) > 0
                               and int(r["drop_as"]) != st["as_id"]],
                           source_sha256={log.name: digest(log), statement.name: digest(statement)})
    return observed


def agreement(kind, a, b, price=0):
    template = "peering" if kind == "peer" else "transit"
    return dict(parties=[a, b], links=[[a, b, kind]],
                program=str(ROOT / f"examples/agreements/{template}/target/wasm32-unknown-unknown/release/agreement_{template}.wasm"),
                terms={} if kind == "peer" else {"price": price}, caps=[1_000_000, 1_000_000])


def make_world(base, obs, program, background, seed, transit_price, peer_program=None):
    world = copy.deepcopy(base)
    seat = obs["statement"]["as_id"]
    world["world"].update(name=f"round1-as{seat}-{background}", seed=seed)
    for row in world["a4"]["as"]:
        row["program"] = str(program if row["id"] == seat else (peer_program or
                             (ROOT / "worlds/practice" / row["program"]).resolve()))
    world["a4"]["tier1_program"] = str((ROOT / "worlds/practice" / world["a4"]["tier1_program"]).resolve())
    agreements = []
    for peer, rel in sorted(obs["relations"].items()):
        if rel == "peer":
            agreements.append(agreement("peer", seat, peer))
        elif rel == "customer":
            agreements.append(agreement("transit", peer, seat, transit_price))
        elif rel == "provider":
            agreements.append(agreement("transit", seat, peer, transit_price))
        else:
            raise ValueError(f"unsupported observed relationship {rel}")
    if background == "mesh":
        for a in range(1, 33):
            for b in range(a + 1, 33):
                if seat not in (a, b) and ((a - 1) // 4 - (b - 1) // 4) % 8 in (0, 1, 7):
                    agreements.append(agreement("peer", a, b))
    world["a4"]["agreement"] = agreements
    active = {frozenset(g["parties"]) for g in agreements}
    owners = {s["id"]: s["as_id"] for s in world["switch"]}
    # Website ports are compacted to active agreements. Retain the original
    # link order, which gives precisely the logged own-port numbers.
    world["link"] = [l for l in world["link"] if owners[l["a"]] == owners[l["b"]]
                     or 100 in (owners[l["a"]], owners[l["b"]])
                     or frozenset((owners[l["a"]], owners[l["b"]])) in active]
    return world


def link_ports(world):
    next_port = collections.Counter()
    result = {}
    for link in world["link"]:
        a, b = link["a"], link["b"]
        result[a, next_port[a]] = b
        result[b, next_port[b]] = a
        next_port[a] += 1
        next_port[b] += 1
    return result


def failure_schedule(world, obs, mode):
    """Detector timestamps constrain guesses; they are not physical truth."""
    ports = link_ports(world)
    owners = {s["id"]: s["as_id"] for s in world["switch"]}
    failures, evidence, seen = [], [], set()
    if mode != "none":
        for event in obs["events"]:
            if event["state"] != "down":
                continue
            sw, port = int(event["switch"]), int(event["port"])
            other = ports[sw, port]
            pair = tuple(sorted((sw, other)))
            if pair in seen:
                continue
            seen.add(pair)
            recovery = next(r for r in obs["events"] if r["state"] == "up"
                            and r["switch"] == event["switch"] and r["port"] == event["port"]
                            and int(r["t_ms"]) > int(event["t_ms"]))
            crossing = event["cause"] == "hello"
            down = round((int(event["t_ms"]) - (200 if crossing else 750)) / 100) * 100
            up = round((int(recovery["t_ms"]) - 10) / 100) * 100
            affected = {pair}
            if mode in ("grouped", "sampled"):
                if crossing:
                    seat = owners[sw]
                    mate = seat + 1 if seat % 2 else seat - 1
                    affected.add((10 * mate + 1, 10 * mate + 2))
                else:
                    # Hypothesis: the remote peer's whole port failed, not ours.
                    affected.update(tuple(sorted((l["a"], l["b"]))) for l in world["link"]
                                    if other in (l["a"], l["b"])
                                    and owners[l["a"]] != owners[l["b"]]
                                    and 100 not in (owners[l["a"]], owners[l["b"]]))
            for a, b in sorted(affected):
                failures.append(dict(link=[a, b], down_ms=down, up_ms=up))
            evidence.append(dict(link=list(pair), detected_down_ms=int(event["t_ms"]),
                                 detected_up_ms=int(recovery["t_ms"]), cause=event["cause"],
                                 estimated_down_ms=down, estimated_up_ms=up,
                                 confidence="inferred; congestion can also cause probe silence"))
    if mode == "sampled":
        # Trace replies identify the dropping switch, not its failed egress.
        # Crossing outages are only one explanation. Deliberately retain this
        # as a separate scenario, with coarse windows, not recovered truth.
        times = collections.defaultdict(list)
        for sample in obs.get("remote_link_down_samples", []):
            as_id, sw = int(sample["drop_as"]), int(sample["drop_switch"])
            if sw in (10 * as_id + 1, 10 * as_id + 2):
                times[as_id].append(int(sample["t_ms"]))
        for as_id, stamps in sorted(times.items()):
            pair = [10 * as_id + 1, 10 * as_id + 2]
            if any(f["link"] == pair for f in failures):
                continue
            down = max(0, (min(stamps) // 100) * 100 - 500)
            up = min(world["params"]["duration_ms"], ((max(stamps) + 99) // 100) * 100)
            failures.append(dict(link=pair, down_ms=down, up_ms=up))
            evidence.append(dict(link=pair, first_sample_report_ms=min(stamps),
                                 last_sample_report_ms=max(stamps), estimated_down_ms=down,
                                 estimated_up_ms=up, confidence="LOW: assumed crossing; 500 ms report window, no known physical boundaries"))
    return dict(schedule=dict(world=world["world"]["name"], seed=0,
                              recovery_budget_ms=1000, duration_ms=world["params"]["duration_ms"]),
                failure=failures), evidence


def validate_snapshot(path, obs):
    seat = obs["statement"]["as_id"]
    snapshot = json.loads(run([ROOT / "target/release/examples/a4_round1_snapshot", path, seat]).stdout)
    info = snapshot["info"]
    actual_ports = {(p["switch"], p["port"], p["peer_as"], REL[p["rel"]]) for p in info["borders"]}
    expected_ports = {(int(p["border_switch"]), int(p["port"]), int(p["peer_as"]), p["rel"]) for p in obs["ports"]}
    actual_routes = {(str(ipaddress.IPv4Address(r["addr"])) + "/" + str(r["len"]),
                      r["switch"], r["port"], REL[r["rel"]], tuple(r["as_path"])) for r in info["routes"]}
    expected_routes = {(r["prefix"], int(r["border_switch"]), int(r["port"]), r["rel"],
                        tuple(map(int, re.findall(r"\d+", r["as_path"])))) for r in obs["routes"]}
    checks = dict(switches=sorted(info["switches"]) == obs["switches"],
                  borders=actual_ports == expected_ports, routes=actual_routes == expected_routes,
                  queue_bytes={info["queue_bytes"]} == {int(p["queue_bytes"]) for p in obs["ports"]},
                  settled=snapshot["routes_settled"], policies_ok=not snapshot["policy_failures"])
    save(path.with_suffix(".snapshot.json"), snapshot)
    if not all(checks.values()):
        raise ValueError(f"{path.name}: snapshot mismatch {checks}; ports extra {actual_ports - expected_ports}; missing {expected_ports - actual_ports}")
    return checks


def compare(observed, simulated):
    values = {}
    for key in ("utility", "value", "tier1_fee", "tier1_mb"):
        values[key] = dict(observed=observed[key], simulated=simulated[key],
                           delta=simulated[key] - observed[key])
    for group in ("offered_mb", "on_time_mb", "homes", "companies", "q"):
        for key, val in observed[group].items():
            actual = simulated[group].get(key, 0)
            values[f"{group}.{key}"] = dict(observed=val, simulated=actual, delta=actual - val)
    # Diagnostics holding unknown competitors and terms fixed at observed
    # outcomes. These are conditional proxies, never a counterfactual score.
    company_proxy = 0
    for company, contract in CONTRACT.items():
        q, payment = observed["q"][company], observed["companies"][company]
        if payment <= 0:
            company_proxy = None
            break
        other_q2 = q * q * (contract / payment - 1)
        sq = simulated["q"][company] ** 2
        company_proxy += contract * sq / (sq + other_q2) if sq + other_q2 else contract / 4
    net_observed = sum(observed["paid_by"].values()) - sum(observed["paid_to"].values())
    net_simulated = sum(simulated["paid_by"].values()) - sum(simulated["paid_to"].values())
    return dict(metrics=values,
                utility_at_observed_settlement=simulated["utility"] - net_simulated + net_observed,
                utility_at_observed_settlement_and_competitor_q=(None if company_proxy is None else
                    sum(simulated["homes"].values()) + company_proxy - simulated["tier1_fee"] + net_observed))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--input", type=Path, default=ROOT / "runs/a4-r1")
    p.add_argument("--out", type=Path, default=ROOT / "target/round1-reconstruction")
    p.add_argument("--program", type=Path, help="candidate instead of rebuilt Round 1 source")
    p.add_argument("--peer-program", type=Path, help="hypothetical program for all other ASes (default: supplied starter)")
    p.add_argument("--background", nargs="+", choices=["mesh", "sparse"], default=["mesh", "sparse"])
    p.add_argument("--failures", nargs="+", choices=["isolated", "grouped", "sampled", "none"], default=["isolated"])
    p.add_argument("--seeds", nargs="+", type=int, default=[0])
    p.add_argument("--worlds", nargs="+", type=int, choices=range(1, 5), default=[1, 2, 3, 4])
    p.add_argument("--transit-price", type=float, default=0, help="UNKNOWN W4 $/Mb; default zero, see conditional utilities")
    p.add_argument("--run", action="store_true", help="run traffic and write comparison.json/csv")
    p.add_argument("--replay", action="store_true", help="retain large simulated .simlog files")
    p.add_argument("--jobs", type=int, default=2)
    args = p.parse_args()
    if args.jobs < 1 or any(s < 0 or s >= 2**64 for s in args.seeds):
        p.error("jobs must be positive and seeds must be unsigned 64-bit integers")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    print("Building offline tools and isolated Round 1 program...", flush=True)
    program, provenance = prepare_programs(out, args.program)
    peer_program = args.peer_program.resolve() if args.peer_program else None
    obs = observations(args.input.resolve(), out)
    save(out / "evidence.json", obs)
    base_path = ROOT / "worlds/practice/full.toml"
    base = toml.load(base_path)
    jobs, manifest = [], dict(program=provenance, program_path=str(program),
                              base_sha256=digest(base_path), rules_sha256=digest(ROOT / "rules.json"),
                              rules_provisional=json.loads((ROOT / "rules.json").read_text())["provisional"],
                              duration_ms=base["params"]["duration_ms"], mb_scale=base["a4"]["mb_scale"],
                              transit_price_assumption=args.transit_price,
                              binary_sha256={str(f): digest(f) for f in [
                                  ROOT / "target/release/competitive_net_sim",
                                  ROOT / "target/release/examples/a4_round1_snapshot",
                                  ROOT / "tools/a4_replay/target/release/a4_diary",
                                  peer_program or ROOT / "examples/a4_starter/target/wasm32-unknown-unknown/release/a4_starter.wasm",
                                  ROOT / "examples/a4_tier1/target/wasm32-unknown-unknown/release/a4_tier1.wasm",
                                  ROOT / "examples/agreements/peering/target/wasm32-unknown-unknown/release/agreement_peering.wasm",
                                  ROOT / "examples/agreements/transit/target/wasm32-unknown-unknown/release/agreement_transit.wasm"]},
                              scenarios=[])
    for w in args.worlds:
        for background in args.background:
            for seed in args.seeds:
                for mode in args.failures:
                    name = f"w{w}-{background}-{mode}-seed{seed}"
                    world = make_world(base, obs[w], program, background, seed, args.transit_price, peer_program)
                    failures, evidence = failure_schedule(world, obs[w], mode)
                    wp, fp = out / f"{name}.toml", out / f"{name}.failures.toml"
                    wp.write_text(toml.dumps(world)); fp.write_text(toml.dumps(failures))
                    checks = validate_snapshot(wp, obs[w])
                    row = dict(name=name, world=w, seat=obs[w]["statement"]["as_id"], seed=seed,
                               background=background, failure_mode=mode, estimated_failures=evidence,
                               checks=checks, world_file=str(wp), failures_file=str(fp),
                               world_sha256=digest(wp), failures_sha256=digest(fp))
                    manifest["scenarios"].append(row)
                    jobs.append(row)
                    print(f"{name}: actual simulator ports/routes match Round 1", flush=True)
    save(out / "manifest.json", manifest)
    if not args.run:
        return

    def simulate(row):
        name = row["name"]
        cmd = [ROOT / "target/release/competitive_net_sim", "run-a4", row["world_file"],
               "--failures", row["failures_file"], "--json", out / f"{name}.statement.json"]
        if args.replay:
            cmd.extend(["--log", out / f"{name}.simlog"])
        result = run(cmd)
        (out / f"{name}.txt").write_text(result.stdout + result.stderr)
        if "0 programs stopped" not in result.stdout:
            raise ValueError(f"{name}: a switch program stopped; inspect output")
        statements = json.loads((out / f"{name}.statement.json").read_text())
        if any(s["routes_unsettled"] or s["policy_failed"] or s["failed"] for s in statements):
            raise ValueError(f"{name}: policy/routing/settlement failure")
        ours = next(s for s in statements if s["as_id"] == row["seat"])
        result = dict(name=name, world=row["world"], **compare(obs[row["world"]]["statement"], ours))
        print(f"{name}: utility {ours['utility']:.2f}, observed {obs[row['world']]['statement']['utility']:.2f}", flush=True)
        return result

    with ThreadPoolExecutor(args.jobs) as pool:
        results = list(pool.map(simulate, jobs))
    save(out / "comparison.json", results)
    with (out / "comparison.csv").open("w") as stream:
        writer = csv.writer(stream)
        writer.writerow(["scenario", "metric", "observed", "simulated", "delta"])
        for row in results:
            for metric, value in row["metrics"].items():
                writer.writerow([row["name"], metric, value["observed"], value["simulated"], value["delta"]])
    print(f"Results: {out / 'comparison.json'}", flush=True)


if __name__ == "__main__":
    main()
