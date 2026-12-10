"""Route map: which AS we reach through which first hop, joined to that first hop's agreements.

Reads only saved files (state.json, statements, switch logs, saved ledger pages); never the website.
Routes are the ones our switch logged at t_ms=0 of the latest round with a log in each
world (post-rank selections, collapsed to one route per destination). Terms are known
for the first hop only: what a first hop pays onward is its own business.
"""
import json
import re
from collections import deque
from pathlib import Path

from tools.cfsim.cfsim import adjacent, ixps_of
from tools.money import inputs
from tools.traffic import routes as routes_mod

ROOT = Path(__file__).resolve().parents[2]
TIER1 = 100
HUE_SLOTS = 3  # categorical cap for all-pairs forms (dataviz palette); further carriers fold to "other"
ROUTE_RELS = ("customer", "peer", "provider")


# ---- routes -------------------------------------------------------------------------------

def collapse(rows, our_as):
    """routes_offered rows -> (routes, backup_self, tier1_rows).

    routes: one entry per (destination, first hop, rel, path), prefixes merged; a destination
    with more than one entry has conflicting selections and keeps them all.
    backup_self: backup rows whose path ends at our own AS (the path between our towns).
    """
    grouped, backups, tier1 = {}, {}, set()
    for row in rows:
        path = [int(n) for n in str(row["as_path"]).split()]
        rel = row["rel"]
        if not path:
            continue
        if rel == "tier1" or path == [TIER1]:
            tier1.add(row["prefix"])
            continue
        if rel == "backup" and path[-1] == our_as:
            backups.setdefault(tuple(path), set()).add(row["prefix"])
            continue
        if rel not in ROUTE_RELS and rel != "backup":
            continue
        key = (path[-1], path[0], rel, tuple(path))
        grouped.setdefault(key, set()).add(row["prefix"])
    routes = [{"dest": d, "first_hop": h, "rel": r, "as_path": list(p), "prefixes": sorted(px)}
              for (d, h, r, p), px in sorted(grouped.items())]
    counts = {}
    for r in routes:
        counts[r["dest"]] = counts.get(r["dest"], 0) + 1
    for r in routes:
        r["conflicting"] = counts[r["dest"]] > 1
    backup_self = [{"via": p[0], "as_path": list(p), "prefixes": sorted(px)} for p, px in sorted(backups.items())]
    return routes, backup_self, sorted(tier1)


def tier1_default(map_rows, routes, our_as):
    """Map ASes with no logged route: they go out the Tier-1 default 0.0.0.0/0."""
    logged = {r["dest"] for r in routes}
    return sorted(m["as_id"] for m in map_rows if m["as_id"] not in logged and m["as_id"] != our_as)


def assign_hues(first_hops):
    """Hue slots for carriers (first hops that reach other ASes): most carried first, ties by AS id."""
    carriers = sorted((h for h in first_hops if h["carries"] and h["as_id"] != TIER1),
                      key=lambda h: (-len(h["carries"]), h["as_id"]))
    for i, h in enumerate(carriers):
        h["hue"] = i + 1 if i < HUE_SLOTS else "other"
    for h in first_hops:
        h.setdefault("hue", "tier1" if h["as_id"] == TIER1 else None)


# ---- agreements ---------------------------------------------------------------------------

def covers(span, n):
    return isinstance(span, (list, tuple)) and len(span) == 2 and span[0] <= n <= span[1]


def renews(f, n):
    """R19: a signed file whose term ends the round before n renews into n unless either side declined."""
    span = f.get("in_force")
    return f.get("status") == "signed" and isinstance(span, list) and span[1] == n - 1 and not f.get("renewal_declined_by")


def fmt_num(value):
    x = float(value)
    return f"{x:.2f}"


def fmt_term(name, unit, value):
    unit = unit or ""
    label = name.replace("_", " ")
    if unit.startswith("$/"):
        price = f"${fmt_num(value)}/{unit[2:]}"
        return price if name == "price" else f"{label.removeprefix('price ')} {price}"
    if unit == "$":
        return f"{label} ${fmt_num(value)}"
    if unit == "fraction":
        return f"{label} {float(value) * 100:g}%"
    return f"{label} {value} {unit}".strip()


def _resolve(f, team):
    aliases = dict(zip(f.get("parties_as_written") or [], [p["team"] for p in f.get("parties") or []]))
    return aliases.get(team, team)


def _money_flow(kind, buyer, seller, priced, us, them):
    if kind == "peer" and not priced:
        return "none"
    if kind == "peer":  # paid peering: the excess sender pays; the file names the expected payer first
        return "they pay" if buyer == them else "we pay" if buyer == us else "other"
    if buyer == us and seller == them:
        return "we pay"
    if buyer == them and seller == us:
        return "they pay"
    return "other"


def file_entry(f, us, them, logged_round, n):
    """One agreement file between us and `them`, with legs restricted to the two of us."""
    terms = [fmt_term(name, unit, value) for name, unit, value, *_ in (f.get("terms") or [])]
    priced = any("$" in (t[1] or "") for t in (f.get("terms") or []))
    legs = []
    for buyer, seller, kind in f.get("links") or []:
        b, s = _resolve(f, buyer), _resolve(f, seller)
        if {b, s} != {us, them}:
            continue
        legs.append({"buyer": b, "seller": s, "kind": kind,
                     "flow": _money_flow(kind, b, s, priced, us, them)})
    if legs:
        kind = "+".join(sorted({leg["kind"] for leg in legs}))
    elif not f.get("links"):
        kind = f["terms"][0][1] if f.get("terms") else "no link"  # joint bids: the item, e.g. shared_cache
    else:
        kind = "no leg with us"
    span = f.get("in_force")
    status = f.get("status")
    if span:
        term = f"Rounds {span[0]}–{span[1]}"
        if renews(f, n):
            term += f", renews into Round {n}"
        elif f.get("renewal_declined_by"):
            term += f", renewal declined by {f['renewal_declined_by']}"
    else:
        term = f"{f['rounds']} round(s) once signed" if f.get("rounds") else ""
    return {"id": f["id"], "source": "file", "file": f.get("file"), "status": status, "kind": kind,
            "legs": legs, "terms": terms, "priced": priced, "cap": f.get("cap"), "term": term,
            "in_force": span, "renewal_declined_by": f.get("renewal_declined_by"),
            "reads": f.get("reads") or [], "proposer": f.get("proposer"),
            "covers_logged": status == "signed" and covers(span, logged_round),
            "covers_next": status == "signed" and (covers(span, n) or renews(f, n)),
            "open": status == "open"}


