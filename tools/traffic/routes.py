"""Route exposure from saved diaries and the repository's native export policy.

No website access, invented remote routes, or automatic routing-policy changes.
The diary's routes_offered.csv contains A4InfoW.routes (post-rank selections),
not the complete set of alternatives offered to rank or observed announcements.
"""
import csv
import hashlib
import json
import subprocess
from pathlib import Path

from tools.money import diary, inputs

ROOT = Path(__file__).resolve().parents[2]
EVALUATOR = ROOT / "target/release/a4_export_audit"
BUILD = "cargo build --locked --release --no-default-features --bin a4_export_audit"
REL = {"own": 0, "customer": 1, "peer": 2, "provider": 3, "backup": 4, "tier1": 5, "none": 255}
POLICY = ROOT / "examples/a4_switch/src/policy.rs"
POLICY_RULES = ROOT / "examples/a4_switch/src/policy_rules.rs"


def evaluate(queries):
    if not EVALUATOR.is_file():
        raise ValueError(f"Export evaluator missing. Run: {BUILD}")
    result = subprocess.run([str(EVALUATOR)], input=json.dumps(queries), text=True, capture_output=True, timeout=30)
    if result.returncode:
        raise ValueError(f"Export evaluator failed: {result.stderr[-500:]}")
    data = json.loads(result.stdout)
    if data["policy_source"] != POLICY.read_text() or data["rules_source"] != POLICY_RULES.read_text():
        raise ValueError(f"Export evaluator is stale after a source change. Run: {BUILD}")
    if len(data["results"]) != len(queries):
        raise ValueError("Export evaluator returned an incomplete result")
    return data["results"]


def read_csv(path):
    with path.open(newline="") as handle:
        return list(csv.DictReader(handle))


def selected_routes(directory, our_as):
    """Deduplicate multiple prefixes/exits/logging switches without inventing missing routes."""
    grouped = {}
    for row in read_csv(directory / "routes_offered.csv"):
        path = [int(n) for n in row["as_path"].split()]
        rel = row["rel"]
        if rel not in REL or rel in ("tier1", "backup") or not path:
            continue
        dest = path[-1]
        key = (dest, path[0], rel, tuple(path))
        grouped.setdefault(key, {"dest": dest, "neighbour": path[0], "rel": rel,
                                 "as_path": path, "prefixes": set()})["prefixes"].add(row["prefix"])
    routes = [{**r, "prefixes": sorted(r["prefixes"])} for _, r in sorted(grouped.items())]
    # A4 owns its own destination by construction; distinguish this from logged rows.
    routes.insert(0, {"dest": our_as, "neighbour": our_as, "rel": "own", "as_path": [],
                      "prefixes": [], "basis": "own AS by definition"})
    roles = {}
    for row in read_csv(directory / "ports.csv"):
        peer, rel = int(row["peer_as"]), row["rel"]
        if rel in ("peer", "customer", "provider", "backup"):
            roles.setdefault(peer, set()).add(rel)
    roles = {peer: sorted(values) for peer, values in roles.items()}
    notes = ["Logged selected routes may be incomplete; an absent destination is unknown, not proof of no route."]
    snapshot_path = directory / "route_snapshot.csv"
    if snapshot_path.is_file():
        snapshots = read_csv(snapshot_path)
        if snapshots:
            notes = [
                f"Selected-route snapshot {r['status']}: {r['decoded_routes']} of {r['total_routes']} routes saved; "
                f"{r['omitted_routes']} omitted by the switch. Border ports: {r['decoded_ports']} of {r['total_ports']} saved."
                for r in snapshots
            ]
            notes.append("These are post-policy selections; rejected offers and later forwarding changes are not included.")
    if (directory / "coverage.csv").is_file():
        if any(r["kind"] == "routes_offered" and int(r["omitted"]) > 0 for r in read_csv(directory / "coverage.csv")):
            notes.append("The diary explicitly reports omitted route records.")
    for dest in {r["dest"] for r in routes}:
        if sum(r["dest"] == dest for r in routes) > 1:
            notes.append(f"AS {dest} has conflicting recorded selections; shown separately, not resolved.")
    return routes, roles, notes


def decode(log):
    if log is None or not diary.DECODER.is_file():
        raise ValueError("No saved switch log or a4_diary decoder; selected routes are unknown.")
    out = diary.CACHE / hashlib.sha256(log.read_bytes()).hexdigest()[:16]
    if not all((out / name).is_file() for name in ("routes_offered.csv", "ports.csv", "route_snapshot.csv")):
        result = subprocess.run([str(diary.DECODER), "--log", str(log), "--out", str(out)], capture_output=True, text=True, timeout=30)
        if result.returncode:
            raise ValueError(f"Diary decode failed: {result.stderr[-300:]}")
    return out


