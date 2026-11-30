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


ME = "JalebiStreet"
TEAMS = {US: ME, THEM: "Rapid Otters", 19: "123455", 21: "Toyotathon"}
TRANSIT_FLAG = "We buy transit here, but none of our traffic went beyond this AS"
LABEL_FLAG = "Peer and transit agreements on one link: routing follows one label, every file bills"


def leg(agreement_id, buyer, seller, kind):
    return {"id": agreement_id, "buyer": buyer, "seller": seller, "kind": kind, "active": True}


def rows_for(legs, mix, statement=None):
    statement = statement or {"paid_by": {}, "paid_to": {}}
    return {row["neighbour"]: row for row in at.link_rows(US, TEAMS, legs, ME, statement, None, mix, None)}


class LinkRowsTest(unittest.TestCase):
    def test_bought_transit_that_carried_only_its_own_traffic_is_flagged(self):
        legs = [leg(636, ME, "Rapid Otters", "peer"), leg(1278, ME, "Rapid Otters", "transit")]
        mix = {(THEM, "out", US, THEM, "Video"): 37.04, (THEM, "in", THEM, US, "Video"): 37.68}
        row = rows_for(legs, mix, {"paid_by": {}, "paid_to": {"18": 37.36}})[THEM]
        self.assertEqual(row["paid"], 37.36)
        self.assertEqual(row["replay"]["out"], {"to_them": 37.04, "ours_beyond": 0, "for_others": 0})
        self.assertEqual(row["agreements"], [{"id": 636, "kind": "peer", "side": "mutual"},
                                             {"id": 1278, "kind": "transit", "side": "we buy"}])
        self.assertEqual(row["flags"], [TRANSIT_FLAG, LABEL_FLAG])

    def test_bought_transit_that_went_beyond_is_not_flagged(self):
        legs = [leg(1278, ME, "Rapid Otters", "transit")]
        row = rows_for(legs, {(THEM, "out", US, FAR, "Video"): 5.0})[THEM]
        self.assertEqual(row["replay"]["out"]["ours_beyond"], 5.0)
        self.assertEqual(row["flags"], [])

    def test_sold_transit_is_not_flagged(self):
        legs = [leg(509, "123455", ME, "transit")]
        row = rows_for(legs, {(19, "in", 19, US, "Web"): 30.0})[19]
        self.assertEqual(row["agreements"], [{"id": 509, "kind": "transit", "side": "we sell"}])
        self.assertEqual(row["flags"], [])

    def test_traffic_without_agreement_and_tier1(self):
        rows = rows_for([], {(FAR, "in", FAR, US, "Web"): 2.0, (TIER1, "in", 201, US, "Video"): 9.0})
        self.assertEqual(list(rows), [FAR])
        self.assertEqual(rows[FAR]["agreements"], [])

    def test_no_replay_gives_no_breakdown_and_no_transit_flag(self):
        row = rows_for([leg(1278, ME, "Rapid Otters", "transit")], None)[THEM]
        self.assertIsNone(row["replay"])
        self.assertEqual(row["pairs"], [])
        self.assertEqual(row["flags"], [])


class BuildTest(unittest.TestCase):
    def test_round_without_replay_reports_it(self):
        state = {"team": ME, "as_of": "2026-11-30T18:39:00Z",
                 "worlds": {"4": {"map": [{"as_id": a, "team": t} for a, t in TEAMS.items()]}},
                 "agreements": [], "agreement_files": [
                     {"id": 1278, "world": 4, "status": "signed", "in_force": [4, 4],
                      "parties_as_written": [ME, "Rapid Otters"],
                      "parties": [{"team": ME}, {"team": "Rapid Otters"}],
                      "links": [[ME, "Rapid Otters", "transit"]]}]}
        readings = ("from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,"
                    "returned,returned_on_time\n13,JalebiStreet,18,Rapid Otters,0,0,5,2,Video,1000000,1000000,0,0,0,0\n")
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "state.json").write_text(json.dumps(state))
            (root / "statement-w4-r4.json").write_text(json.dumps({"as_id": US, "paid_by": {}, "paid_to": {"18": 4.0}}))
            (root / "readings-w4-r4.csv").write_text(readings)
            data = at.build([root], replay_roots=[root])
        self.assertEqual(data["state_as_of"], "2026-11-30T18:39:00Z")
        [round_data] = data["rounds"]
        self.assertIsNone(round_data["replay"])
        self.assertTrue(any("replay-w4-r4.simlog" in error for error in round_data["errors"]))
        [row] = round_data["links"]
        self.assertEqual((row["neighbour"], row["paid"]), (THEM, 4.0))
        self.assertEqual(row["metered"]["out"], {"mb": 8.0, "on_time_mb": 8.0})
        self.assertEqual(row["agreements"], [{"id": 1278, "kind": "transit", "side": "we buy"}])


if __name__ == "__main__":
    unittest.main()
