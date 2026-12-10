# Localhost-only server for the team tools site: tab shell, registered tab files, season API.
import argparse
import json
import logging
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))  # let `python3 tools/site/server.py` import tools.*

from tools.money import inputs, rules, summary
from tools.site import tabs
from tools.traffic import build as traffic

REPO_ROOT = tabs.REPO_ROOT
SHELL_FILE = Path(__file__).resolve().parent / "shell.html"
RULES_FILE = REPO_ROOT / "rules.json"
HTML = "text/html; charset=utf-8"
JSON = "application/json"
LOGGER = logging.getLogger("tools.site")


def make_handler(roots: list[Path], log_roots: list[Path] = (), replay_roots: list[Path] = ()):
    from tools.site.urgent import LiveCheck
    urgent_check = LiveCheck(roots)
    from tools.site.cache_partners import PartnerCheck
    partner_check = PartnerCheck(roots)
    tab_files = {slug: path for slug, _, path in tabs.TABS}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format, *args):
            LOGGER.info("%s %s", self.address_string(), format % args)

        def _send(self, status: int, content_type: str, body: bytes):
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def _route(self) -> tuple[int, str, bytes]:
            path = self.path.split("?", 1)[0]
            if path == "/":
                return 200, HTML, SHELL_FILE.read_bytes()
            if path.startswith("/tab/") and path[len("/tab/"):] in tab_files:
                return 200, HTML, tab_files[path[len("/tab/"):]].read_bytes()
            if path == "/api/urgent":
                status, result = urgent_check.get()
                return status, JSON, json.dumps(result).encode()
            if path == "/api/cache-partners":
                refresh = parse_qs(urlsplit(self.path).query).get("refresh") == ["1"]
                status, result = partner_check.get(refresh=refresh)
                return status, JSON, json.dumps(result).encode()
            if path == "/api/game-state":
                state = next((root / "state.json" for root in roots if (root / "state.json").is_file()), None)
                if state is None:
                    return 404, "text/plain; charset=utf-8", b"no state.json in the roots: run make site to read the API"
                return 200, JSON, state.read_bytes()
            if path == "/api/partner-exposure":
                from tools.site import partner_exposure
                try:
                    return 200, JSON, json.dumps(partner_exposure.build(roots)).encode()
                except ValueError as error:
                    return 404, "text/plain; charset=utf-8", str(error).encode()
            if path == "/api/hardware-analysis":
                from tools.site import hardware
                return 200, JSON, json.dumps(hardware.build(roots, replay_roots=replay_roots)).encode()
            if path == "/api/agreement-traffic":
                from tools.site import agreement_traffic
                return 200, JSON, json.dumps(agreement_traffic.build(roots, log_roots, replay_roots)).encode()
            if path == "/api/traffic":
                return 200, JSON, json.dumps(traffic.build(roots, list(log_roots), replay_roots=list(replay_roots))).encode()
            if path == "/api/trading":
                from tools.site import trading
                return 200, JSON, json.dumps(trading.build(roots, replay_roots=list(replay_roots))).encode()
            if path == "/assets/route-exposure.js":
                return 200, "text/javascript; charset=utf-8", (REPO_ROOT / "tools/site/route-exposure.js").read_bytes()
            if path == "/api/route-exposure":
                from tools.traffic import routes
                return 200, JSON, json.dumps(routes.build(roots, log_roots)).encode()
            if path == "/api/reach":
                from tools.site import reach
                try:
                    return 200, JSON, json.dumps(reach.build(roots, log_roots, replay_roots)).encode()
                except ValueError as error:
                    return 404, "text/plain; charset=utf-8", str(error).encode()
            if path == "/api/network":
                from tools.network import build as network
                return 200, JSON, json.dumps(network.build(roots, replay_roots=list(replay_roots))).encode()
            if path == "/api/private-interconnect":
                from tools.site import interconnect
                return 200, JSON, json.dumps(interconnect.build(roots, replay_roots=list(replay_roots))).encode()
            if path == "/api/season":
                data = summary.season(inputs.find_rounds(roots, log_roots), rules.load_rules(RULES_FILE))
                return 200, JSON, json.dumps(data).encode()
            return 404, "text/plain; charset=utf-8", b"not found"

        def do_GET(self):
            try:
                status, content_type, body = self._route()
            except Exception as error:
                LOGGER.exception("request failed: %s", self.path)
                status, content_type, body = 500, "text/plain; charset=utf-8", f"server error: {error}".encode()
            self._send(status, content_type, body)

    return Handler


def make_server(port: int, roots: list[Path], log_roots: list[Path] = (), replay_roots: list[Path] = ()) -> ThreadingHTTPServer:
    handler = make_handler([Path(root) for root in roots], [Path(root) for root in log_roots], [Path(root) for root in replay_roots])
    return ThreadingHTTPServer(("127.0.0.1", port), handler)


def main():
    logging.basicConfig(level=logging.INFO)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8356)
    parser.add_argument("--roots", nargs="+", type=Path, default=[REPO_ROOT / "runs"], help="folders of statement and readings files (default: runs)")
    parser.add_argument("--log-roots", nargs="*", type=Path, default=[], help="folders searched for website logs")
    parser.add_argument("--replay-roots", nargs="*", type=Path, default=[REPO_ROOT / "runs"], help="folders searched for downloaded replay files")
    args = parser.parse_args()
    httpd = make_server(args.port, args.roots, args.log_roots, args.replay_roots)
    print(f"serving on http://127.0.0.1:{httpd.server_address[1]}")
    httpd.serve_forever()


if __name__ == "__main__":
    main()
