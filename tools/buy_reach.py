"""Which transit buys add the most reach, from the graph of inter-AS relationships. Read-only, no website access.

Graph (the same one the site's Route map uses, tools/site/reach.py):
  - our own agreements: runs/state.json, the files and old-form agreements covering the next round;
  - other ASes' links: tools/cfsim/assumptions/wW-rR.json (agreements + inferred_agreements) and the
    relationships implied by our latest logged AS paths (cfsim infer's rule);
  - optional guess tier (--guess): every two other ASes sharing an IXP peer (cfsim's others_default).
Routes follow the usual rule (R22, valley-free): a provider offers us its whole table; a peer or a customer
offers only itself and its customer cone. A destination counts as reached when one of these routes has at
most --hops links from us, i.e. --hops ASes after us
(1 = us -> X, the neighbour itself; 2 = us -> X -> D).

Which of our agreements count (--require-on-time): a buy (we pay) counts only if it bills on-time Mb. Free
peering and sales (they pay us) always count. A file's on-time level comes from its terms and its text
(ON_TIME_OVERRIDES records the files checked by hand).

Candidate buys: every neighbour we can deal with (state `neighbours`). Buying on-time transit from X makes X
our provider. If a peer or sale file with X covers the next round, the platform keeps one label per pair (set
by the lowest file id, a4-notes/transit-buy-options-r7.md section 3), so X would still announce only its
customer cone: the gain is shown, flagged 'label trap', and left out of the greedy pick unless
--ignore-label-trap.

    python3 tools/buy_reach.py --hops 1 --top 5
    python3 tools/buy_reach.py --hops 2 --top 5 --world 1 --json
"""
import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from tools.money import inputs  # noqa: E402
from tools.site import reach as R  # noqa: E402
from tools.traffic import routes as routes_mod  # noqa: E402

# Files whose on-time level was checked against their text (and, for #1139, a bill), where the API's unit
# field says plain $/Mb. Levels: full = bills only on-time Mb; partial = some on-time protection; none.
ON_TIME_OVERRIDES = {
    1139: ("full", "text: '$0.80 for each Mb that crosses ... and arrives on time'; R6 bill matched on-time Mb"),
    1438: ("full", "text: 'pays price for metered Mb delivered on time end to end in either direction'"),
    2021: ("partial", "text: only 'traffic JAL sends to 123 is billed only when it arrives on time'"),
    434: ("partial", "bills every Mb; $10 refund when under 70% on time"),
}
LEVELS = {"none": 0, "partial": 1, "full": 2}


def on_time_level(agreement):
    """(level, evidence) for one agreement entry of tools/site/reach.agreements_with."""
    if agreement["id"] in ON_TIME_OVERRIDES:
        return ON_TIME_OVERRIDES[agreement["id"]]
    terms = " ".join(agreement.get("terms") or [])
    if re.search(r"/Mb on time", terms):
        return "full", f"unit: {terms}"
    if re.search(r"min on time|refund", terms):
        return "partial", f"terms: {terms}"
    text = " ".join(agreement.get("reads") or [])
    m = re.search(r"[^.]*\b(arriv\w* on time|delivered on time|on-time Mb|on time end to end)[^.]*", text, re.I)
    if m:
        return "partial", f"text (not checked by hand): {m.group(0).strip()}"
    return "none", f"terms: {terms or 'none'}; no on-time wording"


def our_links(state, world, team, logged_round, n):
    """Our relationship legs with `team` for the next round: [{rel, agreement id, priced, on_time}]."""
    us = state["team"]
    out = []
    for a in R.agreements_with(state, world, team, logged_round, n):
        if not a.get("covers_next"):
            continue
        level, why = on_time_level(a)
        for leg in a["legs"]:
            if leg["kind"] == "peer":
                rel = "peer"
            elif leg["kind"] == "transit":
                rel = "provider" if leg["buyer"] == us else "customer" if leg["seller"] == us else None
            else:
                rel = None  # backup, cache-only, joint bids: no ordinary routes
            if rel:
                out.append({"rel": rel, "id": a["id"], "priced": a["priced"], "flow": leg["flow"],
                            "on_time": level, "on_time_why": why, "terms": a["terms"]})
    return out


def counted_rels(links, require):
    """Relationships that count under the on-time rule. Free legs and legs that pay us always count."""
    rels = set()
    for link in links:
        pays_us = link["flow"] in ("none", "they pay")
        if pays_us or LEVELS[link["on_time"]] >= LEVELS[require]:
            rels.add(link["rel"])
    return rels


def label(rels):
    """The pair's single platform label under the usual rule: provider only if no peer/customer leg."""
    if not rels:
        return None
    return "provider" if rels == {"provider"} else ("customer" if "customer" in rels else "peer")


