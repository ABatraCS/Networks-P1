# Tests for the border report: loading border-wW-rR.csv and flagging neighbours that drop or delay our traffic.
import tempfile
import unittest
from pathlib import Path

from tools.site import border_report as br

US, THEM = 13, 11
TARGET_MS = {1: 200, 2: 400, 3: 80, 4: 30}  # rules.json classes[].target_ms
HEADER = "from,from_team,to,to_team,class,class_name,bytes,to_them,announced,unannounced,lost_inside,inside_ms,others_inside_ms\n"


def row(class_id, name, mb, lost_mb=0.0, inside_ms=5.0, others_ms=5.0, src=US, dst=THEM):
    return br.BorderRow(src, dst, class_id, name, mb, lost_mb, inside_ms, others_ms)


def flags(*rows):
    return br.flags(list(rows), US, THEM, TARGET_MS)


class DropFlagTest(unittest.TestCase):
    def test_class_losing_over_a_quarter_inside_them_is_flagged(self):
        self.assertEqual(flags(row(2, "Video", 107.5, lost_mb=52.5), row(1, "Web", 40.0, lost_mb=2.0)),
                         ["Drops our traffic inside them: Video 49% (52.5 of 107.5 Mb)"])

    def test_loss_of_exactly_a_quarter_is_not_flagged(self):
        self.assertEqual(flags(row(1, "Web", 40.0, lost_mb=10.0)), [])

    def test_loss_inside_us_of_their_traffic_is_not_flagged(self):
        self.assertEqual(flags(row(2, "Video", 100.0, lost_mb=90.0, src=THEM, dst=US)), [])

    def test_several_dropped_classes_share_one_flag(self):
        self.assertEqual(flags(row(2, "Video", 100.0, lost_mb=50.0), row(4, "Trading", 1.6, lost_mb=0.48)),
                         ["Drops our traffic inside them: Video 50% (50.0 of 100.0 Mb); Trading 30% (0.5 of 1.6 Mb)"])


class SlowFlagTest(unittest.TestCase):
    def test_class_twice_as_slow_as_others_traffic_is_flagged(self):
        self.assertEqual(flags(row(1, "Web", 16.9, inside_ms=46.8, others_ms=15.2)),
                         ["Slow inside them: Web 46.8 ms (others' 15.2 ms, target 200 ms)"])

    def test_twice_as_slow_but_under_ten_ms_more_is_not_flagged(self):
        self.assertEqual(flags(row(4, "Trading", 1.0, inside_ms=11.0, others_ms=1.6)), [])

    def test_class_using_half_its_target_inside_them_is_flagged(self):
        self.assertEqual(flags(row(4, "Trading", 8.6, inside_ms=29.1, others_ms=24.2)),
                         ["Slow inside them: Trading 29.1 ms (others' 24.2 ms, target 30 ms)"])

    def test_slow_class_with_no_others_traffic_says_so(self):
        self.assertEqual(flags(row(4, "Trading", 1.0, inside_ms=20.0, others_ms=None)),
                         ["Slow inside them: Trading 20.0 ms (no others' traffic, target 30 ms)"])

    def test_class_with_no_delivered_traffic_has_no_time_to_judge(self):
        self.assertEqual(flags(row(2, "Video", 10.0, inside_ms=None, others_ms=None)), [])


class LoadTest(unittest.TestCase):
    def test_bytes_become_mb_and_blank_times_none(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "border-w3-r7.csv"
            path.write_text(HEADER + "13,JalebiStreet,11,Network Champions,2,Video,13440000,4090000,9350000,0,6560000,35.0,\n")
            [loaded] = br.load(path)
        self.assertEqual((loaded.src, loaded.dst, loaded.class_id, loaded.class_name), (13, 11, 2, "Video"))
        self.assertAlmostEqual(loaded.mb, 107.52)
        self.assertAlmostEqual(loaded.lost_mb, 52.48)
        self.assertEqual((loaded.inside_ms, loaded.others_inside_ms), (35.0, None))

    def test_malformed_report_is_a_value_error(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "border-w3-r7.csv"
            path.write_text("from,to\n13,11\n")
            with self.assertRaises(ValueError):
                br.load(path)


if __name__ == "__main__":
    unittest.main()
