"""Guard placement eligibility, replay scaling, duplex math and evidence gaps."""
import json
import tempfile
import unittest
from pathlib import Path

from tools.money.inputs import Reading
from tools.site.interconnect import build, coverage, observation, world_report


RULES = {"world": {"ixps": 8}, "network": {"ixp_port": {"capacity_mbps": 200},
         "tier1_link": {"capacity_mbps": 40}}, "hardware": {"private_interconnect": {"capacity_mbps": 200}}}


def fixture():
    def link(identifier, a, b, capacity, amounts):
        return {"id": identifier, "a": f"switch:{a}", "b": f"switch:{b}", "capacity_bps": capacity,
                "failures": [], "directions": [
                    {"from": f"switch:{source}", "to": f"switch:{target}", "bins_bytes": [amount, 0],
                     "avg_mbps": amount * 8 / 1e6, "mb": amount * 8 / 1e6,
                     "peak_10ms_bps": amount * 8 / .1 * 2}
                    for source, target, amount in [(a, b, amounts[0]), (b, a, amounts[1])]]}
    network = {"as_id": 1, "duration_s": 1, "bin_s": .1,
               "nodes": [{"id": f"switch:{n}", "number": n, "owner": a, "own": a == 1, "raw_drops": {}}
                         for n, a in [(11, 1), (12, 1), (21, 2), (22, 2), (31, 3), (41, 4), (1000, 100)]],
               "links": [link(1, 11, 1000, 4e6, (0, 0)), link(2, 11, 21, 20e6, (20000, 20000)),
                         link(3, 11, 31, 40e6, (30000, 30000)), link(4, 11, 41, 20e6, (100000, 100000)),
                         link(5, 12, 22, 20e6, (10000, 10000))]}
    state = {"team": "Us", "next_round": {"n": 4}, "worlds": {"1": {
        "seat": {"as_id": 1, "sector": 0}, "map": [{"as_id": a, "team": t} for a, t in [(2, "Peer"), (3, "Upgraded"), (4, "Far")]],
        "hardware": [{"id": 1, "key": "private_interconnect", "state": "in inventory", "targets": [
            {"as": 2, "ixp": 0}, {"as": 2, "ixp": 1}, {"as": 3, "ixp": 0}, {"as": 5, "ixp": 1}]}]}}}
    return network, state


class InterconnectTest(unittest.TestCase):
    def test_rank_excludes_upgraded_and_unoffered_targets_and_keeps_towns_separate(self):
        network, state = fixture()
        result = world_report(network, state, 1, [], RULES, {})
        self.assertEqual(result["candidate"]["as_id"], 2)
        self.assertEqual(result["candidate"]["ixp"], 0)
        self.assertEqual(len([r for r in result["links"] if r["as_id"] == 2]), 2)
        self.assertEqual(result["upgraded_links"][0]["as_id"], 3)
        self.assertEqual(result["unobserved_targets"], [{"as_id": 5, "team": "AS 5", "ixp": 1}])

    def test_scale_and_full_duplex_utilization_do_not_add_directions(self):
        network, state = fixture()
        result = world_report(network, state, 1, [], RULES, {})
        c = result["candidate"]
        self.assertEqual(result["mb_scale"], .1)
        self.assertEqual(c["capacity_mbps"], 200)
        self.assertAlmostEqual(c["peak_mbps"], 16)
        self.assertAlmostEqual(c["peak_utilization"], .08)
        self.assertAlmostEqual(c["after_peak_utilization"], .04)
        self.assertAlmostEqual(c["total_mb"], 3.2)
        self.assertAlmostEqual(result["upgraded_links"][0]["base_peak_utilization"], .12)

    def test_meter_scale_mismatch_is_an_error_not_a_recommendation(self):
        network, state = fixture()
        reading = Reading(1, "Us", 2, "Peer", 0, "Web", .08, .08, 0, 0, 0)
        result = world_report(network, state, 1, [reading], RULES, {2: 1000})
        self.assertAlmostEqual(result["meter_difference_fraction"], 0)
        with self.assertRaisesRegex(ValueError, "scale validation failed"):
            world_report(network, state, 1, [reading], RULES, {2: 2000})

    def test_current_inventory_does_not_relabel_historical_topology(self):
        network, state = fixture()
        state["worlds"]["1"]["hardware"][0]["state"] = "installed: Peer"
        r = world_report(network, state, 1, [], RULES, {})
        self.assertEqual([x["as_id"] for x in r["upgraded_links"]], [3])
        state["worlds"]["1"]["seat"]["as_id"] = 5
        with self.assertRaisesRegex(ValueError, "seat"):
            world_report(network, state, 1, [], RULES, {})

    def test_renewal_is_distinct_from_explicit_coverage_or_decline(self):
        _, state = fixture()
        state["agreement_files"] = [{"id": 8, "world": 1, "status": "signed", "in_force": [3, 3],
                                    "links": [["Us", "Peer", "peer"]], "renewal_declined_by": None}]
        self.assertEqual(coverage(state, 1, "Peer")[0]["status"], "renewal expected; verify")
        state["agreement_files"][0]["renewal_declined_by"] = "Peer"
        self.assertEqual(coverage(state, 1, "Peer"), [])
        state["agreement_files"][0]["in_force"] = [3, 5]
        self.assertEqual(coverage(state, 1, "Peer")[0]["status"], "in signed term")

    def test_missing_round_reports_each_world_not_zero_load(self):
        _, state = fixture()
        with tempfile.TemporaryDirectory() as directory:
            Path(directory, "state.json").write_text(json.dumps(state))
            result = build([directory])
        self.assertIn("No saved Round 3 statement", result["worlds"][0]["error"])

    def test_controls_load_the_link_but_are_not_customer_meter_bytes(self):
        from tools.network.test_build import complete, egress, frame, ingress, topology
        events = topology()
        for pid, protocol in [(1, 0), (2, 253)]:
            packet = ingress(51, 3, pid)
            packet["packet"].update(kind=0, ip_proto=protocol, ip_src=0x0a050101, ip_dst=0x0a060101)
            events += [frame("PacketIngress", packet, .01), frame("PacketEgress", egress(51, 2, pid), .02)]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory, "frames.jsonl")
            path.write_text("\n".join(json.dumps(f) for f in complete(events)))
            network, sent = observation(str(path), 1, 5)
        self.assertEqual(sent[6], 1000)
        link = next(l for l in network["links"] if l["id"] == 2)
        self.assertEqual(link["directions"][0]["bytes"], 2000)
        self.assertEqual(link["directions"][0]["peak_10ms_bps"], 1_600_000)


if __name__ == "__main__":
    unittest.main()