def offered_within(g, hop, rel, hops, seen_paths):
    """{dest: path} hop offers us under `rel`, at most `hops` ASes long (path includes hop)."""
    out = {d: p for d, p in R.valley_free(g, hop, rel == "provider").items() if len(p) <= hops}
    for path in seen_paths.get(hop, []):
        # A logged path through this first hop is real evidence of what it offered (under the label it had).
        for i in range(1, min(len(path), hops) + 1):
            out.setdefault(path[i - 1], path[:i])
    return out


def world_graph(state, world, found):
    w = state["worlds"][str(world)]
    us = w["seat"]["as_id"]
    latest = R.latest_logged(found).get(int(world))
    if latest is None:
        raise ValueError(f"W{world}: no round with both a statement and a switch log")
    rows = routes_mod.read_csv(routes_mod.decode(latest.log) / "routes_offered.csv")
    ap = R.assumptions_path(int(world), latest.round)
    assumptions = json.loads(ap.read_text()) if ap else {}
    known = R.dedupe(R.path_edges(rows, us, f"R{latest.round}") + R.assumption_edges(assumptions, us, ap.name if ap else "none"))
    ases = sorted(m["as_id"] for m in w["map"])
    hardware = [h for h in assumptions.get("hardware", []) if "as" in h]
    guesses = R.guess_edges(ases, us, hardware, known)
    seen_paths = {}
    for f in found:
        if f.world != int(world) or f.log is None:
            continue
        try:
            logged = routes_mod.read_csv(routes_mod.decode(f.log) / "routes_offered.csv")
        except (OSError, ValueError):
            continue
        for row in logged:
            if row["rel"] in R.ROUTE_RELS:
                path = [int(x) for x in str(row["as_path"]).split()]
                if path and R.TIER1 not in path and us not in path:
                    seen_paths.setdefault(path[0], []).append(path)
    return {"us": us, "round": latest.round, "known": known, "guesses": guesses, "seen_paths": seen_paths,
            "assumptions": ap.name if ap else None, "teams": {m["as_id"]: m["team"] for m in w["map"]},
            "neighbours": [nb["as_id"] for nb in w.get("neighbours", [])]}


def reach_of(g, rels_by_hop, hops, seen_paths, use_seen):
    """{dest: (first hop, path)} for every destination reached within `hops` ASes."""
    out = {}
    for hop in sorted(rels_by_hop):
        rel = label(rels_by_hop[hop])
        if rel is None:
            continue
        for d, p in offered_within(g, hop, rel, hops, seen_paths if use_seen.get(hop) else {}).items():
            out.setdefault(d, (hop, p))
    return out


def analyse(state, world, found, hops=1, require="full", guess=False, top=5, ignore_label_trap=False):
    G = world_graph(state, world, found)
    us, teams, n = G["us"], G["teams"], state["next_round"]["n"]
    g = R.graph(G["known"] + (G["guesses"] if guess else []), exclude={us})
    links = {x: our_links(state, world, teams.get(x), G["round"], n) for x in G["neighbours"] if x != us}
    counted = {x: counted_rels(ls, require) for x, ls in links.items()}
    # Logged paths are evidence only for a hop whose current label matches what it had when logged.
    use_seen = {x: bool(counted[x]) and counted[x] == {r["rel"] for r in links[x]} for x in counted}
    base = reach_of(g, {x: r for x, r in counted.items() if r}, hops, G["seen_paths"], use_seen)
    base.pop(us, None)

    candidates = []
    for x in sorted(counted):
        have = {r["rel"] for r in links[x]}
        excluded = [r for r in links[x] if r["rel"] == "provider" and
                    not (r["flow"] in ("none", "they pay") or LEVELS[r["on_time"]] >= LEVELS[require])]
        trap = sorted({r["id"] for r in links[x] if r["rel"] in ("peer", "customer")})
        new_rels = (counted[x] - {"peer", "customer"}) | {"provider"} if ignore_label_trap else counted[x] | {"provider"}
        offers = offered_within(g, x, label(new_rels), hops, {})
        gain = {d: p for d, p in offers.items() if d not in base and d != us}
        candidates.append({"as": x, "team": teams.get(x), "now": sorted(have),
                           "now_counted": sorted(counted[x]),
                           "replaces": [{"id": r["id"], "terms": r["terms"], "on_time": r["on_time"],
                                         "why": r["on_time_why"]} for r in excluded],
                           "label_trap": trap if trap and not ignore_label_trap else [],
                           "label_after": label(new_rels),
                           "gain": {str(d): p for d, p in sorted(gain.items())}})

    picks, covered = [], set(base)
    pool = [c for c in candidates if not c["label_trap"]]
    for _ in range(top):
        def marginal(c):
            return {int(d) for d in c["gain"]} - covered
        pool = [c for c in pool if marginal(c)]
        if not pool:
            break
        best = max(pool, key=lambda c: (len(marginal(c)), -c["as"]))
        picks.append({"as": best["as"], "team": best["team"], "adds": sorted(marginal(best)),
                      "replaces": [r["id"] for r in best["replaces"]]})
        covered |= marginal(best)
        pool.remove(best)
    others = sorted(set(teams) - {us})
    return {"world": int(world), "us": us, "logged_round": G["round"], "next_round": n, "hops": hops,
            "require_on_time": require, "guess": guess, "assumptions": G["assumptions"],
            "edges": {"known": len(G["known"]), "guess": len(G["guesses"]) if guess else 0},
            "base": {str(d): {"via": h, "path": p} for d, (h, p) in sorted(base.items())},
            "not_counted": {str(x): [r for r in links[x]] for x in links if links[x] and counted[x] != {r["rel"] for r in links[x]}},
            "candidates": candidates, "picks": picks,
            "after_picks": len(covered), "total": len(others),
            "unreached_after": sorted(set(others) - covered)}