def old_entry(a, us, them, logged_round, n):
    buyer, seller = a["a"], a["b"]
    terms = []
    for k, v in (a.get("terms") or {}).items():
        terms.append(f"price ${fmt_num(v)}/Mb" if k == "price" else
                     f"{k.replace('_', ' ')} {float(v) * 100:g}%" if k == "min_on_time" else
                     f"{k} ${fmt_num(v)}" if k == "refund" else f"{k} {v}")
    priced = bool(a.get("terms"))
    first, last = a["rounds"]

    def runs(r):
        return first <= r <= last and (a.get("ends_before") is None or r < a["ends_before"])
    renew = last == n - 1 and not a.get("declined") and a.get("ends_before") is None
    term = f"Rounds {first}–{last}" + (f", renews into Round {n}" if renew else ", renewal declined" if a.get("declined") else "")
    return {"id": a["id"], "source": "old form", "file": None, "status": "old form", "kind": a["kind"],
            "legs": [{"buyer": buyer, "seller": seller, "kind": a["kind"],
                      "flow": _money_flow(a["kind"], buyer, seller, priced, us, them)}],
            "terms": terms, "priced": priced, "cap": a.get("max"), "term": term, "in_force": [first, last],
            "renewal_declined_by": "declined" if a.get("declined") else None, "reads": [], "proposer": None,
            "covers_logged": runs(logged_round), "covers_next": runs(n) or renew, "open": False}


def agreements_with(state, world, them, logged_round, n):
    """Every file and old-form agreement between us and team `them` in `world`."""
    us = state["team"]
    out = []
    for f in state.get("agreement_files", []):
        if str(f["world"]) != str(world):
            continue
        teams = {p["team"] for p in f.get("parties") or []}
        if us in teams and them in teams:
            out.append(file_entry(f, us, them, logged_round, n))
    for a in state.get("agreements", []):
        if str(a["world"]) == str(world) and {a["a"], a["b"]} == {us, them}:
            out.append(old_entry(a, us, them, logged_round, n))
    return out


def leg_matches(leg, rel, us):
    if rel == "peer":
        return leg["kind"] == "peer"
    if rel == "provider":
        return leg["kind"] == "transit" and leg["buyer"] == us
    if rel == "customer":
        return leg["kind"] == "transit" and leg["seller"] == us
    return False


def classify(rels, logged_agreements):
    """Buy/sell/peer categories of a first hop: by route rel, and by who pays on its ordinary
    (non-backup) priced legs covering the logged round. A peer-labelled hop that pays us is a sell."""
    cats, tags = set(), []
    if "provider" in rels:
        cats.add("buy")
    if "customer" in rels:
        cats.add("sell")
    if "peer" in rels:
        cats.add("peer")
    for a in logged_agreements:
        for leg in a["legs"]:
            if leg["kind"] == "backup":
                continue
            if leg["flow"] == "they pay" and "sell" not in cats:
                cats.add("sell")
                tags.append(f"route labelled {'/'.join(sorted(rels))}, but #{a['id']} has them paying us")
            if leg["flow"] == "we pay" and "buy" not in cats:
                cats.add("buy")
                tags.append(f"route labelled {'/'.join(sorted(rels))}, but #{a['id']} has us paying them")
    return sorted(cats), tags


def first_hop_entry(state, world, hop, team, rels, logged_round, n, statement):
    us = state["team"]
    entry = {"as_id": hop, "team": team, "rels": sorted(rels), "flags": []}
    every = agreements_with(state, world, team, logged_round, n) if team else []
    for a in every:
        a["matches_route"] = any(leg_matches(leg, r, us) for leg in a["legs"] for r in rels)
    logged = [a for a in every if a["covers_logged"]]
    nxt = [a for a in every if a["covers_next"]]
    entry["agreements_logged"] = logged
    entry["agreements_next"] = nxt
    entry["open_next"] = [a for a in every if a["open"]]
    entry["categories"], entry["tags"] = classify(rels, logged)
    paid_by = (statement or {}).get("paid_by", {}) or {}
    paid_to = (statement or {}).get("paid_to", {}) or {}
    entry["bill"] = {"they_paid_us": paid_by.get(str(hop), 0.0), "we_paid_them": paid_to.get(str(hop), 0.0),
                     "files": len(logged)}
    if not team:
        entry["flags"].append("no team in this seat (starter)")
    routing = lambda xs: [a for a in xs if any(leg["kind"] in ("peer", "transit") for leg in a["legs"])]
    if not routing(logged):
        entry["flags"].append(f"no signed agreement on record covering Round {logged_round}"
                              + (" (lapsed/ended files carry no terms, so this may be unknown)" if logged_round != n - 1 else ""))
    if not any(a["matches_route"] for a in logged) and logged:
        entry["flags"].append(f"no Round {logged_round} leg matches the route label ({'/'.join(sorted(rels))})")
    if not routing(nxt):
        entry["flags"].append(f"no signed peer/transit agreement covers Round {n}"
                              + (f"; open: {', '.join('#' + str(a['id']) for a in entry['open_next'])}" if entry["open_next"] else ""))
    ended = [a for a in logged if not a["covers_next"]]
    started = [a for a in nxt if not a["covers_logged"]]
    entry["changes_next"] = {"ends": [a["id"] for a in ended], "starts": [a["id"] for a in started]}
    if routing(nxt) and (ended or started):
        entry["flags"].append(f"changes in Round {n}: " + "; ".join(
            [f"#{a['id']} ends after Round {logged_round}" for a in ended] +
            [f"#{a['id']} starts ({', '.join(a['terms']) or 'no price'}{', cap $' + str(a['cap']) if a['cap'] else ''})" for a in started]))
    return entry



