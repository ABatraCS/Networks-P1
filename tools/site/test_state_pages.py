# Structure tests for the Agreements and Hardware tab pages: local-only URLs, the state API, as_of shown.
import re
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
PAGES = [HERE / "agreements.html", HERE / "hardware.html"]


class StatePagesTest(unittest.TestCase):
    def test_pages(self):
        for page in PAGES:
            html = page.read_text()
            with self.subTest(page=page.name):
                self.assertIsNone(re.search(r"https?://", html))
                self.assertIn("/api/game-state", html)
                self.assertIn("state.as_of", html)
                self.assertIn("await response.text()", html)
                self.assertIn("on the website", html)


if __name__ == "__main__":
    unittest.main()
