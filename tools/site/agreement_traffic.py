"""Agreement traffic: what crossed each agreement's link in a round, and between which ASes.

Our replay shows only our own border (R6): it says where traffic was headed or came
from, not whether a neighbour delivered it. Bytes are per link, not per agreement.
The border report flags neighbours that drop or delay the traffic we hand them.
"""
import json
from collections import defaultdict
from functools import lru_cache
from pathlib import Path

from tools.money import inputs
from tools.site import border_report
from tools.traffic import routes
from tools.traffic.replay import endpoint, export_path, find_replay

REPO_ROOT = Path(__file__).resolve().parents[2]
TIER1_AS = 100
CACHE_SUBNETS = {65, 66}
TRANSIT_FLAG = "We buy transit here, but none of our traffic went beyond this AS"
LABEL_FLAG = "Peer and transit agreements on one link: routing follows one label, every file bills"
# Traffic between two ASes, neither of them us nor a team that buys transit from us, is carried for free
# (R23): our switch announced routes the usual rule would not (a peer swap, or the shared AS13 seat).
UNPAID_FLAG = "Unpaid transit: {mb:.0f} Mb between ASes that don't pay us crossed this link"
UNPAID_MIN_MB = 5.0


def traffic_class(src_ip: int, dst_ip: int) -> str:
    if (src_ip >> 8) & 255 in CACHE_SUBNETS:
        return "cache"
    known = endpoint(src_ip) or endpoint(dst_ip)
    return known[1] if known else "other"


def border_mix(jsonl: Path, as_id: int, tier1_capacity_mbps: float) -> dict[tuple[int, str, int, int, str], float]:
    """Real Mb per (neighbour, direction, src AS, dst AS, class); each packet once per neighbour and direction."""
    owners, links, port_link, packets = {}, {}, {}, {}
    counted, totals = set(), defaultdict(int)

    def far_owner(switch, link_id):
        link = links[link_id]
        far = link["b"] if link["a"].get("Switch") == switch else link["a"]
        return owners.get(far.get("Switch"))

    def add(neighbour, direction, pkt):
        key = (pkt["id"], neighbour, direction)
        if neighbour is None or neighbour == as_id or key in counted:
            return
        counted.add(key)
        src, dst = pkt["ip_src"], pkt["ip_dst"]
        totals[(neighbour, direction, (src >> 16) & 255, (dst >> 16) & 255, traffic_class(src, dst))] += pkt["size_bytes"]

    with Path(jsonl).open() as handle:
        for line in handle:
            row = json.loads(line)
            if "event" not in row:
                continue
            name, ev = next(iter(row["event"].items()))
            if name == "SwitchAdded":
                owners[ev["id"]] = ev["owner"]
            elif name == "LinkAdded":
                links[ev["id"]] = ev
                for side, port in (("a", "a_port"), ("b", "b_port")):
                    if "Switch" in ev[side]:
                        port_link[(ev[side]["Switch"], ev[port])] = ev["id"]
            elif name == "PacketIngress":
                pkt = ev["packet"]
                if pkt["id"] == 0:  # control packets are never metered (R20)
                    continue
                packets.setdefault(pkt["id"], pkt)
                link_id = port_link.get((ev["switch"], ev["port"]))
                if owners.get(ev["switch"]) == as_id and link_id is not None:
                    add(far_owner(ev["switch"], link_id), "in", pkt)
            elif name == "PacketEgress":
                pkt = packets.get(ev["packet_id"])
                if pkt and owners.get(ev["switch"]) == as_id:
                    add(far_owner(ev["switch"], ev["link"]), "out", pkt)

    scales = {l["config"]["bandwidth_bps"] / (tier1_capacity_mbps * 1e6) for l in links.values()
              if {owners.get(l[side].get("Switch")) for side in ("a", "b")} == {as_id, TIER1_AS}}
    if len(scales) != 1 or min(scales) <= 0:
        raise ValueError(f"Cannot infer the replay's Mb scale from our Tier-1 links in {jsonl}")
    mb_per_byte = 8 / 1e6 / scales.pop()
    return {key: size * mb_per_byte for key, size in totals.items()}


@lru_cache(maxsize=16)
def _cached_mix(jsonl: Path, mtime_ns: int, as_id: int, tier1_capacity_mbps: float):
    return border_mix(jsonl, as_id, tier1_capacity_mbps)


