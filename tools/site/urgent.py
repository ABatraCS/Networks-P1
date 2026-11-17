"""Team-defined agreement priorities, checked with one read-API state request."""
import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

from tools.traffic.routes import agreement_links

ROOT = Path(__file__).resolve().parents[2]
REFRESH_SECONDS = 5  # At most 12 requests/minute here, below the API's 30/minute team limit.


def report(state):
    me, upcoming = state["team"], state["next_round"]["n"]
    urgent, covered, extras = [], [], []
    for world_id, world in sorted(state["worlds"].items(), key=lambda item: int(item[0])):
        world_number = int(world_id)
        seat = world["seat"]
        links = agreement_links(state, world_id, upcoming)
        files = {a["id"]: a for a in state.get("agreement_files", []) if int(a["world"]) == world_number}
        used = set()
        def link_key(link):
            return (link["source"], link["id"], link["buyer"], link["seller"], link["kind"])

        def describe(link):
            result = dict(link)
            if link["source"] == "file":
                file = files[link["id"]]
                result["waiting_on"] = [p["team"] for p in file.get("parties", []) if not p.get("signed")]
                result["waiting_on_us"] = me in result["waiting_on"]
                result["file"] = file.get("file")
            else:
                result["waiting_on"], result["waiting_on_us"] = [], False
            return result

        def goal(priority, target, matching, **fields):
            active = [describe(l) for l in matching if l["active"]]
            pending = [describe(l) for l in matching if l["source"] == "file" and l["status"] == "open"]
            applicable = active + pending
            for l in applicable:
                used.add(link_key(l))
            status = "covered" if active else "pending" if pending else "missing"
            row = dict(world=world_number, priority=priority, target=target, status=status,
                       active=active, pending=pending, **fields)
            (covered if active else urgent).append(row)

        # The map establishes sector membership; neighbours includes any reachable far-port seats.
        targets = {n["as_id"]: n for n in world.get("neighbours", []) if n["as_id"] != seat["as_id"]}
        targets.update({n["as_id"]: n for n in world.get("map", [])
                        if n["sector"] == seat["sector"] and n["as_id"] != seat["as_id"]})
        for as_id, neighbour in sorted(targets.items()):
            team = neighbour.get("team")
            if not team:
                extras.append(dict(world=world_number, target=f"AS{as_id}: unclaimed seat", status="unavailable",
                                   note="No named team to sign a peering agreement."))
                continue
            priority = 1 if neighbour["sector"] == seat["sector"] else 2
            matching = [l for l in links if {l["buyer"], l["seller"]} == {me, team}
                        and l["kind"] in ("peer", "paid_peering")]
            other = [describe(l) for l in links if {l["buyer"], l["seller"]} == {me, team}
                     and l["kind"] not in ("peer", "paid_peering") and l["active"]]
            goal(priority, f"Peer with {team}", matching, partner=team, as_id=as_id,
                 note="Same sector" if priority == 1 else "Neighbour outside our sector", other_links=other)

        backup = [l for l in links if l["buyer"] == me and l["kind"] in ("backup", "backup_transit")]
        candidates = [n["team"] for n in world.get("map", []) if n.get("team") and n["sector"] == seat["sector"]
                      and n["slot"] // 2 != seat["slot"] // 2]
        goal(3, "Buy at least one backup transit", backup,
             note="One signed purchase covers this target. Opposite-pass sector partners can survive our pass failing.",
             candidates=candidates)

        for file in files.values():
            if file.get("status") not in ("open", "signed"):
                continue
            file_links = [l for l in links if l["source"] == "file" and l["id"] == file["id"]]
            extra_links = [l for l in file_links if link_key(l) not in used]
            if file_links and not extra_links:
                continue
            extras.append(dict(world=world_number, target=file.get("file") or f"File {file['id']}",
                               id=file["id"], status=file["status"],
                               note="Outside the three priority targets (may still carry obligations).",
                               links=[describe(l) for l in extra_links],
                               waiting_on=[p["team"] for p in file.get("parties", []) if not p.get("signed")]))
        for link in links:
            if link["source"] == "old form" and link["active"] and link_key(link) not in used:
                extras.append(dict(world=world_number, target=f"Old-form {link['kind']} agreement {link['id']}",
                                   status="active", links=[describe(link)], note="Outside the three priority targets."))
        for offer in state.get("offers", []):
            if int(offer["world"]) == world_number and offer.get("status") == "open":
                extras.append(dict(world=world_number, target=f"Old-form offer {offer['id']}", status="open",
                                   note="No structured signed links: not counted as coverage or a matching pending file."))
    ordering = lambda r: (r["priority"], r["world"], r.get("as_id", 0))
    return dict(team=me, as_of=state.get("as_of"), next_round=state["next_round"],
                urgent=sorted(urgent, key=ordering), covered=sorted(covered, key=ordering), extras=extras)


def read_live():
    if not os.environ.get("NA4_KEY", "").startswith("na4_"):
        raise ValueError("NA4_KEY is not set in the server environment. Start the server from your terminal with NA4_KEY set; never paste the key into chat.")
    result = subprocess.run([sys.executable, str(ROOT / "harness/tools/na4.py"), "state"],
                            capture_output=True, text=True, timeout=35)
    if result.returncode:
        # No raw subprocess output in an HTTP response: keep credentials and tracebacks private.
        error = result.stderr.strip()
        if error.startswith("401:"):
            raise ValueError("The read API refused the key. Replace it manually, then restart the server with NA4_KEY set.")
        if error.startswith("429:"):
            raise ValueError("The read API rate limit was reached. Wait at least a minute before refreshing.")
        raise ValueError("The read-only API request failed. Check the server's network access and API configuration.")
    state = json.loads(result.stdout)
    if not state.get("as_of"):
        raise ValueError("The API response has no as_of timestamp; freshness cannot be established.")
    return state


class LiveCheck:
    def __init__(self, roots, reader=None, clock=time.monotonic):
        self.roots, self.reader, self.clock = roots, reader or read_live, clock
        self.lock = threading.Lock()
        self.last_attempt = None
        self.last_report = None

    def saved(self):
        if self.last_report is not None:
            return self.last_report
        for root in self.roots:
            path = Path(root) / "state.json"
            if path.is_file():
                try:
                    return report(json.loads(path.read_text()))
                except (OSError, ValueError, KeyError, TypeError):
                    return None
        return None

    def get(self):
        with self.lock:
            now = self.clock()
            if self.last_attempt is not None and now - self.last_attempt < REFRESH_SECONDS:
                return 429, dict(live=False, error="Refreshes are limited to one per five seconds. No new API request was made.", report=self.saved())
            self.last_attempt = now
            try:
                data = report(self.reader())
            except (OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired) as error:
                return 503, dict(live=False, error=str(error), report=self.saved())
            self.last_report = data
            return 200, dict(live=True, report=data)
