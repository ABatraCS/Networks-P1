"""Agreement traffic: what crossed each agreement's link in a round, and between which ASes.

Our replay shows only our own border (R6): it says where traffic was headed or came
from, not whether a neighbour delivered it. Bytes are per link, not per agreement.
"""
import json
from collections import defaultdict
from pathlib import Path

from tools.traffic.replay import endpoint

TIER1_AS = 100
CACHE_SUBNETS = {65, 66}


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
