"""Route map: which AS we reach through which first hop, joined to that first hop's agreements.

Reads only saved files (state.json, statements, switch logs); never the website.
Routes are the ones our switch logged at t_ms=0 of the latest round with a log in each
world (post-rank selections, collapsed to one route per destination). Terms are known
for the first hop only: what a first hop pays onward is its own business.
"""
import json
from pathlib import Path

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


# ---- world --------------------------------------------------------------------------------

def world_report(state, world, logged_round, rows, statement, rules):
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
            "neighbours": sorted(neighbours), "tier1_default": default,
            "notes": ["Terms are known for the first hop only; what it pays onward is its own business.",
                      f"R{logged_round} bill is the statement's total with that AS, across all its agreements."]}


def latest_logged(rounds):
    """Per world, the latest round that has both a statement and a switch log."""
    best = {}
    for files in rounds:
        if files.log is not None and (files.world not in best or files.round > best[files.world].round):
            best[files.world] = files
    return best


def build(roots, log_roots=(), replay_roots=()):
    roots = [Path(r) for r in roots]
    state_path = next((r / "state.json" for r in roots if (r / "state.json").is_file()), None)
    if state_path is None:
        raise ValueError("No saved state.json in the roots.")
    state = json.loads(state_path.read_text())
    rules_path = ROOT / "rules.json"
    rules = json.loads(rules_path.read_text()) if rules_path.is_file() else {}
    latest = latest_logged(inputs.find_rounds(roots, [Path(r) for r in log_roots]))
    worlds = []
    for w in sorted(state.get("worlds", {}), key=int):
        files = latest.get(int(w))
        if files is None:
            worlds.append({"world": int(w), "error": "No round with both a statement and a switch log."})
            continue
        try:
            statement = inputs.load_statement(files.statement)
            rows = routes_mod.read_csv(routes_mod.decode(files.log) / "routes_offered.csv")
            report = world_report(state, w, files.round, rows, statement, rules)
            report["log"] = str(files.log)
            worlds.append(report)
        except (OSError, ValueError, KeyError) as error:
            worlds.append({"world": int(w), "round": files.round, "error": str(error)})
    return {"as_of": state.get("as_of"), "team": state.get("team"), "next_round": state.get("next_round"),
            "worlds": worlds}
