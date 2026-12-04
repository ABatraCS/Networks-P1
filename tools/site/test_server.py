# Tests for the local tools site: shell, tab files, season API, localhost binding.
import json
import tempfile
import threading
import unittest
from unittest.mock import patch
import urllib.error
import urllib.request
from pathlib import Path

from tools.site import server, tabs

REPO_ROOT = Path(__file__).resolve().parents[2]
R2_LOGS = REPO_ROOT / "a4-notes" / "RoundLogs"


class running_server:
    def __init__(self, roots, replay_roots=()):
        self.httpd = server.make_server(0, roots, replay_roots=replay_roots)

    def __enter__(self):
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()
        return f"http://127.0.0.1:{self.httpd.server_address[1]}"

    def __exit__(self, *exc):
        self.httpd.shutdown()
        self.httpd.server_close()


def fetch(url):
    try:
        with urllib.request.urlopen(url) as response:
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as error:
        with error:
            return error.code, error.headers, error.read()


class ServerTest(unittest.TestCase):
    def test_root_serves_shell(self):
        with running_server([]) as base:
            status, headers, body = fetch(base + "/")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "text/html; charset=utf-8")
        for _, label, _ in tabs.TABS:
            self.assertIn(label.encode(), body)

    def test_tab_serves_registered_file(self):
        with running_server([]) as base:
            status, _, body = fetch(base + "/tab/microwave")
        self.assertEqual(status, 200)
        microwave = next(path for slug, _, path in tabs.TABS if slug == "microwave")
        self.assertEqual(body, microwave.read_bytes())

    def test_unknown_and_traversal_are_404(self):
        with running_server([]) as base:
            for path in ("/tab/nope", "/tab/../rules.json", "/rules.json"):
                with self.subTest(path=path):
                    self.assertEqual(fetch(base + path)[0], 404)

    def test_season_api(self):
        with running_server([R2_LOGS]) as base:
            status, headers, body = fetch(base + "/api/season")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "application/json")
        rounds = json.loads(body)["rounds"]
        round_two_worlds = {entry["world"] for entry in rounds if entry["round"] == 2}
        self.assertEqual(round_two_worlds, {1, 2, 3, 4})

    def test_round_api_reports_reconcile_error(self):
        statement = json.loads((R2_LOGS / "r2" / "statement-w3-r2.json").read_text())
        statement["utility"] += 50
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "statement-w3-r2.json").write_text(json.dumps(statement))
            with running_server([Path(tmp)]) as base:
                status, _, body = fetch(base + "/api/season")
        self.assertEqual(status, 200)
        self.assertIn("error", json.loads(body)["rounds"][0])

    def test_game_state_serves_saved_state(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "state.json").write_text(json.dumps({"team": "T", "as_of": "x"}))
            with running_server([Path(tmp)]) as base:
                status, headers, body = fetch(base + "/api/game-state")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "application/json")
        self.assertEqual(json.loads(body)["team"], "T")

    def test_game_state_missing_is_404(self):
        with tempfile.TemporaryDirectory() as tmp, running_server([Path(tmp)]) as base:
            status, _, body = fetch(base + "/api/game-state")
        self.assertEqual(status, 404)
        self.assertIn(b"make site", body)

    def test_partner_exposure_api(self):
        with tempfile.TemporaryDirectory() as tmp, running_server([Path(tmp)]) as base:
            status, _, body = fetch(base + "/api/partner-exposure")
            self.assertEqual(status, 404)
            self.assertIn(b"make site", body)
            (Path(tmp) / "state.json").write_text(json.dumps({
                "team": "JalebiStreet", "as_of": "x", "next_round": {"n": 5}, "agreements": [], "agreement_files": [],
                "worlds": {"1": {"seat": {"as_id": 5}, "map": [{"as_id": 6, "team": "Bmobile"}]}}}))
            status, headers, body = fetch(base + "/api/partner-exposure")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "application/json")
        self.assertEqual(json.loads(body)["worlds"]["1"]["our_as"], 5)

    def test_replay_pages_receive_explicit_replay_roots(self):
        saved = Path("saved-replays")
        for endpoint, builder in (("network", "tools.network.build.build"), ("traffic", "tools.traffic.build.build"),
                                  ("private-interconnect", "tools.site.interconnect.build")):
            with self.subTest(endpoint=endpoint), patch(builder, return_value={"rounds": [], "source": "saved replay"}) as build:
                with running_server([], replay_roots=[saved]) as base:
                    status, headers, body = fetch(base + "/api/" + endpoint)
                self.assertEqual(status, 200)
                self.assertEqual(headers["Content-Type"], "application/json")
                self.assertEqual(json.loads(body)["source"], "saved replay")
                self.assertEqual(build.call_args.kwargs["replay_roots"], [saved])

    def test_network_tab_is_served(self):
        with running_server([]) as base:
            status, headers, body = fetch(base + "/tab/network")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "text/html; charset=utf-8")
        self.assertIn(b"/api/network", body)

    def test_binds_localhost(self):
        with running_server([]):
            pass
        httpd = server.make_server(0, [])
        self.addCleanup(httpd.server_close)
        self.assertEqual(httpd.server_address[0], "127.0.0.1")


if __name__ == "__main__":
    unittest.main()
