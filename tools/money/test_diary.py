# Tests for the home-loss split into our deliberate Tier-1 drop and accidental loss.
import tempfile
import unittest
from pathlib import Path

from tools.money import diary, inputs, leaks, rules

ROOT = Path(__file__).resolve().parents[2]
LOGS = ROOT / "a4-notes/RoundLogs/r2"

DIARY_CSV = """t_ms,switch,record,port,state,cause,origin,detail
0,51,header,,,,,version=6
0,51,tier1_drop,,,,,classes=web/video/trading
"""
DROPS_CSV = """t_ms,switch,class,drop_switch,drop_as,reason,count,d_count
500,53,video,53,5,policy,10,10
1000,53,video,53,5,policy,90,80
1000,51,video,1000,100,queue_full,10,10
1000,51,calls,51,5,policy,4,4
1000,51,web,61,6,policy,5,5
"""


def samples(diary_text=DIARY_CSV, drops_text=DROPS_CSV, as_id=5):
    with tempfile.TemporaryDirectory() as folder:
        diary_csv, drops_csv = Path(folder, "diary.csv"), Path(folder, "drop_causes.csv")
        diary_csv.write_text(diary_text)
        drops_csv.write_text(drops_text)
        return diary.from_csv(diary_csv, drops_csv, as_id)


class DropSamplesTest(unittest.TestCase):
    def test_cumulative_counts_use_the_last_row(self):
        found = samples()
        self.assertEqual(found.intentional, {"video": 90})
        self.assertEqual(found.other["video"], 10)
        self.assertAlmostEqual(found.intentional_share("Video"), 0.9)

    def test_policy_drops_outside_the_drop_classes_or_our_as_are_accidental(self):
        found = samples()
        self.assertEqual(found.intentional_share("Calls"), 0.0)  # calls are not in the Tier-1 drop list
        self.assertEqual(found.intentional_share("Web"), 0.0)  # dropped by AS 6, not us

    def test_no_tier1_drop_record_means_nothing_is_intentional(self):
        found = samples(diary_text=DIARY_CSV.splitlines()[0] + "\n")
        self.assertEqual(found.intentional_share("Video"), 0.0)

    def test_no_samples_gives_no_share(self):
        self.assertIsNone(samples().intentional_share("Trading"))


class HomeSplitTest(unittest.TestCase):
    def setUp(self):
        self.rules = rules.load_rules(ROOT / "rules.json")
        self.statement = inputs.load_statement(LOGS / "statement-w1-r2.json")
        self.readings = inputs.load_readings(LOGS / "readings-w1-r2.csv")

    def test_split_sums_to_the_whole_shortfall(self):
        found = leaks.home_leaks(self.statement, self.rules, self.readings, samples())
        video = {leak.category: leak.dollars for leak in found if leak.item == "Video"}
        self.assertEqual(set(video), {leaks.HOME_INTENTIONAL, leaks.HOME_ACCIDENTAL})
        self.assertAlmostEqual(sum(video.values()), 1259.83 - 930.88, delta=0.1)
        self.assertGreater(video[leaks.HOME_INTENTIONAL], video[leaks.HOME_ACCIDENTAL])

    def test_metered_late_and_lost_stay_accidental(self):
        everything_ours = DROPS_CSV.replace("1000,100,queue_full,10", "53,5,policy,0")
        found = leaks.home_leaks(self.statement, self.rules, self.readings, samples(drops_text=everything_ours))
        accidental = next(leak for leak in found if leak.item == "Video" and leak.category == leaks.HOME_ACCIDENTAL)
        metered = sum(r.late_mb + r.lost_mb for r in self.readings if r.class_name == "Video")
        self.assertAlmostEqual(accidental.dollars, metered, delta=0.01)

    def test_without_a_log_the_line_is_unsplit(self):
        found = leaks.home_leaks(self.statement, self.rules, self.readings, None)
        self.assertEqual({leak.category for leak in found}, {"home"})


@unittest.skipUnless(diary.DECODER.exists(), "a4_diary not built (make site builds it)")
class DecodedLogTest(unittest.TestCase):
    def test_round_2_video_loss_is_mostly_our_drop(self):
        found = diary.load(LOGS / "log-w1-r2.log", 5)
        self.assertIn("video", found.drop_classes)
        self.assertGreater(found.intentional_share("Video"), 0.95)


if __name__ == "__main__":
    unittest.main()
