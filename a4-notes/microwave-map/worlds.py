#!/usr/bin/env python3
"""Write the four real world layouts into page.html (between /*WORLDS-BEGIN*/ and /*WORLDS-END*/).

Sources, all local files (no website access; R34):
  - api-snapshot/state.json: seats and teams, our seat, our agreements and agreement files, neighbours.
  - api-snapshot/statement-w<N>-r2.json: our Round 2 Trading q and Jane Street income (rival q^2 anchor).
  - LINKS below: installed cross-ring links from the archived 2026-11-12 map
    (obsolete/a4-notes/worlds/world-<N>-links.md). The read API does not list other teams' hardware.
Model AS index = game as_id - 1 (sector*4 + slot).

Usage: python3 a4-notes/microwave-map/worlds.py [--state api-snapshot/state.json]
"""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGE = Path(__file__).resolve().parent / "page.html"
ROUND = 3  # the round whose agreements count as "signed"
LINK_MS = {"microwave": 12, "ordinary": 22}
# world -> [(owner as_id, kind, from IXP, to IXP)], archived map of 2026-11-12 (installed since Round 2)
LINKS = {
    1: [(14, "microwave", 3, 7), (3, "ordinary", 0, 4)],
    2: [(14, "microwave", 3, 7), (19, "ordinary", 4, 0)],
    3: [(18, "microwave", 4, 0), (5, "ordinary", 1, 5)],
    4: [(6, "microwave", 1, 5), (21, "ordinary", 5, 1)],
}


def code_of(name):
    """Three-letter team code as files use them: BLA = Burst Lanterns, BMO = Bmobile, 123 = 123455."""
    words = name.split()
    return (words[0][0] + words[1][:2] if len(words) > 1 else words[0][:3]).upper()


def build(state_path):
    s = json.loads(Path(state_path).read_text())
    me = s["team"]
    out = []
    for wid in sorted(s["worlds"], key=int):
        w, n = s["worlds"][wid], int(wid)
        names = [None] * 32
        ai = []
        for m in w["map"]:
            names[m["as_id"] - 1] = m["team"] or "starter"
            if m["ai"]:
                ai.append(m["as_id"] - 1)
        by_name = {t: i for i, t in enumerate(names)}
        by_name.update({code_of(t): i for i, t in enumerate(names)})
        us = w["seat"]["as_id"] - 1

        def other(a, b):
            x = b if by_name.get(a) == us else a
            return by_name.get(x)

        peers, peers_open, transit_open, transit = set(), set(), [], []
        for a in s["agreements"]:
            if a["world"] == n and a["rounds"][0] <= ROUND <= a["rounds"][1] and not a.get("declined"):
                o = other(a["a"], a["b"])
                if o is not None and a["kind"] == "peer":
                    peers.add(o)
                elif o is not None and a["kind"] == "transit" and by_name.get(a["a"]) == us:
                    transit.append(o)
        for f in s["agreement_files"]:
            if f["world"] != n or "links" not in f:
                continue
            for x, y, kind in f["links"]:
                if us not in (by_name.get(x), by_name.get(y)):
                    continue
                o = other(x, y)
                signed = f["status"] == "signed" and f.get("in_force") and f["in_force"][0] <= ROUND <= f["in_force"][1]
                if kind == "peer":
                    (peers if signed else peers_open if f["status"] == "open" else set()).add(o)
                elif kind == "transit" and by_name.get(x) == us:
                    price = next((float(t[2]) for t in f.get("terms", []) if t[0] == "price"), None)
                    if signed:
                        transit.append(o)
                    elif f["status"] == "open":
                        transit_open.append({"as": o, "file": f["id"], "price": price})
        nb = {x["as_id"] - 1 for x in w["neighbours"]}
        links = []
        for owner, kind, a, b in LINKS[n]:
            o = owner - 1
            links.append({"as": o, "end": (a - o // 4) % 8, "kind": kind, "ms": LINK_MS[kind], "from": a, "to": b,
                          "team": names[o], "landsAtOurIxp": o in nb and (o // 4 - us // 4) % 8 not in (0, 1, 7)})
        st = json.loads((ROOT / f"api-snapshot/statement-w{n}-r2.json").read_text())
        q, inc = st["q"]["Jane Street"], st["companies"]["Jane Street"]
        out.append({
            "id": n, "asOf": s["as_of"], "us": us, "names": names, "ai": sorted(ai), "links": links,
            "peers": sorted(peers - {None}), "peersOpen": sorted(peers_open - peers - {None}),
            "transit": sorted(set(transit)), "transitOpen": transit_open,
            "trading": {"q": round(q, 4), "income": round(inc, 2), "rivalSumSq": round(q * q * (800 / inc - 1), 4), "round": 2},
            "linksSource": "archived map 2026-11-12 (obsolete/a4-notes/worlds/world-%d-links.md)" % n,
        })
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--state", default=str(ROOT / "api-snapshot/state.json"))
    args = ap.parse_args()
    data = json.dumps(build(args.state), separators=(",", ":"))
    html = PAGE.read_text()
    new, k = re.subn(r"/\*WORLDS-BEGIN\*/.*?/\*WORLDS-END\*/", lambda _: "/*WORLDS-BEGIN*/" + data + "/*WORLDS-END*/", html, flags=re.S)
    if k != 1:
        raise SystemExit("page.html has no WORLDS markers")
    PAGE.write_text(new)
    for w in json.loads(data):
        print(f"W{w['id']}: us {w['names'][w['us']]} (S{w['us'] // 4}{'ABCD'[w['us'] % 4]}), peers {[w['names'][p] for p in w['peers']]}, "
              f"open peers {len(w['peersOpen'])}, open transit {[(w['names'][t['as']], t['file']) for t in w['transitOpen']]}, "
              f"links {[(l['team'], l['kind'], l['from'], l['to'], l['landsAtOurIxp']) for l in w['links']]}, trading {w['trading']}")


if __name__ == "__main__":
    main()
