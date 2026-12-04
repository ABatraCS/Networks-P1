"""Private-link placement evidence from saved Round 3 replays; never reads the web.

Rank spare-item targets by the larger directional 100 ms peak, then total
observed volume. This is a capacity screening order, not a utility prediction.
"""
import hashlib
import json
from collections import Counter, defaultdict
from functools import lru_cache
from pathlib import Path

from tools.money import inputs
from tools.network.build import analyze, node_key
from tools.traffic import replay
from tools.traffic.routes import agreement_links

ROOT = Path(__file__).resolve().parents[2]
ROUND = 3


@lru_cache(maxsize=8)
def observation(exported, signature, our_as):
    """Reuse network accounting; additionally retain 10 ms bursts and meter checks."""
    owners, ports, links, customer_packets = {}, {}, {}, {}
    bursts = defaultdict(Counter)
    customer_sent = Counter()

    def frames():
        with Path(exported).open() as handle:
            for line in handle:
                frame = json.loads(line)
                if "event" in frame and isinstance(frame["event"], dict):
                    kind, e = next(iter(frame["event"].items()))
                    if kind == "SwitchAdded":
                        owners[f"switch:{e['id']}"] = e.get("owner")
                    elif kind == "LinkAdded":
                        a, b = node_key(e["a"]), node_key(e["b"])
                        links[e["id"]] = (a, b)
                        ports[(a, e["a_port"])] = (e["id"], b)
                        ports[(b, e["b_port"])] = (e["id"], a)
                    elif kind == "PacketIngress":
                        packet = e["packet"]
                        # Injected hellos/probes can also have kind=0; the class
                        # customer endpoints and application protocol distinguish them.
                        customer_packets[packet["id"]] = (
                            packet.get("kind") == 0 and packet.get("ip_proto") == 0
                            and any(replay.endpoint(packet.get(ip) or 0) for ip in ("ip_src", "ip_dst")))
                        target = f"switch:{e['switch']}"
                        link_id, source = ports[(target, e["port"])]
                        if owners.get(target) == our_as and owners.get(source) != our_as:
                            bursts[(link_id, source)][frame["at_ns"] // 10_000_000] += e["packet"]["size_bytes"]
                    elif kind == "PacketEgress":
                        source = f"switch:{e['switch']}"
                        if owners.get(source) == our_as:
                            bursts[(e["link"], source)][frame["at_ns"] // 10_000_000] += e["size_bytes"]
                            a, b = links[e["link"]]
                            other = owners.get(b if a == source else a)
                            if other not in (our_as, None) and customer_packets.get(e["packet_id"]):
                                customer_sent[other] += e["size_bytes"]
                yield frame

    result = analyze(frames(), our_as)
    for link in result["links"]:
        for d in link["directions"]:
            d["peak_10ms_bps"] = max(bursts[(link["id"], d["from"])].values(), default=0) * 8 / .01
    return result, customer_sent


def coverage(state, world, team):
    """Explicit term coverage and expected renewal are deliberately distinct."""
    upcoming = state["next_round"]["n"]
    files = {f["id"]: f for f in state.get("agreement_files", [])}
    result = []
    for link in agreement_links(state, world, upcoming):
        if {link["buyer"], link["seller"]} != {state["team"], team}:
            continue
        if link["active"]:
            status = "in signed term"
        elif link["source"] == "file":
            f = files[link["id"]]
            term = f.get("in_force")
            if f.get("status") == "signed" and term and upcoming > term[1] and not f.get("renewal_declined_by"):
                status = "renewal expected; verify"
            elif f.get("status") == "open":
                status = "unsigned"
            else:
                continue
            if f.get("withdraw_asked"):
                status += "; cancellation requested"
        else:
            continue
        result.append({"id": link["id"], "kind": link["kind"], "status": status})
    return result


def world_report(network, state, world, readings, raw_rules, customer_sent):
    data = state["worlds"][str(world)]
    our_as = network["as_id"]
    if data["seat"]["as_id"] != our_as:
        raise ValueError("Saved state seat does not match the Round 3 statement")
    nodes = {n["id"]: n for n in network["nodes"]}
    names = {n["as_id"]: n.get("team") for n in data.get("map", [])}
    names.update({n["as_id"]: n.get("team") for n in data.get("neighbours", [])})
    base_capacity = raw_rules["network"]["ixp_port"]["capacity_mbps"]
    extra_capacity = raw_rules["hardware"]["private_interconnect"]["capacity_mbps"]
    # Tier-1 capacity is fixed and cannot be upgraded. Infer, never hardcode, mb_scale.
    tier_links = [l for l in network["links"] if {nodes[n].get("owner") for n in (l["a"], l["b"])} == {our_as, 100}]
    scales = {l["capacity_bps"] / (raw_rules["network"]["tier1_link"]["capacity_mbps"] * 1e6) for l in tier_links}
    if len(scales) != 1 or next(iter(scales)) <= 0:
        raise ValueError("Cannot establish replay scale from fixed Tier-1 capacities")
    scale = next(iter(scales))
    meters = defaultdict(lambda: {"out_mb": 0, "in_mb": 0, "on_time_mb": 0, "mb": 0})
    for r in readings:
        if our_as not in (r.src, r.dst):
            continue
        peer = r.dst if r.src == our_as else r.src
        meters[peer]["out_mb" if r.src == our_as else "in_mb"] += r.mb
        meters[peer]["on_time_mb"] += r.on_time_mb
        meters[peer]["mb"] += r.mb
    meter_out = sum(m["out_mb"] for m in meters.values())
    replay_out = sum(customer_sent.values()) * 8 / 1e6 / scale
    difference = abs(meter_out - replay_out) / max(meter_out, 1e-9)
    if difference > .01:
        raise ValueError(f"Outgoing replay / meter totals differ by {difference:.1%}; scale validation failed")
    hardware = [h for h in data.get("hardware", []) if h["key"] == "private_interconnect"]
    targets = {(t["as"], t["ixp"]) for h in hardware for t in h.get("targets", []) if "as" in t and "ixp" in t}
    rows = []
    for link in network["links"]:
        ends = [nodes[link[n]] for n in ("a", "b")]
        own = next((n for n in ends if n.get("owner") == our_as), None)
        other = next((n for n in ends if n.get("owner") not in (our_as, None, 100)), None)
        if own is None or other is None:
            continue
        hub = own["number"]
        ixp = data["seat"]["sector"] if hub == our_as * 10 + 1 else (
            (data["seat"]["sector"] + 1) % raw_rules["world"]["ixps"] if hub == our_as * 10 + 2 else None)
        peer = other["owner"]
        capacity = link["capacity_bps"] / 1e6 / scale
        directions = {}
        for d in link["directions"]:
            direction = "out" if d["from"] == own["id"] else "in"
            peak = max(d["bins_bytes"], default=0) * 8 / network["bin_s"] / 1e6 / scale
            directions[direction] = {"avg_mbps": d["avg_mbps"] / scale, "peak_mbps": peak,
                                     "peak_10ms_mbps": d["peak_10ms_bps"] / 1e6 / scale,
                                     "mb": d["mb"] / scale}
        peak = max(d["peak_mbps"] for d in directions.values())
        peak10 = max(d["peak_10ms_mbps"] for d in directions.values())
        m = meters[peer]
        rows.append({"link_id": link["id"], "as_id": peer, "team": names.get(peer) or f"AS {peer}",
                     "hub": hub, "peer_switch": other["number"], "ixp": ixp,
                     "eligible": (peer, ixp) in targets,
                     "capacity_mbps": capacity, "upgraded": capacity > base_capacity * 1.01,
                     "directions": directions, "peak_mbps": peak, "peak_10ms_mbps": peak10,
                     "peak_utilization": peak / capacity, "peak_10ms_utilization": peak10 / capacity,
                     "base_peak_utilization": peak / base_capacity,
                     "after_peak_utilization": peak / (capacity + extra_capacity),
                     "total_mb": sum(d["mb"] for d in directions.values()),
                     "meter": {**m, "on_time_fraction": m["on_time_mb"] / m["mb"] if m["mb"] else None},
                     "agreements": coverage(state, world, names.get(peer)),
                     "failures": link["failures"]})
    rows.sort(key=lambda r: (-r["peak_mbps"], -r["total_mb"], r["as_id"], r["hub"]))
    candidates = [r for r in rows if r["eligible"] and not r["upgraded"] and r["total_mb"] > 0]
    observed = {(r["as_id"], r["ixp"]) for r in rows}
    unobserved = [{"as_id": a, "team": names.get(a) or f"AS {a}", "ixp": i}
                  for a, i in sorted(targets - observed)]
    queue_drops = sum(n["raw_drops"].get("QueueFull", 0) for n in network["nodes"] if n.get("own"))
    return {"world": world, "round": ROUND, "as_id": our_as, "duration_s": network["duration_s"],
            "mb_scale": scale, "meter_difference_fraction": difference, "hardware": hardware,
            "base_capacity_mbps": base_capacity, "extra_capacity_mbps": extra_capacity,
            "candidate": candidates[0] if candidates else None, "links": rows,
            "upgraded_links": [r for r in rows if r["upgraded"]], "unobserved_targets": unobserved,
            "queue_full_drops": queue_drops,
            "max_peak_utilization": max((r["peak_utilization"] for r in rows), default=0),
            "max_peak_10ms_utilization": max((r["peak_10ms_utilization"] for r in rows), default=0),
            "tier1_peak_utilization": max((max(d["bins_bytes"], default=0) * 8 / network["bin_s"] / l["capacity_bps"]
                                           for l in tier_links for d in l["directions"]), default=0),
            "failures": [{"link_id": l["id"], "a": l["a"], "b": l["b"], "intervals": l["failures"]}
                         for l in network["links"] if l["failures"]]}


def build(roots, replay_roots=()):
    roots = [Path(p) for p in roots]
    state_path = next((p / "state.json" for p in roots if (p / "state.json").is_file()), None)
    if state_path is None:
        raise ValueError("No saved state.json: installation targets and partner names are unknown")
    state = json.loads(state_path.read_text())
    raw_rules = json.loads((ROOT / "rules.json").read_text())
    files = {f.world: f for f in inputs.find_rounds(roots) if f.round == ROUND}
    worlds = []
    for world in sorted(map(int, state["worlds"])):
        try:
            if world not in files:
                raise ValueError("No saved Round 3 statement")
            f = files[world]
            if f.readings is None:
                raise ValueError("No saved Round 3 readings for scale validation")
            source = replay.find_replay(world, ROUND, [f.statement.parent, *replay_roots])
            if source is None:
                raise ValueError("No saved Round 3 simlog")
            exported = replay.export_path(source)
            statement = inputs.load_statement(f.statement)
            net, sent = observation(str(exported), (exported.stat().st_mtime_ns, exported.stat().st_size), statement["as_id"])
            report = world_report(net, state, world, inputs.load_readings(f.readings), raw_rules, sent)
            report["sources"] = [{"path": str(p.relative_to(ROOT)) if p.is_relative_to(ROOT) else str(p),
                                  "sha256": hashlib.sha256(p.read_bytes()).hexdigest()}
                                 for p in (source, f.statement.resolve(), f.readings.resolve())]
            worlds.append(report)
        except (OSError, ValueError, KeyError, TypeError, RuntimeError) as error:
            worlds.append({"world": world, "round": ROUND, "error": str(error)})
    return {"as_of": state.get("as_of"), "next_round": state["next_round"], "round": ROUND, "worlds": worlds,
            "method": "Rank eligible, not-already-upgraded links by maximum directional 100 ms rate, then total observed volume. Rates are game Mb/s, inferred from fixed Tier-1 capacity and checked against outgoing customer meters within 1%. Two directions never share a utilization denominator.",
            "limits": "R3 is a capacity screen, not a counterfactual simulation or a dollar-gain estimate. Incoming directions count arrivals, so remote losses are unseen. Control and transit packets count toward link load. Meter outcomes combine both towns and cannot locate the loss. Shorter bursts and serialization latency can still matter. Private links add capacity to one pair, not a shared pool, and fail with that IXP port. Targets, inventory and agreements are from the timestamped API snapshot; a person verifies them before installing on the website."}