def _side(agreement_leg: dict, me: str) -> str:
    if agreement_leg["kind"] not in ("transit", "backup"):
        return "mutual"
    return "we buy" if agreement_leg["buyer"] == me else "we sell"


def _replay_split(mix: dict, as_id: int, neighbour: int) -> dict:
    def total(direction, test):
        return sum(mb for (nb, d, src, dst, _), mb in mix.items() if nb == neighbour and d == direction and test(src, dst))

    return {
        "out": {"to_them": total("out", lambda s, d: s == as_id and d == neighbour),
                "ours_beyond": total("out", lambda s, d: s == as_id and d != neighbour),
                "for_others": total("out", lambda s, d: s != as_id)},
        "in": {"from_them": total("in", lambda s, d: s == neighbour and d == as_id),
               "beyond_to_us": total("in", lambda s, d: s != neighbour and d == as_id),
               "for_others": total("in", lambda s, d: d != as_id)},
    }


def _metered(readings: list, as_id: int, neighbour: int) -> dict:
    def total(src, dst):
        rows = [r for r in readings if r.src == src and r.dst == dst]
        return {"mb": sum(r.mb for r in rows), "on_time_mb": sum(r.on_time_mb for r in rows)}

    return {"out": total(as_id, neighbour), "in": total(neighbour, as_id)}


def _flags(agreements: list[dict], split: dict | None, unpaid_mb: float = 0.0) -> list[str]:
    flags = []
    bought_transit = any(a["kind"] == "transit" and a["side"] == "we buy" for a in agreements)
    if bought_transit and split is not None:
        own = split["out"]["to_them"] + split["in"]["from_them"]
        beyond = split["out"]["ours_beyond"] + split["in"]["beyond_to_us"]
        if own > 0 and beyond == 0:
            flags.append(TRANSIT_FLAG)
    # Only a transit we buy loses routes to the peer label; a buyer of ours is listed in signed.txt.
    if bought_transit and any(a["kind"] == "peer" for a in agreements):
        flags.append(LABEL_FLAG)
    if unpaid_mb >= UNPAID_MIN_MB:
        flags.append(UNPAID_FLAG.format(mb=unpaid_mb))
    return flags


def link_rows(as_id: int, team_by_as: dict[int, str], legs: list[dict], me: str, statement: dict,
              readings: list | None, mix: dict | None, diary: tuple | None) -> list[dict]:
    """One row per neighbour with an agreement in force, a payment, metered or replayed traffic; never the Tier-1."""
    as_by_team = {team: asn for asn, team in team_by_as.items() if team}
    by_neighbour = defaultdict(list)
    for agreement_leg in legs:
        other = agreement_leg["seller"] if agreement_leg["buyer"] == me else agreement_leg["buyer"]
        if other in as_by_team:
            by_neighbour[as_by_team[other]].append(agreement_leg)
    neighbours = set(by_neighbour) | {int(n) for n in statement.get("paid_by", {})} | {int(n) for n in statement.get("paid_to", {})}
    neighbours |= {r.dst if r.src == as_id else r.src for r in readings or [] if as_id in (r.src, r.dst)}
    neighbours |= {key[0] for key in mix or {}}
    selected_routes, roles = diary if diary else (None, None)
    customers = {as_by_team[l["buyer"]] for l in legs
                 if l["kind"] == "transit" and l["seller"] == me and l["buyer"] in as_by_team}
    # A flow that enters or leaves through a buyer's link is billed there, whoever its ends are.
    billed = {(s, t) for (nb, _, s, t, _) in mix or {} if nb in customers}
    rows = []
    for neighbour in neighbours - {as_id, TIER1_AS}:
        agreements = sorted({(l["id"], l["kind"], _side(l, me)) for l in by_neighbour[neighbour]})
        agreements = [{"id": i, "kind": k, "side": s} for i, k, s in agreements]
        split = None if mix is None else _replay_split(mix, as_id, neighbour)
        pairs = sorted(({"direction": d, "src": s, "dst": t, "class": c, "mb": mb}
                        for (nb, d, s, t, c), mb in (mix or {}).items() if nb == neighbour),
                       key=lambda p: (p["direction"] != "out", -p["mb"]))
        rows.append({
            "neighbour": neighbour, "team": team_by_as.get(neighbour), "agreements": agreements,
            "received": statement.get("paid_by", {}).get(str(neighbour), 0.0),
            "paid": statement.get("paid_to", {}).get(str(neighbour), 0.0),
            "metered": None if readings is None else _metered(readings, as_id, neighbour),
            "replay": split, "pairs": pairs,
            "label": None if roles is None else roles.get(neighbour, []),
            "routes_used": None if selected_routes is None else
                [{"dest": r["dest"], "as_path": r["as_path"]} for r in selected_routes if r["neighbour"] == neighbour],
            "unpaid_mb": sum(p["mb"] for p in pairs if as_id not in (p["src"], p["dst"])
                             and p["src"] not in customers and p["dst"] not in customers
                             and (p["src"], p["dst"]) not in billed),
            "flags": [],
        })
    for row in rows:
        row["flags"] = _flags(row["agreements"], row["replay"], row["unpaid_mb"])
    volume = lambda row: sum(v["mb"] for v in row["metered"].values()) if row["metered"] else sum(p["mb"] for p in row["pairs"])
    return sorted(rows, key=lambda row: (-(row["received"] + row["paid"]), -volume(row), row["neighbour"]))


