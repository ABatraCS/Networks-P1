# Structure tests for the Money tab page: required sections and local-only URLs.
import re
import unittest
from pathlib import Path

PAGE = Path(__file__).resolve().parent / "money.html"


class MoneyPageTest(unittest.TestCase):
    def test_page_has_sections(self):
        html = PAGE.read_text()
        for section_id in ("season", "top-leaks", "drilldown"):
            with self.subTest(section_id=section_id):
                self.assertRegex(html, rf'id="{section_id}"')

    def test_page_uses_only_local_urls(self):
        self.assertIsNone(re.search(r"https?://", PAGE.read_text()))

    def test_page_reads_season_api(self):
        self.assertIn("/api/season", PAGE.read_text())


if __name__ == "__main__":
    unittest.main()
