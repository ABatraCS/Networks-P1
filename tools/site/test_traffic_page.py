# Structure tests for the Traffic tab page: local-only URLs, the API it reads, and error handling.
import re
import unittest
from pathlib import Path

PAGE = Path(__file__).resolve().parent / "traffic.html"


class TrafficPageTest(unittest.TestCase):
    def test_page_uses_only_local_urls(self):
        self.assertIsNone(re.search(r"https?://", PAGE.read_text()))

    def test_page_reads_traffic_api(self):
        self.assertIn('fetch("/api/traffic")', PAGE.read_text())

    def test_error_shows_response_body(self):
        self.assertIn("await response.text()", PAGE.read_text())

    def test_page_has_controls_and_canvas(self):
        html = PAGE.read_text()
        for element_id in ("world", "round", "layer", "metric", "map", "reconcile"):
            with self.subTest(element_id=element_id):
                self.assertRegex(html, rf'id="{element_id}"')


if __name__ == "__main__":
    unittest.main()
