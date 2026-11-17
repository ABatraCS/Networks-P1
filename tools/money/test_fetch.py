# Tests for saving statements and readings from the read API as round files.
import json
import tempfile
import unittest
from pathlib import Path

from tools.money import fetch

CSV = "from,from_team,to,to_team\n1,A,2,B\n"


def fake_api(statements):
    calls = []

    def get(path):
        calls.append(path)
        if path == "/api/state":
            return {"statements": statements}
        if path.startswith("/api/readings.csv?"):
            return CSV
        raise AssertionError(f"unexpected request {path}")

    return get, calls


class FetchTest(unittest.TestCase):
    def test_writes_each_statement_and_its_readings(self):
        get, calls = fake_api([{"round": 2, "world": 3, "score": 10.0, "statement": {"utility": 5}}])
        with tempfile.TemporaryDirectory() as tmp:
            written = fetch.fetch_rounds(Path(tmp), get)
            statement = json.loads((Path(tmp) / "statement-w3-r2.json").read_text())
            readings = (Path(tmp) / "readings-w3-r2.csv").read_text()
        self.assertEqual(statement, {"utility": 5})
        self.assertEqual(readings, CSV)
        self.assertEqual(calls, ["/api/state", "/api/readings.csv?r=2&w=3"])
        self.assertEqual(written, [(3, 2)])

    def test_saves_state_without_statement_bodies(self):
        get, _ = fake_api([{"round": 2, "world": 3, "score": 10.0, "statement": {"utility": 5}}])
        with tempfile.TemporaryDirectory() as tmp:
            fetch.fetch_rounds(Path(tmp), get)
            state = json.loads((Path(tmp) / "state.json").read_text())
        self.assertEqual(state["statements"], [{"round": 2, "world": 3, "score": 10.0}])

    def test_skips_readings_already_saved(self):
        get, calls = fake_api([{"round": 1, "world": 1, "score": 0.0, "statement": {}}])
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "readings-w1-r1.csv").write_text("kept")
            fetch.fetch_rounds(Path(tmp), get)
            kept = (Path(tmp) / "readings-w1-r1.csv").read_text()
        self.assertEqual(kept, "kept")
        self.assertEqual(calls, ["/api/state"])

    def test_statement_without_body_raises(self):
        get, _ = fake_api([{"round": 1, "world": 1, "score": 0.0}])
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(ValueError):
            fetch.fetch_rounds(Path(tmp), get)


if __name__ == "__main__":
    unittest.main()
