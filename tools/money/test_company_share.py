# Tests for inverting the company share formula and the q gain.
import math
import unittest

from tools.money import company_share


class CompanyShareTest(unittest.TestCase):
    def test_others_q2_inverts_formula(self):
        earned = 800 * 0.36 / 1.56
        self.assertAlmostEqual(company_share.others_q2(800, earned, 0.6), 1.2, places=6)

    def test_zero_q_gives_unknown_others(self):
        self.assertIsNone(company_share.others_q2(800, 0.0, 0.0))
        self.assertIsNone(company_share.others_q2(800, 0.0, 0.5))

    def test_gain_for_dq_caps_at_one(self):
        capped = company_share.gain_for_dq(800, 0.95, 1.2, dq=0.1)
        at_one = company_share.gain_for_dq(800, 0.9, 1.2, dq=0.1)
        self.assertAlmostEqual(capped, 800 * 1 / 2.2 - 800 * 0.9025 / (0.9025 + 1.2))
        self.assertGreater(at_one, 0)

    def test_gain_zero_when_no_competition_and_no_q(self):
        self.assertEqual(company_share.gain_for_dq(800, 0.0, 0.0, dq=0.0), 0.0)
        self.assertTrue(math.isfinite(company_share.gain_for_dq(800, 0.5, 0.0)))