# ---- reach: what a first hop can reach ------------------------------------------------------
#
# Three tiers, each honest about how we know it:
#   seen     - the AS is on a path our switch logged (any round) after the first hop X;
#   inferred - valley-free (R22 usual rule) propagation over relationships we know or infer:
#              our own signed files, cfsim's assumptions (tools/cfsim/assumptions/wW-rR.json), and the
#              relationships implied by every logged path (cfsim infer's rule);
#   guess    - as inferred, plus cfsim's blanket "every two ASes at a shared IXP peer" (off by default).
# What X offers us: our provider -> its whole table; our peer or customer -> itself + its customer cone.
# We are taken out of the graph (AS-path loop prevention); the Tier-1 is never part of it.

def edge(buyer, seller, kind, why, source, tier="inferred"):
    return {"buyer": buyer, "seller": seller, "kind": kind, "why": why, "source": source, "tier": tier}


def path_edges(rows, our_as, label):
    """Relationships implied by logged paths, by cfsim infer's rule (tools/cfsim/cfsim.py, infer): in a path
    learned from a peer or customer each next AS buys transit from the one before it (the usual rule passes
    only customer routes to peers); a provider's first link only shows a link exists (peer assumed)."""
    out = []
    for row in rows:
        path = [int(n) for n in str(row["as_path"]).split()]
        rel = row["rel"]
        if rel not in ROUTE_RELS or len(path) < 2:
            continue
        for i in range(len(path) - 1):
            x, y = path[i], path[i + 1]
            if our_as in (x, y) or TIER1 in (x, y):
                continue
            src = f"{label} logged path {' '.join(map(str, path))}"
            if i == 0 and rel == "provider":
                out.append(edge(x, y, "peer", f"{x}–{y} link exists; label unknown (learned via our provider), peer assumed", src))
            else:
                out.append(edge(y, x, "transit", f"{y} buys transit from {x} (inferred: a {rel} announced it to us; usual rule)", src))
    return out


def assumption_edges(assumptions, our_as, name):
    """Other ASes' links from cfsim's assumptions file (agreements + inferred_agreements); ours come from state."""
    out = []
    for group in ("agreements", "inferred_agreements"):
        for g in (assumptions or {}).get(group, []):
            for link in g.get("links", []):
                a, b, kind = link[0], link[1], link[2]
                if kind not in ("transit", "peer") or our_as in (a, b) or TIER1 in (a, b) or a == b:
                    continue
                why = g.get("confidence") or "from cfsim assumptions"
                if kind == "transit" and not why.startswith(f"{a} buys"):
                    why = f"{a} buys transit from {b} ({why})"
                out.append(edge(a, b, kind, why, f"{name} {group}: {g.get('source', '')}"))
    return out


def guess_edges(ases, our_as, hardware, known):
    """cfsim's others_default peer_shared_ixp: every two other ASes that can meet at an IXP peer."""
    have = {tuple(sorted((e["buyer"], e["seller"]))) for e in known}
    out = []
    for i in ases:
        for j in ases:
            if i < j and our_as not in (i, j) and (i, j) not in have and adjacent(i, j, hardware):
                out.append(edge(i, j, "peer", f"{i} and {j} share an IXP: peering assumed (guess)",
                                "cfsim others_default peer_shared_ixp", tier="guess"))
    return out


def dedupe(edges):
    seen, out = set(), []
    for e in edges:
        key = (e["kind"], e["buyer"], e["seller"]) if e["kind"] == "transit" else ("peer",) + tuple(sorted((e["buyer"], e["seller"])))
        if key not in seen:
            seen.add(key)
            out.append(e)
    return out


def graph(edges, exclude=()):
    g = {"providers": {}, "customers": {}, "peers": {}}
    for e in edges:
        a, b = e["buyer"], e["seller"]
        if a == b or a in exclude or b in exclude or TIER1 in (a, b):
            continue
        if e["kind"] == "transit":
            g["providers"].setdefault(a, set()).add(b)
            g["customers"].setdefault(b, set()).add(a)
        elif e["kind"] == "peer":
            g["peers"].setdefault(a, set()).add(b)
            g["peers"].setdefault(b, set()).add(a)
    return g


def valley_free(g, src, full):
    """{dest: path from src} for every AS src has a valley-free route to (up* peer? down*).
    full=False: src's own customer cone only (down*)."""
    start = (src, "up" if full else "down")
    parent, queue, best = {start: None}, deque([start]), {}
    while queue:
        node, phase = queue.popleft()
        if node not in best:
            state, path = (node, phase), []
            while state:
                path.append(state[0])
                state = parent[state]
            best[node] = path[::-1]
        steps = [(c, "down") for c in sorted(g["customers"].get(node, ()))]
        if phase == "up":
            steps += [(p, "up") for p in sorted(g["providers"].get(node, ()))]
            steps += [(p, "down") for p in sorted(g["peers"].get(node, ()))]
        for nxt in steps:
            if nxt not in parent:
                parent[nxt] = (node, phase)
                queue.append(nxt)
    return best


def offered(g, hop, rels):
    """What `hop` announces to us under the usual rule, given our relationship(s) to it."""
    if not rels:
        return {}
    return valley_free(g, hop, "provider" in rels)


