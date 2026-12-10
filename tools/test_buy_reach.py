import unittest

from tools import buy_reach as B
from tools.site import reach as R


def agreement(id_, terms=(), reads=()):
    return {"id": id_, "terms": list(terms), "reads": list(reads)}


class OnTime(unittest.TestCase):
    def test_unit_on_time_is_full(self):
        self.assertEqual(B.on_time_level(agreement(1, ["$0.50/Mb on time"]))[0], "full")

    def test_min_on_time_or_refund_is_partial(self):
        self.assertEqual(B.on_time_level(agreement(2, ["$0.85/Mb", "min on time 70%", "refund $10.00"]))[0], "partial")

    def test_plain_price_without_wording_is_none(self):
        self.assertEqual(B.on_time_level(agreement(3, ["$0.85/Mb"], ["pays $0.85 for every Mb"]))[0], "none")

    def test_text_wording_is_partial_until_checked(self):
        level, why = B.on_time_level(agreement(4, ["$0.80/Mb"], ["Buyer pays for each Mb that arrives on time."]))
        self.assertEqual(level, "partial")
        self.assertIn("not checked", why)

    def test_override_wins(self):
        self.assertEqual(B.on_time_level(agreement(1139, ["$0.80/Mb"]))[0], "full")


class Counting(unittest.TestCase):
    def link(self, rel, flow, level):
        return {"rel": rel, "flow": flow, "on_time": level}

    def test_buy_without_on_time_is_not_counted(self):
        self.assertEqual(B.counted_rels([self.link("provider", "we pay", "none")], "full"), set())

    def test_sales_and_free_peering_always_count(self):
        links = [self.link("customer", "they pay", "none"), self.link("peer", "none", "none")]
        self.assertEqual(B.counted_rels(links, "full"), {"customer", "peer"})

    def test_partial_counts_when_required_partial(self):
        self.assertEqual(B.counted_rels([self.link("provider", "we pay", "partial")], "partial"), {"provider"})

    def test_one_label_per_pair(self):
        self.assertEqual(B.label({"provider"}), "provider")
        self.assertEqual(B.label({"provider", "peer"}), "peer")
        self.assertEqual(B.label({"provider", "customer"}), "customer")
        self.assertIsNone(B.label(set()))


class Offered(unittest.TestCase):
    def setUp(self):
        # 2 sells to 3 (3 is 2's customer); 2 peers with 4; 4 buys from 5.
        edges = [R.edge(3, 2, "transit", "", ""), R.edge(2, 4, "peer", "", ""), R.edge(4, 5, "transit", "", "")]
        self.g = R.graph(edges, exclude={1})

    def test_hop_limit_one_is_the_neighbour_only(self):
        self.assertEqual(set(B.offered_within(self.g, 2, "provider", 1, {})), {2})

    def test_provider_offers_peers_within_two(self):
        self.assertEqual(set(B.offered_within(self.g, 2, "provider", 2, {})), {2, 3, 4})

    def test_peer_offers_only_its_customer_cone(self):
        self.assertEqual(set(B.offered_within(self.g, 2, "peer", 3, {})), {2, 3})

    def test_logged_paths_count_within_the_limit(self):
        self.assertEqual(set(B.offered_within(self.g, 2, "peer", 2, {2: [[2, 9, 8]]})), {2, 3, 9})


if __name__ == "__main__":
    unittest.main()
