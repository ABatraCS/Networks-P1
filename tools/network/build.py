"""Local link accounting from replay events, in physical bytes and Mbps.

Sent directions use PacketEgress at the start of serialization. Directions whose
sender is outside the observed AS use PacketIngress at the receiving switch.
Never count both observations of one internal traversal. Drops stay on their
recorded node; a drop is never guessed onto a link.
"""
import hashlib
import json
import math
import os
import tempfile
from collections import Counter, defaultdict
from pathlib import Path

from tools.money import inputs
from tools.network.intentional import CostDropClassifier
from tools.traffic.replay import endpoint

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "target/network-cache"
BIN_S = 0.1  # 100 ms base bins; UI combines five or ten for 0.5 s / 1 s peaks.


def node_key(node):
    kind, identifier = next(iter(node.items()))
    return f"{kind.lower()}:{identifier}"


def destination(ip):
    """Describe the recorded IP endpoint, without guessing its next hop."""
    if ip is None:
        return {"ip": None, "as_id": None}
    row = {"ip": ".".join(str((ip >> shift) & 255) for shift in (24, 16, 8, 0)), "as_id": None}
    identity = endpoint(ip)
    if identity:
        row.update(as_id=identity[0], endpoint_class=identity[1], role=identity[2],
                   town="east" if (ip >> 8) & 255 >= 128 else "west")
    return row