def seen_through(history, hop, our_as):
    """{dest: evidence} for every AS after `hop` on a path logged in any round (latest round, first-hop first)."""
    out = {}
    for rnd in sorted(history):
        for row in history[rnd]:
            if row["rel"] not in ROUTE_RELS:
                continue
            path = [int(n) for n in str(row["as_path"]).split()]
            if hop not in path or TIER1 in path:
                continue
            i = path.index(hop)
            for d in path[i + (0 if i == 0 else 1):]:
                if d in (our_as, TIER1):
                    continue
                ev = {"round": rnd, "path": path, "rel": row["rel"], "first_hop": i == 0}
                old = out.get(d)
                if old is None or (ev["round"], ev["first_hop"]) > (old["round"], old["first_hop"]):
                    out[d] = ev
    return out


def rels_from_agreements(agreements, us):
    rels = set()
    for a in agreements:
        for leg in a["legs"]:
            if leg["kind"] == "peer":
                rels.add("peer")
            elif leg["kind"] == "transit":
                rels.add("provider" if leg["buyer"] == us else "customer" if leg["seller"] == us else "other")
    return rels - {"other"}


def basis(rels):
    if not rels:
        return "no peer/transit relationship: offers us nothing"
    if "provider" in rels:
        return "our provider: announces its whole table (own, customers', peers', providers' routes)"
    return f"our {'/'.join(sorted(rels))}: announces only itself and its customer cone"


def hop_reach(hop, rels_logged, rels_next, history, our_as, g_known, g_guess, selected):
    """Seen / inferred / guess tiers for one first hop, plus alternatives we route elsewhere."""
    seen = seen_through(history, hop, our_as)
    inf = {d: p for d, p in offered(g_known, hop, rels_logged).items() if d not in seen and d != our_as}
    gue = {d: p for d, p in offered(g_guess, hop, rels_logged).items() if d not in seen and d not in inf and d != our_as}
    nxt_known = set(offered(g_known, hop, rels_next)) | ({hop} if rels_next else set())
    now_known = set(offered(g_known, hop, rels_logged)) | ({hop} if rels_logged else set())
    alternatives = []
    for tier, dests in (("seen", seen), ("inferred", inf), ("guess", gue)):
        for d in sorted(dests):
            if d == hop:
                continue
            now = selected.get(d, [])
            if hop in [r["first_hop"] for r in now]:
                continue
            alternatives.append({"dest": d, "tier": tier,
                                 "now": [{"first_hop": r["first_hop"], "rel": r["rel"]} for r in now] or
                                        [{"first_hop": TIER1, "rel": "tier1"}]})
    return {"rels_logged": sorted(rels_logged), "basis": basis(rels_logged),
            "seen": {str(d): ev for d, ev in sorted(seen.items())},
            "inferred": {str(d): p for d, p in sorted(inf.items())},
            "guess": {str(d): p for d, p in sorted(gue.items())},
            "alternatives": alternatives,
            "next": {"rels": sorted(rels_next), "basis": basis(rels_next),
                     "added": sorted(nxt_known - now_known), "removed": sorted(now_known - nxt_known)}}


def relationship_lines(path, edges):
    """For each consecutive pair on a path, what we know or infer about their relationship."""
    out = []
    for x, y in zip(path, path[1:]):
        found = [e for e in edges if {e["buyer"], e["seller"]} == {x, y}]
        out.append({"a": x, "b": y, "known": [{"why": e["why"], "source": e["source"]} for e in found]}
                   if found else {"a": x, "b": y, "known": [], "note": f"{x}–{y}: relationship unknown"})
    return out


# ---- cross-ring links ---------------------------------------------------------------------

CROSS_KEYS = ("cross_ring", "consortium")


def cross_ring_links(assumptions, state_world, our_as):
    """Cross-ring links (owner, ixp -> far) from cfsim's assumptions hardware plus our own installed ones."""
    out = []
    for h in (assumptions or {}).get("hardware", []):
        if h.get("key", "").startswith(CROSS_KEYS) and h.get("far") is not None and h.get("ixp") is not None:
            src = h.get("source", "")
            m = re.search(r"map (.+?\.html)", src)
            saved = None
            if m and (ROOT / "runs" / m[1]).is_file():
                from datetime import datetime, timezone
                saved = datetime.fromtimestamp((ROOT / "runs" / m[1]).stat().st_mtime, timezone.utc).isoformat()
            out.append({"as": h["as"], "key": h["key"], "ixp": h["ixp"], "far": h["far"], "source": src, "saved": saved})
    for h in (state_world or {}).get("hardware", []):
        m = re.search(r"IXP (\d+) · across to IXP (\d+)", h.get("state", ""))
        if h.get("key", "").startswith(CROSS_KEYS) and h.get("state", "").startswith("installed") and m:
            out.append({"as": our_as, "key": h["key"], "ixp": int(m[1]), "far": int(m[2]),
                        "source": f"state.json hardware #{h.get('id')}: {h['state']}", "saved": None})
    uniq = {}
    for link in out:
        uniq.setdefault((link["as"], link["ixp"], link["far"]), link)
    return list(uniq.values())


def segment_via(a, b, links):
    """How hop a -> b is physically joined: a shared IXP, a cross-ring link one of them owns, or unknown."""
    if TIER1 in (a, b):
        return {"a": a, "b": b, "tier1": True}
    shared = sorted(ixps_of(a) & ixps_of(b))
    if shared:
        return {"a": a, "b": b, "shared_ixps": shared}
    fits = [link for link in links
            if link["as"] == a and link["far"] in ixps_of(b) or link["as"] == b and link["far"] in ixps_of(a)]
    if fits:  # more than one can explain the hop: which carries it is unknown, so all are listed
        return {"a": a, "b": b, "via": fits[0], "also": fits[1:]}
    return {"a": a, "b": b, "unknown": True}


# ---- ledger: every team's signed/renewed agreements, from saved ledger pages ----------------
#
# The ledger page (saved by a person as a4-notes/ledger-YYYY-MM-DD.tsv) lists, for every world,
# "A ↔ B · agreement No. N · Rounds a–b" when an agreement is signed or renewed, and payments for
# our own pairs only. It has no kind (peer/transit), no direction and no terms: we show it, never
# turn it into relationships.

