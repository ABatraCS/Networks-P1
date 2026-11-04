"""Regression checks for generated counterfactuals and audit coverage semantics."""
import importlib.util
import struct
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location('suite', Path(__file__).with_name('truth-suite.py'))
suite = importlib.util.module_from_spec(spec)
spec.loader.exec_module(suite)


class TruthSuiteTests(unittest.TestCase):
    def test_counterfactuals_preserve_population(self):
        base = (suite.ROOT / 'worlds/truth-like/run1.toml').read_text()
        cases = suite.variants(base)
        self.assertEqual(len(cases), 22)
        for world, _ in cases.values():
            self.assertEqual(world.count('[[app]]'), 53)
            self.assertEqual(world.count('[[switch]]'), 15)
        self.assertIn('stop_ms = 40000', cases['login-continues'][0])
        self.assertIn('start_ms = 20000', cases['login-short-pause'][0])
        self.assertNotIn('steps = [[0, 2]]', cases['cam-normal-link'][0])
        self.assertEqual(cases['addresses-2'], suite.variants(base)['addresses-2'])

    def test_missing_is_not_zero_and_unnumbered_counts(self):
        with tempfile.TemporaryDirectory() as d:
            team, dump = Path(d) / 'team', Path(d) / 'dump'
            # One reported second: 100 B unnumbered ingress plus 900 B egress.
            team.write_bytes(bytes([4]) + struct.pack('<BHB', 0, 0, 2)
                             + struct.pack('<BBHI', 1, 0x81, 1, 100)
                             + struct.pack('<BBHI', 1, 0x41, 9, 900))
            dump.write_text('1 ns  HOST S0 p100 src=1 dst=2 proto=6 bytes=100 seq=none\n'
                            '1000000001 ns  HOST S0 p100 src=1 dst=2 proto=6 bytes=75 seq=none\n')
            report = suite.audit(team, dump, 'duration_ms = 2000\n[[switch]]\nid = 0\n[[switch]]\nid = 1\n')
            self.assertEqual(report['host_ingress_logged_bytes'], 100)
            self.assertEqual(report['absolute_byte_error_on_reported_windows'], 0)
            self.assertEqual(report['truth_bytes_in_missing_windows'], 75)
            self.assertEqual(report['missing_switch_seconds'], {'0': [1], '1': [0, 1]})


if __name__ == '__main__':
    unittest.main()
