# Tests for the Agreement traffic tab: border mix from a decoded replay, link rows, flags, API and page.
import json
import tempfile
import unittest
from pathlib import Path

from tools.site import agreement_traffic as at

US, THEM, FAR, TIER1 = 13, 18, 21, 100
TIER1_MBPS = 40  # rules.json network.tier1_link.capacity_mbps
PACKET_MB = 1000 * 8 / 1e6 / 0.1  # one 1000-byte replay packet at scale 0.1


def ip(as_id, subnet):
    return (10 << 24) | (as_id << 16) | (subnet << 8) | 1


def event(name, body, at_ns=0):
    return json.dumps({"at_ns": at_ns, "event": {name: body}})


def link(link_id, a, a_port, b, b_port, bandwidth_bps=200_000_000):
    return event("LinkAdded", {"id": link_id, "a": {"Switch": a}, "a_port": a_port, "b": {"Switch": b},
                               "b_port": b_port, "config": {"latency_ns": 1, "bandwidth_bps": bandwidth_bps,
                                                            "queue_capacity_bytes": 12500}})


def packet(packet_id, src, dst):
    return {"id": packet_id, "kind": 0, "size_bytes": 1000, "ip_src": src, "ip_dst": dst}


def ingress(switch, port, pkt):
    return event("PacketIngress", {"switch": switch, "port": port, "packet": pkt})


def egress(switch, link_id, packet_id):
    return event("PacketEgress", {"switch": switch, "port": 0, "link": link_id, "packet_id": packet_id,
                                  "size_bytes": 1000, "arrive_at_ns": 1})


def topology():
    """Our hub 131 (AS13) linked to neighbour switch 181 (AS18) on link 7 and to the Tier-1 on link 9."""
    return [
        event("SwitchAdded", {"id": 131, "owner": US}),
        event("SwitchAdded", {"id": 181, "owner": THEM}),
        event("SwitchAdded", {"id": 1000, "owner": TIER1}),
        link(7, 131, 7, 181, 1),
        link(9, 131, 2, 1000, 5, bandwidth_bps=4_000_000),  # scale 0.1 against 40 Mb/s
    ]


def write_jsonl(folder, lines):
    path = Path(folder) / "replay.jsonl"
    path.write_text("\n".join(lines + [json.dumps({"summary": {}})]) + "\n")
    return path


class BorderMixTest(unittest.TestCase):
    def mix(self, lines):
        with tempfile.TemporaryDirectory() as folder:
            return at.border_mix(write_jsonl(folder, topology() + lines), US, TIER1_MBPS)

    def test_our_packet_to_neighbour_and_beyond(self):
        mix = self.mix([
            ingress(131, 100, packet(1, ip(US, 2), ip(THEM, 2))), egress(131, 7, 1),
            ingress(131, 100, packet(2, ip(US, 2), ip(FAR, 2))), egress(131, 7, 2),
        ])
        self.assertAlmostEqual(mix[(THEM, "out", US, THEM, "Video")], PACKET_MB)
        self.assertAlmostEqual(mix[(THEM, "out", US, FAR, "Video")], PACKET_MB)

    def test_inbound_from_beyond_and_transit(self):
        mix = self.mix([
            ingress(131, 7, packet(3, ip(FAR, 1), ip(US, 1))),
            ingress(131, 7, packet(4, ip(THEM, 1), ip(9, 1))),
        ])
        self.assertAlmostEqual(mix[(THEM, "in", FAR, US, "Web")], PACKET_MB)
        self.assertAlmostEqual(mix[(THEM, "in", THEM, 9, "Web")], PACKET_MB)

    def test_loop_counts_once(self):
        mix = self.mix([ingress(131, 100, packet(5, ip(US, 2), ip(FAR, 2)))] + [egress(131, 7, 5)] * 3)
        self.assertAlmostEqual(sum(mix.values()), PACKET_MB)

    def test_cache_class(self):
        mix = self.mix([ingress(131, 100, packet(6, ip(US, 65), ip(THEM, 1))), egress(131, 7, 6)])
        self.assertEqual(list(mix), [(THEM, "out", US, THEM, "cache")])

    def test_missing_tier1_scale_is_an_error(self):
        lines = [l for l in topology() if '"id": 9,' not in l]
        with tempfile.TemporaryDirectory() as folder, self.assertRaises(ValueError):
            at.border_mix(write_jsonl(folder, lines), US, TIER1_MBPS)


if __name__ == "__main__":
    unittest.main()