LEDGER_AGREEMENT = re.compile(r"^(?P<a>.+?)\s+↔\s+(?P<b>.+?)\s+·\s+agreement No\.\s*(?P<no>\d+)\s+·\s+"
                              r"Rounds?\s+(?P<r1>\d+)(?:\s*[–—-]\s*(?P<r2>\d+))?$")
LEDGER_PAYMENT = re.compile(r"^(?P<a>.+?)\s+→\s+(?P<b>.+?)\s+·\s+\$(?P<amount>[\d,]+(?:\.\d+)?)\s+·\s+Round\s+(?P<round>\d+)$")
LEDGER_CUTOFF = re.compile(r"^Round\s+(?P<round>\d+)\s+snapshot\b")
MONTHS = {m: i + 1 for i, m in enumerate("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split())}


def ledger_time(text, year):
    """'Mon Dec 7 22:07' (CT, no year on the page) -> '2026-12-07T22:07', or None."""
    m = re.fullmatch(r"\s*(?:\w{3}\s+)?(\w{3})\s+(\d{1,2})\s+(\d{1,2}):(\d{2})\s*", text)
    if not m or m[1] not in MONTHS:
        return None
    return f"{year:04d}-{MONTHS[m[1]]:02d}-{int(m[2]):02d}T{int(m[3]):02d}:{m[4]}"


def parse_ledger_line(line, year):
    """One TSV row -> {'kind': 'agreement'|'payment'|'cutoff', ...}, 'header'/'comment'/'blank', or None (unparsed)."""
    raw = line.rstrip("\r\n")
    if not raw.strip():
        return "blank"
    if raw.startswith("#"):
        return "comment"
    cols = raw.split("\t")
    if cols[:4] == ["When", "World", "Kind", "What"]:
        return "header"
    if len(cols) != 4:
        return None
    when_txt, world_txt, kind, what = (c.strip() for c in cols)
    when = ledger_time(when_txt, year)
    if when is None:
        return None
    if kind == "cutoff":
        m = LEDGER_CUTOFF.match(what)
        return {"kind": "cutoff", "when": when, "when_text": when_txt, "round": int(m["round"])} if m else None
    wm = re.fullmatch(r"W(\d+)", world_txt)
    if not wm:
        return None
    world = int(wm[1])
    if kind in ("agreement signed", "agreement renewed"):
        m = LEDGER_AGREEMENT.match(what)
        if not m:
            return None
        r1 = int(m["r1"])
        return {"kind": "agreement", "event": kind.split()[1], "when": when, "when_text": when_txt, "world": world,
                "a": m["a"], "b": m["b"], "no": int(m["no"]), "rounds": [r1, int(m["r2"] or r1)]}
    if kind == "payment":
        m = LEDGER_PAYMENT.match(what)
        if not m:
            return None
        return {"kind": "payment", "when": when, "when_text": when_txt, "world": world, "from": m["a"], "to": m["b"],
                "amount": float(m["amount"].replace(",", "")), "round": int(m["round"])}
    return None


def load_ledger(paths):
    """Saved ledger pages -> agreements deduped by (world, No.), payments, cutoffs, file notes, unparsed count.

    Files are read oldest name first, so the newest file wins on duplicates. An agreement keeps the rounds
    range of its latest entry, its first 'signed' time and its last 'renewed' time."""
    files, agreements, payments, cutoffs, unparsed = [], {}, {}, {}, []
    for path in sorted(Path(p) for p in paths):
        m = re.search(r"(\d{4})-(\d{2})-(\d{2})", path.name)
        year = int(m[1]) if m else 2026
        comments, entries = [], 0
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            got = parse_ledger_line(line, year)
            if got == "comment":
                comments.append(line.lstrip("# ").strip())
                continue
            if got in ("blank", "header"):
                continue
            if got is None:
                unparsed.append({"file": path.name, "line": i, "text": line[:200]})
                continue
            entries += 1
            if got["kind"] == "cutoff":
                cutoffs[got["round"]] = got
            elif got["kind"] == "payment":
                payments[(got["world"], got["from"], got["to"], got["round"], got["amount"])] = got
            else:
                key = (got["world"], got["no"])
                old = agreements.get(key)
                a = old or {"world": got["world"], "no": got["no"], "signed": None, "renewed": None,
                            "latest": None, "entries": 0}
                a["entries"] += 1
                if a["latest"] is None or got["when"] >= a["latest"]:
                    a.update(latest=got["when"], a=got["a"], b=got["b"], rounds=got["rounds"])
                if got["event"] == "signed" and (a["signed"] is None or got["when"] < a["signed"]):
                    a["signed"] = got["when"]
                if got["event"] == "renewed" and (a["renewed"] is None or got["when"] > a["renewed"]):
                    a["renewed"] = got["when"]
                agreements[key] = a
        files.append({"file": path.name, "saved": comments[0] if comments else None, "notes": comments, "entries": entries})
    times = [a["signed"] or a["renewed"] for a in agreements.values()]
    return {"files": files, "agreements": sorted(agreements.values(), key=lambda a: (a["world"], a["no"])),
            "payments": sorted(payments.values(), key=lambda p: (p["world"], p["round"], p["when"])),
            "cutoffs": [cutoffs[r] for r in sorted(cutoffs)], "unparsed": unparsed,
            "oldest": min(times) if times else None, "newest": max(times) if times else None}


def ledger_world(ledger, world, map_rows, our_as, logged_round, n, state=None, known=(), hop_ids=()):
    """The ledger's agreements and payments for one world, mapped team -> AS id, with round flags,
    our state.json files joined by No., and contradictions with inferred relationships."""
    if not ledger:
        return None
    by_team = {m.get("team"): m["as_id"] for m in map_rows if m.get("team")}
    teams = {m["as_id"]: m.get("team") for m in map_rows}
    state = state or {}
    ours = {f["id"]: f for f in state.get("agreement_files", []) if str(f.get("world")) == str(world)}
    rows, unknown = [], set()
    for a in ledger["agreements"]:
        if a["world"] != int(world):
            continue
        a_as, b_as = by_team.get(a["a"]), by_team.get(a["b"])
        for t, x in ((a["a"], a_as), (a["b"], b_as)):
            if x is None:
                unknown.add(t)
        r1, r2 = a["rounds"]
        row = dict(a, a_as=a_as, b_as=b_as, active_logged=r1 <= logged_round <= r2, active_next=r1 <= n <= r2,
                   renews_next=None)
        if not row["active_next"] and r2 == n - 1:
            row["renews_next"] = "unknown"  # renews at the cutoff unless declined; the ledger shows no declines
        f = ours.get(a["no"]) if our_as in (a_as, b_as) else None
        if f is not None:
            row["state"] = {"id": f["id"], "status": f.get("status"), "in_force": f.get("in_force"),
                            "kinds": sorted({link[2] for link in f.get("links") or []}),
                            "declined_by": f.get("renewal_declined_by")}
            if row["renews_next"] == "unknown":
                row["renews_next"] = "yes" if renews(f, n) else "no"
        rows.append(row)
    pair = {}
    for r in rows:
        if r["a_as"] is not None and r["b_as"] is not None:
            pair.setdefault(frozenset((r["a_as"], r["b_as"])), []).append(r)
    pays = []
    for p in ledger["payments"]:
        if p["world"] == int(world):
            pays.append(dict(p, from_as=by_team.get(p["from"]), to_as=by_team.get(p["to"])))
    # Contradictions: an inferred relationship (or a first hop of ours) with no ledger entry for the pair,
    # or with ledger entries none of which covers the logged round.
    gaps, done = [], set()
    checks = [(e["buyer"], e["seller"], e["why"]) for e in known]
    us_team = state.get("team")
    for h in hop_ids:
        if h == TIER1 or not teams.get(h):
            continue
        # Our own pairs: state.json is the record; a signed file covering the logged round settles it.
        if any(f.get("status") == "signed" and covers(f.get("in_force"), logged_round)
               and {us_team, teams[h]} <= {p["team"] for p in f.get("parties") or []} for f in ours.values()):
            continue
        checks.append((our_as, h, f"our switch routes via AS {h} in R{logged_round}; no signed state.json file covers it"))
    for x, y, why in checks:
        key = frozenset((x, y))
        if key in done or x == y or TIER1 in (x, y):
            continue
        done.add(key)
        found = pair.get(key, [])
        if not found:
            gaps.append({"a": x, "b": y, "why": why, "issue": "none",
                         "note": f"no ledger entry for {x}–{y} since the saved pages begin (may predate them)"})
        elif not any(r["active_logged"] for r in found):
            gaps.append({"a": x, "b": y, "why": why, "issue": "not_logged_round",
                         "note": f"ledger entries for {x}–{y} ({', '.join('No. ' + str(r['no']) + ' R' + str(r['rounds'][0]) + '–' + str(r['rounds'][1]) for r in found)}) "
                                 f"do not cover Round {logged_round}"})
    missing_ours = []
    for f in ours.values():
        if f.get("status") == "signed" and (covers(f.get("in_force"), logged_round) or covers(f.get("in_force"), n)) \
                and f["id"] not in {r["no"] for r in rows}:
            others = [p["team"] for p in f.get("parties") or [] if p["team"] != state.get("team")]
            missing_ours.append({"id": f["id"], "in_force": f.get("in_force"), "teams": others,
                                 "as_ids": [by_team.get(t) for t in others]})
    return {"agreements": rows, "payments": pays, "unknown_teams": sorted(unknown), "gaps": gaps,
            "missing_ours": missing_ours, "counts": {"agreements": len(rows), "payments": len(pays)}}


def ledger_meta(ledger):
    if not ledger:
        return None
    return {"files": ledger["files"], "unparsed": len(ledger["unparsed"]), "unparsed_examples": ledger["unparsed"][:5],
            "oldest": ledger["oldest"], "newest": ledger["newest"], "cutoffs": ledger["cutoffs"],
            "note": "Only agreements signed or renewed in the window the saved pages cover appear: the pages go back "
                    "to the Round 7 cutoff renewals, so an older agreement not renewed since is missing. The ledger "
                    "gives no kind (peer/transit), direction or terms for other teams' deals, and payments only for our own pairs."}


# ---- what-if: what each on-time transit buy would add ----------------------------------------
#
# Per dealable neighbour X, tools/buy_reach.analyse's gain at each link limit (links from us: 1 = us->X,
# 2 = us->X->D), split into three disjoint tiers:
#   known  - buy_reach's own graph (our files, cfsim's assumptions, logged paths), usual rule;
#   ledger - X's ledger partners (agreements running in the logged or next round), as us->X->partner:
#            the ledger gives no kind, so this is an upper bound (X may not offer them to a provider);
#   guess  - extra ASes when cfsim's "ASes sharing an IXP peer" edges are added.
# All three are measured against the same base: what our next-round agreements reach on the known graph.

BUY_LIMITS = (("1", 1), ("2", 2), ("3", 3), ("any", 99))


def buy_options(state, world, found, ledger_w=None, top=5, require="full"):
    from tools import buy_reach as B  # buy_reach imports this module; import late
    G = B.world_graph(state, world, found)
    us, teams, n = G["us"], G["teams"], state["next_round"]["n"]
    g_guess = graph(G["known"] + G["guesses"], exclude={us})
    partners = {}
    for a in (ledger_w or {}).get("agreements", []):
        if not (a.get("active_logged") or a.get("active_next")) or a.get("a_as") is None or a.get("b_as") is None:
            continue
        for x, p in ((a["a_as"], a["b_as"]), (a["b_as"], a["a_as"])):
            partners.setdefault(x, {}).setdefault(p, []).append(a["no"])
    cands, base, picks = {}, {}, {}
    for key, hops in BUY_LIMITS:
        res = B.analyse(state, world, found, hops=hops, require=require, guess=False, top=top)
        base[key] = sorted(int(d) for d in res["base"])
        picks[key] = res["picks"]
        rank = {p["as"]: i for i, p in enumerate(res["picks"], 1)}
        untrapped = {c["as"]: c for c in B.analyse(state, world, found, hops=hops, require=require, guess=False, top=0,
                                                   ignore_label_trap=True)["candidates"]}
        reached = {int(d) for d in res["base"]} | {us}
        for c in res["candidates"]:
            x = c["as"]
            if x in (us, TIER1):
                continue
            entry = cands.setdefault(x, {
                "as": x, "team": c["team"], "now": c["now"], "now_counted": c["now_counted"],
                "files": [{"id": a["id"], "kind": a["kind"], "terms": a["terms"],
                           "flows": sorted({leg["flow"] for leg in a["legs"]})}
                          for a in agreements_with(state, world, c["team"], G["round"], n) if a["covers_next"]] if c["team"] else [],
                "label_trap": c["label_trap"], "label_after": c["label_after"], "replaces": c["replaces"],
                "first_hop_logged": x in G["seen_paths"], "by_limit": {}})
            known = {int(d): {"path": p, "evidence": relationship_lines(p, G["known"])} for d, p in c["gain"].items()}
            ledger = {}
            if hops >= 2:
                for p, nos in sorted(partners.get(x, {}).items()):
                    if p not in reached and p not in known and p != TIER1:
                        ledger[p] = {"path": [x, p], "ledger_nos": sorted(set(nos))}
            guess = {}
            for d, p in B.offered_within(g_guess, x, c["label_after"], hops, {}).items():
                if d not in reached and d not in known and d not in ledger and d != TIER1:
                    guess[d] = {"path": p, "evidence": relationship_lines(p, G["known"] + G["guesses"])}
            entry["by_limit"][key] = {"known": {str(d): v for d, v in sorted(known.items())},
                                      "ledger": {str(d): v for d, v in sorted(ledger.items())},
                                      "guess": {str(d): v for d, v in sorted(guess.items())},
                                      "rank": rank.get(x),
                                      "if_trap_ended": sorted(int(d) for d in untrapped[x]["gain"]) if c["label_trap"] else None}
    return {"limits": [k for k, _ in BUY_LIMITS], "default_limit": "2", "require_on_time": require,
            "logged_round": G["round"], "next_round": n, "base": base, "picks": picks,
            "total": len(set(teams) - {us}), "candidates": [cands[x] for x in sorted(cands)],
            "notes": ["Hops = links from us: 1 = us→X (X itself), 2 = us→X→D.",
                      f"Base = what our Round {n} agreements reach on the known graph; a buy counts only if it bills "
                      f"on-time Mb ({require}), so a plain $/Mb buy we hold is listed under Replaces.",
                      "Known: usual rule over our files, cfsim's assumptions and logged paths. Ledger: X's ledger partners "
                      "(running in the logged or next round), kind unknown — an upper bound. Guess: adds assumed IXP peering.",
                      "Label trap: a peer/sale file with X covers the next round, so the pair keeps that label and X "
                      "offers only its customer cone unless that file ends."]}


# ---- world --------------------------------------------------------------------------------

def world_report(state, world, logged_round, rows, statement, rules, history=None, assumptions=None, assumptions_name=None,
                 ledger=None):
    """history: {round: routes_offered rows} of every logged round (default: only the logged one);
    assumptions: cfsim's assumptions dict for this world (other ASes' links, hardware);
    ledger: load_ledger()'s result (saved ledger pages), shown as is."""
    w = state["worlds"][str(world)]
    our_as = w["seat"]["as_id"]
    n = state["next_round"]["n"]
    map_rows = w.get("map", [])
    teams = {m["as_id"]: m.get("team") for m in map_rows}
    routes, backup_self, tier1_prefixes = collapse(rows, our_as)
    default = tier1_default(map_rows, routes, our_as)

    hops = {}
    for r in routes:
        h = hops.setdefault(r["first_hop"], {"rels": set(), "dests": set()})
        h["rels"].add(r["rel"])
        h["dests"].add(r["dest"])
    first_hops = []
    for hop, h in sorted(hops.items()):
        e = first_hop_entry(state, world, hop, teams.get(hop), h["rels"], logged_round, n, statement)
        e["dests"] = sorted(h["dests"])
        e["carries"] = sorted(d for d in h["dests"] if d != hop)
        first_hops.append(e)
    fee = rules.get("tier1_fee_per_mb")
    first_hops.append({
        "as_id": TIER1, "team": "Tier-1", "rels": ["tier1"], "categories": ["tier1"], "tags": [],
        "dests": default, "carries": default, "prefixes": tier1_prefixes,
        "terms": [f"${fmt_num(fee)}/Mb on our Tier-1 links, each direction (tier1_fee_per_mb)" if fee is not None else "tier1_fee_per_mb unknown"],
        "bill": {"tier1_fee": (statement or {}).get("tier1_fee"), "tier1_mb": (statement or {}).get("tier1_mb")},
        "flags": [] if default else ["no destination falls through to the Tier-1 default"],
        "note": "Tier-1 default (no specific route logged): 0.0.0.0/0. Every Tier-1 Mb is also paid by the fee.",
        "agreements_logged": [], "agreements_next": [], "open_next": [], "changes_next": {"ends": [], "starts": []},
    })
    assign_hues(first_hops)

    # Reach tiers. Known/inferred edges: the latest logged paths + cfsim's assumptions; we are excluded.
    history = dict(history or {})
    history[logged_round] = rows
    name = assumptions_name or "cfsim assumptions"
    known = dedupe(path_edges(rows, our_as, f"R{logged_round}") + assumption_edges(assumptions, our_as, name))
    ases = sorted(m["as_id"] for m in map_rows)
    hardware = [h for h in (assumptions or {}).get("hardware", []) if "as" in h]
    guesses = guess_edges(ases, our_as, hardware, known)
    g_known, g_guess = graph(known, exclude={our_as}), graph(known + guesses, exclude={our_as})
    selected = {}
    for r in routes:
        selected.setdefault(r["dest"], []).append(r)
    us = state["team"]
    for h in first_hops:
        if h["as_id"] == TIER1:
            continue
        rels_logged = (set(h["rels"]) | rels_from_agreements(h["agreements_logged"], us)) & set(ROUTE_RELS)
        rels_next = rels_from_agreements(h["agreements_next"], us) & set(ROUTE_RELS)
        h["reach"] = hop_reach(h["as_id"], rels_logged, rels_next, history, our_as, g_known, g_guess, selected)
    cross = cross_ring_links(assumptions, w, our_as)
    for r in routes:
        full = [our_as] + r["as_path"]
        r["segments"] = [segment_via(a, b, cross) for a, b in zip(full, full[1:])]
        r["relationships"] = relationship_lines(r["as_path"], known)

    destinations = []
    for m in map_rows:
        d = m["as_id"]
        mine = [r for r in routes if r["dest"] == d]
        destinations.append({"as_id": d, "team": m.get("team"), "ai": m.get("ai"), "sector": m["sector"],
                             "slot": m["slot"], "ours": d == our_as,
                             "routes": mine if mine else ([{"dest": d, "first_hop": TIER1, "rel": "tier1",
                                                            "as_path": [TIER1], "prefixes": ["0.0.0.0/0"],
                                                            "conflicting": False, "default": True}]
                                                          if d != our_as else [])})
    neighbours = {nb["as_id"] for nb in w.get("neighbours", [])}
    return {"world": int(world), "round": logged_round, "next_round": n, "our_as": our_as, "seat": w["seat"],
            "label": f"routes our switch selected at the start of Round {logged_round}",
            "destinations": destinations, "first_hops": first_hops, "backup_self": backup_self,
            "neighbours": sorted(neighbours), "tier1_default": default, "cross_ring": cross,
            "ixps": {str(m["as_id"]): sorted(ixps_of(m["as_id"])) for m in map_rows},
            "ledger": ledger_world(ledger, world, map_rows, our_as, logged_round, n, state, known,
                                   [h["as_id"] for h in first_hops]),
            "reach_sources": {"logged_rounds": sorted(history), "assumptions": assumptions_name,
                              "known_edges": len(known), "guess_edges": len(guesses)},
            "notes": ["Terms are known for the first hop only; what it pays onward is its own business.",
                      "Reach: seen = on a path our switch logged (any round); inferred = usual-rule propagation over our "
                      f"files, {name} and relationships implied by the R{logged_round} logged paths. Only selected routes "
                      "are logged, so absence proves nothing; other teams' policies may differ from the usual rule.",
                      f"R{logged_round} bill is the statement's total with that AS, across all its agreements."]}


def latest_logged(rounds):
    """Per world, the latest round that has both a statement and a switch log."""
    best = {}
    for files in rounds:
        if files.log is not None and (files.world not in best or files.round > best[files.world].round):
            best[files.world] = files
    return best


def assumptions_path(world, rnd):
    """cfsim's assumptions built from the logged round (wW-r{rnd+1}.json, what `infer` writes for the next
    round), else the logged round's own, else the latest plain wW-rR.json there is."""
    folder = ROOT / "tools/cfsim/assumptions"
    for r in (rnd + 1, rnd):
        exact = folder / f"w{world}-r{r}.json"
        if exact.is_file():
            return exact
    plain = sorted((p for p in folder.glob(f"w{world}-r*.json") if re.fullmatch(rf"w{world}-r\d+\.json", p.name)),
                   key=lambda p: int(p.stem.split("-r")[1]))
    return plain[-1] if plain else None


def build(roots, log_roots=(), replay_roots=()):
    roots = [Path(r) for r in roots]
    state_path = next((r / "state.json" for r in roots if (r / "state.json").is_file()), None)
    if state_path is None:
        raise ValueError("No saved state.json in the roots.")
    state = json.loads(state_path.read_text())
    rules_path = ROOT / "rules.json"
    rules = json.loads(rules_path.read_text()) if rules_path.is_file() else {}
    found = inputs.find_rounds(roots, [Path(r) for r in log_roots])
    latest = latest_logged(found)
    ledger = load_ledger(sorted((ROOT / "a4-notes").glob("ledger-*.tsv")))
    worlds = []
    for w in sorted(state.get("worlds", {}), key=int):
        files = latest.get(int(w))
        if files is None:
            worlds.append({"world": int(w), "error": "No round with both a statement and a switch log."})
            continue
        try:
            statement = inputs.load_statement(files.statement)
            rows = routes_mod.read_csv(routes_mod.decode(files.log) / "routes_offered.csv")
            history = {}
            for f in found:
                if f.world == int(w) and f.log is not None and f.round != files.round:
                    try:
                        history[f.round] = routes_mod.read_csv(routes_mod.decode(f.log) / "routes_offered.csv")
                    except (OSError, ValueError):
                        pass  # an undecodable older log only loses that round's evidence
            apath = assumptions_path(int(w), files.round)
            assumptions = json.loads(apath.read_text()) if apath else None
            report = world_report(state, w, files.round, rows, statement, rules, history, assumptions,
                                  str(apath.relative_to(ROOT)) if apath else None, ledger)
            report["log"] = str(files.log)
            try:
                report["buy_options"] = buy_options(state, w, found, report["ledger"])
            except (OSError, ValueError, KeyError) as error:
                report["buy_options"] = {"error": str(error)}
            worlds.append(report)
        except (OSError, ValueError, KeyError) as error:
            worlds.append({"world": int(w), "round": files.round, "error": str(error)})
    return {"as_of": state.get("as_of"), "team": state.get("team"), "next_round": state.get("next_round"),
            "tier1_fee_per_mb": rules.get("tier1_fee_per_mb"), "ledger": ledger_meta(ledger), "worlds": worlds}
