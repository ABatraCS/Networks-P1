"""Team-defined agreement priorities, checked with one read-API state request."""
import json
import subprocess
import sys
import threading
import time
from pathlib import Path

from tools.sell_list import caches
from tools.traffic.routes import agreement_links

ROOT = Path(__file__).resolve().parents[2]
RULES = json.loads((ROOT / "rules.json").read_text())
LAST_ROUND = RULES["scoring"]["rounds_counted"]
CONNECTIVITY_KINDS = ("peer", "paid_peering", "transit")
REFRESH_SECONDS = 5  # At most 12 requests/minute here, below the API's 30/minute team limit.


def renewal(file, upcoming):
    """Project a signed file's next term, without changing observed link activity.

    Programmable-agreement brief sections 1/6: only files auto-renew; old
    forms end. A missing renewal field is unknown, not consent to renew.
    """
    term = file.get("in_force")
    result = dict(state="unknown", term=term, next_term=None,
                  declined_by=file.get("renewal_declined_by"),
                  withdrawal_requested_by=file.get("withdraw_asked"))
    if file.get("status") != "signed":
        result["state"] = "not signed"
        return result
    if not (isinstance(term, list) and len(term) == 2
            and all(type(n) is int and n > 0 for n in term) and term[0] <= term[1]):
        return result
    first, last = term
    if upcoming > LAST_ROUND or (file.get("ends_before") is not None and upcoming >= file["ends_before"]):
        result["state"] = "ended"
    elif upcoming < first:
        result["state"] = "future"
    elif upcoming <= last:
        result["state"] = "in term"
    elif result["declined_by"]:
        result["state"] = "declined"
    elif "renewal_declined_by" in file and type(file.get("rounds")) is int and 1 <= file["rounds"] <= 3:
        # Match the next cutoff even if the API retains an earlier term.
        length = file["rounds"]
        start = last + 1 + ((upcoming - last - 1) // length) * length
        result.update(state="expected", next_term=[start, min(start + length - 1, LAST_ROUND)])
    return result


def report(state):
    me, upcoming = state["team"], state["next_round"]["n"]
    urgent, covered, extras, renewals = [], [], [], []
    for world_id, world in sorted(state["worlds"].items(), key=lambda item: int(item[0])):
        world_number = int(world_id)
        seat = world["seat"]
        links = agreement_links(state, world_id, upcoming)
        files = {a["id"]: a for a in state.get("agreement_files", []) if int(a["world"]) == world_number}
        renewal_info = {id: renewal(f, upcoming) for id, f in files.items()}
        for id, f in files.items():
            info = renewal_info[id]
            if f.get("status") == "signed" and (info["state"] not in ("in term", "future")
                                                or info["declined_by"] or info["withdrawal_requested_by"]):
                renewals.append(dict(world=world_number, id=id, file=f.get("file"),
                                     parties=[p["team"] for p in f.get("parties", [])],
                                     kinds=sorted({leg[2] for leg in f.get("links") or []}), **info))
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
                result["renewal"] = renewal_info[link["id"]]
            else:
                result["waiting_on"], result["waiting_on_us"] = [], False
            return result

        def goal(priority, target, matching, **fields):
            active = [describe(l) for l in matching if l["active"]
                      and (l["source"] != "file" or renewal_info[l["id"]]["state"] == "in term")]
            pending = [describe(l) for l in matching if l["source"] == "file" and l["status"] == "open"
                       and (not l.get("in_force") or l["in_force"][0] <= upcoming <= l["in_force"][1])]
            renewing = [describe(l) for l in matching if l["source"] == "file"
                        and renewal_info[l["id"]]["state"] == "expected"]
            ended = [describe(l) for l in matching if not l["active"]
                     and (l["source"] == "old form" or
                          (l["status"] == "signed" and renewal_info[l["id"]]["state"] != "expected"))]
            applicable = active + renewing + pending
            for l in applicable:
                used.add(link_key(l))
            status = "covered" if active or renewing else "pending" if pending else "missing"
            row = dict(world=world_number, priority=priority, target=target, status=status,
                       active=active, renewing=renewing, pending=pending, ended=ended,
                       renewal_only=bool(renewing and not active),
                       via=sorted({l["kind"] for l in (active + renewing or pending)}), **fields)
            (covered if active or renewing else urgent).append(row)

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
                        and l["kind"] in CONNECTIVITY_KINDS]
            other = [describe(l) for l in links if {l["buyer"], l["seller"]} == {me, team}
                     and l["kind"] not in CONNECTIVITY_KINDS and l["active"]]
            goal(priority, f"Connect with {team}", matching, partner=team, as_id=as_id,
                 note="Same sector" if priority == 1 else "Neighbour outside our sector", other_links=other)

        backup = [l for l in links if l["buyer"] == me and l["kind"] in ("backup", "backup_transit")]
        candidates = [n["team"] for n in world.get("map", []) if n.get("team") and n["sector"] == seat["sector"]
                      and n["slot"] // 2 != seat["slot"] // 2]
        goal(3, "Buy at least one backup transit", backup,
             note="One signed purchase covers this target. Opposite-pass sector partners can survive our pass failing.",
             candidates=candidates)

        # Every team we share a cache with pays for it [user, 2026-11-30]: a cache-access file
        # (terms carry cache_mb; its link is labelled peer) or a transit file in which they buy from us.
        cache_ids = {id for id, f in files.items() if any(t[0] == "cache_mb" for t in f.get("terms") or [])}
        sharing = sorted({t for teams in caches(state, world_id, me, world, RULES["world"]["ixps"]).values()
                          for t in teams})
        for team in sharing:
            matching = []
            for l in links:
                if l["source"] != "file":
                    continue
                if l["id"] in cache_ids and {l["buyer"], l["seller"]} == {me, team}:
                    used.add(link_key(l))
                    matching.append(dict(l, kind="cache_access"))
                elif l["kind"] == "transit" and l["buyer"] == team and l["seller"] == me:
                    matching.append(l)
            as_id = next((n["as_id"] for n in world.get("map", []) if n.get("team") == team), 0)
            # What to do about it before the 9:50 PM sync [user, 2026-11-30].
            signed = [l for l in matching if l["source"] == "file" and l.get("status") == "signed"]
            open_ids = sorted({l["id"] for l in matching if l["source"] == "file" and l.get("status") == "open"})
            if signed:
                todo = "Covered: the 9:50 sync allows its cache traffic."
            elif len(open_ids) > 1:
                todo = (f"{len(open_ids)} offers up ({', '.join(f'#{i}' for i in open_ids)}): withdraw all but one, "
                        "or signing both bills twice. Then nudge them to sign before 9:50.")
            elif open_ids:
                todo = f"Offer #{open_ids[0]} is up but unsigned: nudge {team} to sign before 9:50."
            else:
                todo = "Nothing offered: upload their file if they replied, or its cache traffic is blocked at 9:50."
            goal(4, f"Cache access or transit for {team}", matching, partner=team, as_id=as_id,
                 note="Shares our cache: needs a signed cache-access file, or transit bought from us. " + todo)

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
                urgent=sorted(urgent, key=ordering), covered=sorted(covered, key=ordering), extras=extras,
                renewals=sorted(renewals, key=lambda r: (r["world"], r["id"])))


def read_live():
    result = subprocess.run([sys.executable, str(ROOT / "harness/tools/na4.py"), "state"],
                            capture_output=True, text=True, timeout=35)
    if result.returncode:
        # No raw subprocess output in an HTTP response: keep credentials and tracebacks private.
        error = result.stderr.strip()
        if error.startswith("NA4_KEY"):
            raise ValueError("Check NA4_KEY in the server environment or the repository .env file. Never paste the key into chat.")
        if error.startswith("401:"):
            raise ValueError("The read API refused the key. Replace it manually in the environment or .env file.")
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