def _round(files: inputs.RoundFiles, state: dict, tier1_capacity_mbps: float, replay_roots: list[Path],
           target_ms: dict[int, float]) -> dict:
    statement = inputs.load_statement(files.statement)
    as_id = statement["as_id"]
    errors, mix, diary, replay = [], None, None, None
    try:
        replay = find_replay(files.world, files.round, replay_roots)
        if replay is None:
            errors.append(f"No saved replay-w{files.world}-r{files.round}.simlog: download it from the Results page "
                          "to see where the traffic moved")
        else:
            jsonl = export_path(replay)
            mix = _cached_mix(jsonl, jsonl.stat().st_mtime_ns, as_id, tier1_capacity_mbps)
    except ValueError as error:
        errors.append(f"Replay: {error}")
    try:
        selected, roles, _ = routes.selected_routes(routes.decode(files.log), as_id)
        diary = (selected, roles)
    except ValueError as error:
        errors.append(f"Switch log: {error}")
    world_state = state.get("worlds", {}).get(str(files.world), {})
    team_by_as = {seat["as_id"]: seat.get("team") for seat in world_state.get("map", [])}
    legs = [l for l in routes.agreement_links(state, files.world, files.round) if l["active"]]
    readings = inputs.load_readings(files.readings)
    links = link_rows(as_id, team_by_as, legs, state.get("team"), statement, readings, mix, diary)
    border_name = f"border-w{files.world}-r{files.round}.csv"
    border_path = files.statement.with_name(border_name)
    if not border_path.exists():
        errors.append(f"No saved {border_name}: download it from the Results page to flag drops and delays "
                      "inside neighbours (reports start at Round 5)")
    else:
        try:
            border = border_report.load(border_path)
            for row in links:
                row["flags"] += border_report.flags(border, as_id, row["neighbour"], target_ms)
        except ValueError as error:
            errors.append(f"Border report: {error}")
    return {
        "world": files.world, "round": files.round, "as_id": as_id, "teams": team_by_as,
        "replay": str(replay) if replay else None, "log": str(files.log) if files.log else None, "errors": errors,
        "links": links,
    }


def build(roots: list[Path], log_roots: list[Path] = (), replay_roots: list[Path] = ()) -> dict:
    roots = [Path(root) for root in roots]
    state_file = next((root / "state.json" for root in roots if (root / "state.json").is_file()), None)
    state = json.loads(state_file.read_text()) if state_file else {}
    rules = json.loads((REPO_ROOT / "rules.json").read_text())
    capacity = rules["network"]["tier1_link"]["capacity_mbps"]
    target_ms = {cls["id"]: cls["target_ms"] for cls in rules["classes"]}
    rounds = [_round(files, state, capacity, [Path(r) for r in replay_roots], target_ms)
              for files in inputs.find_rounds(roots, [Path(r) for r in log_roots])]
    return {
        "state_as_of": state.get("as_of"),
        "errors": [] if state_file else ["No state.json in the roots: agreements are unknown; run make site to read the API"],
        "rounds": sorted(rounds, key=lambda r: (r["world"], r["round"])),
    }
