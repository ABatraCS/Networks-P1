"""Regression checks for reconstruction errors that can silently bias a run."""
import unittest
from pathlib import Path

import sim


class ReconstructionTests(unittest.TestCase):
    def setUp(self):
        self.base = sim.toml.load(sim.ROOT / "worlds/practice/full.toml")
        self.obs = dict(statement={"as_id": 5}, relations={3: "peer", 4: "peer",
                        6: "peer", 7: "peer", 8: "peer", 10: "peer"}, events=[])

    def world(self, background="mesh"):
        return sim.make_world(self.base, self.obs, Path("/tmp/candidate.wasm"), background, 0, 0)

    def test_compact_ports_match_round1_not_unmodified_full_ring(self):
        ports = sim.link_ports(self.world())
        self.assertEqual([ports[51, p] for p in range(8)], [53, 52, 1000, 32, 42, 61, 71, 81])
        self.assertEqual([ports[52, p] for p in range(7)], [54, 51, 1000, 62, 72, 82, 101])
        self.assertNotIn((51, 8), ports)

    def test_background_assumption_does_not_add_our_missing_agreements(self):
        for background in ("mesh", "sparse"):
            agreements = self.world(background)["a4"]["agreement"]
            own = {g["b"] if g["a"] == 5 else g["a"] for g in agreements if 5 in (g["a"], g["b"])}
            self.assertEqual(own, {3, 4, 6, 7, 8, 10})

    def test_transit_customer_is_payer_not_provider(self):
        self.obs.update(statement={"as_id": 13}, relations={19: "customer"})
        world = self.world("sparse")
        self.assertEqual([(a["kind"], a["a"], a["b"]) for a in world["a4"]["agreement"]], [("transit", 19, 13)])

    def test_remote_port_hypothesis_preserves_tier1_and_internal_links(self):
        self.obs["events"] = [dict(switch="51", port="4", state="down", cause="probe_silence", t_ms="2700"),
                              dict(switch="51", port="4", state="up", cause="probe_reply", t_ms="4009")]
        failures, _ = sim.failure_schedule(self.world(), self.obs, "grouped")
        self.assertTrue(failures["failure"])
        for event in failures["failure"]:
            self.assertIn(42, event["link"])
            self.assertNotIn(1000, event["link"])
            self.assertNotIn(41, event["link"])
            self.assertEqual((event["down_ms"], event["up_ms"]), (2000, 4000))

    def test_two_crossing_detectors_do_not_make_two_failures(self):
        self.obs["events"] = [dict(switch=str(s), port="1", state=state, cause="hello", t_ms=t)
                              for state, t in [("down", "3400"), ("up", "5011")] for s in (51, 52)]
        failures, _ = sim.failure_schedule(self.world(), self.obs, "isolated")
        self.assertEqual(failures["failure"], [dict(link=[51, 52], down_ms=3200, up_ms=5000)])
        grouped, _ = sim.failure_schedule(self.world(), self.obs, "grouped")
        self.assertEqual({tuple(e["link"]) for e in grouped["failure"]}, {(51, 52), (61, 62)})


if __name__ == "__main__":
    unittest.main()