def render(res):
    t = res["total"]
    lines = [f"## W{res['world']} (AS {res['us']}): routes as logged R{res['logged_round']}, agreements for R{res['next_round']}, "
             f"≤{res['hops']} link(s) from us (paths of ≤{res['hops'] + 1} ASes incl. us), buys need on-time ≥ {res['require_on_time']}{', guess edges on' if res['guess'] else ''}",
             f"Reached now: {len(res['base'])}/{t}.  After the picks: {res['after_picks']}/{t}.  "
             f"Graph: {res['edges']['known']} known/inferred edges ({res['assumptions']})."]
    if res["not_counted"]:
        lines.append("Buys not counted (no on-time clause): " + "; ".join(
            f"AS {x} #{r['id']} {', '.join(r['terms'])} [{r['on_time']}: {r['on_time_why']}]"
            for x, rs in res["not_counted"].items() for r in rs if r["rel"] == "provider"))
    lines.append("")
    lines.append("| Pick | Buy from | Adds | Replaces |")
    lines.append("|---|---|---|---|")
    for i, p in enumerate(res["picks"], 1):
        lines.append(f"| {i} | AS {p['as']} {p['team']} | {len(p['adds'])}: {', '.join(map(str, p['adds']))} | "
                     f"{', '.join('#' + str(x) for x in p['replaces']) or '—'} |")
    if not res["picks"]:
        lines.append("| — | no buy adds reach | | |")
    traps = [c for c in res["candidates"] if c["label_trap"] and c["gain"]]
    if traps:
        lines.append("")
        lines.append("Label traps (a peer or sale file covers R%d, so the pair stays labelled peer/customer):" % res["next_round"])
        for c in traps:
            lines.append(f"- AS {c['as']} {c['team']}: would add {', '.join(c['gain'])} only if "
                         f"{', '.join('#' + str(i) for i in c['label_trap'])} ended")
    lines.append(f"Unreached after the picks: {', '.join(map(str, res['unreached_after'])) or 'none'}")
    return "\n".join(lines)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--hops", type=int, default=1, help="max links from us on a counted path: 1 = us->X (2 ASes incl. us), 2 = us->X->D (3 ASes)")
    ap.add_argument("--require-on-time", choices=("none", "partial", "full"), default="full",
                    help="a buy counts only with at least this on-time level (default full)")
    ap.add_argument("--guess", action="store_true", help="add cfsim's guess that ASes sharing an IXP peer")
    ap.add_argument("--top", type=int, default=5)
    ap.add_argument("--world", type=int, action="append", help="limit to these worlds")
    ap.add_argument("--ignore-label-trap", action="store_true", help="assume peer/sale files with a seller end")
    ap.add_argument("--roots", nargs="+", type=Path, default=[ROOT / "runs"])
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()
    state = json.loads(next(r / "state.json" for r in args.roots if (r / "state.json").is_file()).read_text())
    found = inputs.find_rounds(args.roots, [])
    results = [analyse(state, w, found, args.hops, args.require_on_time, args.guess, args.top, args.ignore_label_trap)
               for w in sorted(state["worlds"], key=int) if not args.world or int(w) in args.world]
    if args.json:
        print(json.dumps({"as_of": state.get("as_of"), "worlds": results}, indent=1))
    else:
        print(f"# Buys by added reach (state as_of {state.get('as_of')})\n")
        print("\n\n".join(render(r) for r in results))


if __name__ == "__main__":
    main()