def agreement_links(state, world, round_number):
    """All legs, including chains; open files are displayed but never called active."""
    rows = []
    for a in state.get("agreements", []):
        if str(a["world"]) != str(world):
            continue
        first, last = a["rounds"]
        active = first <= round_number <= last and (a.get("ends_before") is None or round_number < a["ends_before"])
        # Declining renewal does not cancel the signed term.
        rows.append({"id": a["id"], "source": "old form", "buyer": a["a"], "seller": a["b"],
                     "kind": a["kind"], "active": active, "status": "in term" if active else "outside term"})
    for a in state.get("agreement_files", []):
        if str(a["world"]) != str(world):
            continue
        aliases = dict(zip(a.get("parties_as_written", []), [p["team"] for p in a.get("parties", [])]))
        term = a.get("in_force")
        active = a.get("status") == "signed" and bool(term) and term[0] <= round_number <= term[1]
        for buyer, seller, kind in a.get("links") or []:
            rows.append({"id": a["id"], "source": "file", "buyer": aliases.get(buyer, buyer),
                         "seller": aliases.get(seller, seller), "kind": kind,
                         "active": active, "status": a.get("status"), "in_force": term})
    return rows


def scenarios(our_as, routes, roles, candidates):
    queries, positions, reports = [], [], {}
    # Multiple ordinary roles on one border cannot be interpreted as mutual transit.
    def main_role(values):
        ordinary = [r for r in values if r in ("customer", "peer", "provider")]
        return ordinary[0] if len(ordinary) == 1 else ("backup" if values == ["backup"] else None)

    for peer in sorted(candidates):
        variants = {}
        recorded = main_role(roles.get(peer, []))
        for mode in ("recorded", "provider", "customer", "peer", "backup", "none"):
            role = recorded if mode == "recorded" else mode
            variant = {"role": role, "exports": [], "onward": []}
            variants[mode] = variant
            if role is None:
                variant["error"] = "No unambiguous recorded role for this neighbour. Choose an explicit what-if role."
                continue
            for route in routes:
                learned = route["neighbour"] == peer and route["rel"] != "own"
                route_rel = role if learned else route["rel"]
                # Removing ordinary connectivity removes its learned-route evidence in this fixed-selection view.
                if learned and role in ("none", "backup"):
                    continue
                destinations = [(peer, role, "exports")]
                if learned:
                    destinations += [(to, main_role(values), "onward") for to, values in sorted(roles.items()) if to != peer]
                for to, to_rel, section in destinations:
                    item = {**route, "effective_rel": route_rel, "to": to, "to_rel": to_rel}
                    variant[section].append(item)
                    if to_rel is None:
                        item["error"] = "Conflicting recipient roles; export unknown."
                        continue
                    queries.append({"as_id": our_as, "dest": route["dest"], "to": to,
                                    "to_rel": REL[to_rel], "route": {"neighbour": route["neighbour"],
                                    "rel": REL[route_rel], "as_path": route["as_path"]}})
                    positions.append(item)
        reports[str(peer)] = variants
    if queries:
        for item, result in zip(positions, evaluate(queries)):
            item.update(result)
            item["difference"] = "extra export" if result["current"] and not result["usual"] else (
                "restricted" if result["usual"] and not result["current"] else "same")
    return reports


def build(roots, log_roots=()):
    state_path = next((Path(root) / "state.json" for root in roots if (Path(root) / "state.json").is_file()), None)
    if state_path is None:
        raise ValueError("No saved state.json; map and agreement context unavailable.")
    state = json.loads(state_path.read_text())
    worlds = {}
    for w, data in state.get("worlds", {}).items():
        worlds[w] = {"seat": data["seat"], "map": data.get("map", []),
                     "neighbours": data.get("neighbours", []),
                     "links": agreement_links(state, w, state["next_round"]["n"])}
    rounds = []
    for files in inputs.find_rounds(roots, log_roots):
        item = {"world": files.world, "round": files.round, "source": str(files.log) if files.log else None}
        try:
            statement = inputs.load_statement(files.statement)
            our_as = statement["as_id"]
            routes, roles, notes = selected_routes(decode(files.log), our_as)
            world = worlds.get(str(files.world), {})
            candidates = set(roles) | {s["as_id"] for s in world.get("neighbours", [])}
            volumes = {}
            readings = inputs.load_readings(files.readings)
            for reading in readings or []:
                if our_as not in (reading.src, reading.dst):
                    continue
                other = reading.dst if reading.src == our_as else reading.src
                row = volumes.setdefault(str(other), {"in_mb": 0, "out_mb": 0})
                row["out_mb" if reading.src == our_as else "in_mb"] += reading.mb
            item.update({"as_id": our_as, "selected": routes, "roles": roles, "notes": notes,
                         "volumes": volumes, "meters_available": readings is not None,
                         "policy_failed": statement.get("policy_failed"),
                         "routes_unsettled": statement.get("routes_unsettled"),
                         "scenarios": scenarios(our_as, routes, roles, candidates)})
        except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
            item["error"] = str(error)
        rounds.append(item)
    return {"as_of": state.get("as_of"), "team": state.get("team"), "next_round": state.get("next_round"),
            "worlds": worlds, "rounds": rounds,
            "policy_sha256": hashlib.sha256(POLICY.read_bytes()).hexdigest(),
            "rules_sha256": hashlib.sha256(POLICY_RULES.read_bytes()).hexdigest()}