def analyze(frames, as_id, duration_s=None):
    nodes, links = {}, {}
    ports = {}
    directions = defaultdict(lambda: {"bytes": 0, "packets": 0, "bins": defaultdict(int)})
    node_drops = defaultdict(Counter)
    intentional_drops = defaultdict(Counter)
    packet_destinations = {}
    drop_destinations = defaultdict(lambda: defaultdict(Counter))
    classifier = CostDropClassifier()
    cost_candidates = {}
    failures = defaultdict(list)
    open_failures = {}
    summary = {}
    last_ns = 0

    def add(link_id, source, target, at_ns, size, basis):
        key = (link_id, source, target)
        row = directions[key]
        row["bytes"] += size
        row["packets"] += 1
        row["bins"][int(at_ns // 100_000_000)] += size
        row["basis"] = basis

    for frame in frames:
        if "summary" in frame:
            summary = frame["summary"]
            last_ns = max(last_ns, summary.get("last_at_ns", 0))
            continue
        at = frame["at_ns"]
        last_ns = max(last_ns, at)
        event = frame["event"]
        if not isinstance(event, dict):
            continue
        kind, e = next(iter(event.items()))
        if kind in ("ProgramInstalled", "TableEntryInstalled", "TableEntryDeleted"):
            classifier.update(kind, e)
        elif kind == "SwitchAdded":
            key = f"switch:{e['id']}"
            nodes[key] = {"id": key, "kind": "switch", "number": e["id"], "owner": e.get("owner"),
                          "own": e.get("owner") == as_id, "label": f"Switch {e['id']}"}
        elif kind == "AppAdded":
            key = f"app:{e['id']}"
            ip = e["ip"]
            identity = endpoint(ip)
            subnet = (ip >> 8) & 255
            label = (f"{identity[1]} {identity[2]} · {'east' if subnet >= 128 else 'west'}"
                     if identity else f"App {e['id']}")
            nodes[key] = {"id": key, "kind": "app", "number": e["id"], "owner": None, "own": False,
                          "ip": ".".join(str((ip >> shift) & 255) for shift in (24, 16, 8, 0)), "label": label}
        elif kind == "LinkAdded":
            a, b = node_key(e["a"]), node_key(e["b"])
            links[e["id"]] = {"id": e["id"], "a": a, "b": b, "a_port": e["a_port"], "b_port": e["b_port"],
                              "capacity_bps": e["config"]["bandwidth_bps"], "latency_ms": e["config"]["latency_ns"] / 1e6}
            ports[(a, e["a_port"])] = (e["id"], b)
            ports[(b, e["b_port"])] = (e["id"], a)
        elif kind == "PacketEgress":
            source = f"switch:{e['switch']}"
            if not nodes.get(source, {}).get("own") or e["link"] not in links:
                continue
            link = links[e["link"]]
            target = link["b"] if link["a"] == source else link["a"]
            add(e["link"], source, target, at, e["size_bytes"], "sent")
        elif kind == "PacketIngress":
            packet_destinations[e["packet"]["id"]] = e["packet"].get("ip_dst")
            target = f"switch:{e['switch']}"
            if not nodes.get(target, {}).get("own"):
                continue
            candidate_key = (target, e["packet"]["id"])
            cost_candidates.pop(candidate_key, None)
            candidate = classifier.candidate(e)
            if candidate:
                cost_candidates[candidate_key] = (at, candidate)
            port = ports.get((target, e["port"]))
            if port:
                link_id, source = port
                if not nodes.get(source, {}).get("own"):
                    add(link_id, source, target, at, e["packet"]["size_bytes"], "received")
        elif kind == "PacketDropped":
            node = node_key(e["at"])
            reason = e["reason"] if isinstance(e["reason"], str) else next(iter(e["reason"]))
            node_drops[node][reason] += 1
            candidate = cost_candidates.pop((node, e["packet_id"]), None)
            if reason == "Policy" and candidate and candidate[0] == at:
                intentional_drops[node][candidate[1]] += 1
            else:
                ip = packet_destinations.get(e["packet_id"])
                drop_destinations[node][ip][reason] += 1
        elif kind == "LinkFailed":
            open_failures.setdefault(e["id"], at / 1e9)
        elif kind == "LinkRestored":
            if e["id"] in open_failures:
                failures[e["id"]].append([open_failures.pop(e["id"]), at / 1e9])
    duration = max(last_ns / 1e9, duration_s or 0)
    if duration <= 0 or not math.isfinite(duration):
        raise ValueError("Replay has no positive observed duration")
    if not summary:
        raise ValueError("Replay export has no completion summary")
    count = max(1, math.ceil(duration / BIN_S))
    for link_id, start in open_failures.items():
        failures[link_id].append([start, duration])
    output_links = []
    used_nodes = set()
    for identifier, link in links.items():
        if not (nodes.get(link["a"], {}).get("own") or nodes.get(link["b"], {}).get("own")):
            continue
        used_nodes.update([link["a"], link["b"]])
        rows = []
        for source, target in [(link["a"], link["b"]), (link["b"], link["a"])]:
            row = directions[(identifier, source, target)]
            basis = "sent" if nodes.get(source, {}).get("own") else "received"
            bins = [0] * count
            for index, amount in row["bins"].items():
                bins[min(index, count - 1)] += amount
            rows.append({"from": source, "to": target, "basis": basis, "bytes": row["bytes"],
                         "packets": row["packets"], "mb": row["bytes"] * 8 / 1e6,
                         "avg_mbps": row["bytes"] * 8 / 1e6 / duration, "bins_bytes": bins})
        link["directions"] = rows
        link["failures"] = failures[identifier]
        output_links.append(link)
    output_nodes = []
    for key in sorted(used_nodes):
        node = nodes.get(key, {"id": key, "label": key, "kind": key.split(":")[0], "own": False, "owner": None})
        node["raw_drops"] = dict(node_drops[key])
        node["raw_drop_count"] = sum(node_drops[key].values())
        node["intentional_tier1_drops"] = dict(intentional_drops[key])
        node["intentional_tier1_drop_count"] = sum(intentional_drops[key].values())
        remaining = node_drops[key].copy()
        remaining["Policy"] -= node["intentional_tier1_drop_count"]
        node["drops"] = dict(+remaining)
        node["drop_count"] = node["raw_drop_count"] - node["intentional_tier1_drop_count"]
        node["drop_destinations"] = sorted(
            [{**destination(ip), "count": sum(reasons.values()), "reasons": dict(reasons)}
             for ip, reasons in drop_destinations[key].items()],
            key=lambda row: (-row["count"], row["ip"] or ""))
        if node["kind"] == "app":
            node["own"] = any(nodes.get(l["a"] if l["b"] == key else l["b"], {}).get("own") for l in output_links if key in (l["a"], l["b"]))
        output_nodes.append(node)
    return {"as_id": as_id, "duration_s": duration, "bin_s": BIN_S, "peak_intervals_s": [0.1, 0.5, 1.0],
            "nodes": output_nodes, "links": output_links, "summary": summary,
            "total_link_mb": sum(d["mb"] for l in output_links for d in l["directions"]),
            "total_drops": sum(n["drop_count"] for n in output_nodes),
            "raw_total_drops": sum(n["raw_drop_count"] for n in output_nodes),
            "total_intentional_tier1_drops": sum(n["intentional_tier1_drop_count"] for n in output_nodes),
            "notes": ["All Mb and Mbps on this page are simulator units from raw replay bytes and capacities, not the game's billing-scaled Mb. Utilization is scale-independent.",
                      "Own-switch directions count starts onto the wire. Incoming external/app directions count arrivals; packets lost before arrival are unseen.",
                      "Network totals sum link traversals, so the same packet can count on several links. Control and transit traffic are included.",
                      "Drops are attached to the recorded node, not guessed onto a link. Remote/internal events outside our AS are not visible.",
                      "Drop destinations come from earlier packet ingress snapshots matched by packet ID. Endpoint class and town use the A4 address schema; these are final IP destinations, not inferred next hops. Missing packet snapshots remain unknown.",
                      "Drop totals and red node badges exclude inferred Tier-1 cost drops. These require the recognized replay-installed pipeline, active flagged LPM route and class-specific Drop entry, and an immediate same-switch Policy drop. Customer class is inferred from matching endpoint addresses because replay packets omit DSCP. Excluded counts remain separate in node details; unknown programs/classes and other Policy causes remain counted.",
                      "Peak rates use fixed time buckets; packet-start accounting can slightly exceed capacity for short buckets. No counterfactual loss or remote delivery is inferred."]}


def build(roots, replay_roots=()):
    roots = [Path(p) for p in roots]
    replay_roots = [Path(p) for p in replay_roots]
    state_path = next((p / "state.json" for p in roots if (p / "state.json").is_file()), None)
    state = json.loads(state_path.read_text()) if state_path else {}
    rounds = []
    for files in inputs.find_rounds(roots):
        base = {"world": files.world, "round": files.round}
        name = f"replay-w{files.world}-r{files.round}.simlog"
        source = None
        try:
            # Shared replay exporter/cache helper, also used by the Traffic tab.
            from tools.traffic.replay import export_path, find_replay
            source = find_replay(files.world, files.round, [files.statement.parent, *replay_roots])
            if source is None:
                rounds.append({**base, "error": f"No saved {name}; save the replay locally to view network usage."})
                continue
            exported = export_path(source)
            statement = inputs.load_statement(files.statement)
            fingerprint = hashlib.sha256(Path(__file__).read_bytes() + Path(__file__).with_name("intentional.py").read_bytes()
                                         + str(exported).encode() + source.read_bytes()).hexdigest()
            cached = CACHE / f"{fingerprint}-{statement['as_id']}.json"
            if cached.is_file():
                result = json.loads(cached.read_text())
            else:
                with open(exported) as handle:
                    result = analyze((json.loads(line) for line in handle if line.strip()), statement["as_id"])
                CACHE.mkdir(parents=True, exist_ok=True)
                temporary = None
                try:
                    with tempfile.NamedTemporaryFile(mode="w", dir=CACHE, delete=False) as handle:
                        temporary = Path(handle.name)
                        json.dump(result, handle)
                    os.replace(temporary, cached)
                finally:
                    if temporary is not None:
                        temporary.unlink(missing_ok=True)
            names = {s["as_id"]: s.get("team") for s in state.get("worlds", {}).get(str(files.world), {}).get("map", [])}
            for node in result["nodes"]:
                for row in node["drop_destinations"]:
                    row["team"] = names.get(row["as_id"])
                if node["kind"] == "switch" and not node["own"]:
                    owner = node.get("owner")
                    node["label"] = f"AS {owner} {names.get(owner) or ('Tier-1' if owner == 100 else '')} · {node['number']}" if owner is not None else node["label"]
            rounds.append({**base, **result, "source": str(source), "sha256": hashlib.sha256(source.read_bytes()).hexdigest()})
        except (OSError, ValueError, KeyError, TypeError, ImportError, RuntimeError) as error:
            rounds.append({**base, "error": str(error), "source": str(source)})
    return {"as_of": state.get("as_of"), "rounds": rounds}
