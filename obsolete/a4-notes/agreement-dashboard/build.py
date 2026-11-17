#!/usr/bin/env python3
"""Build page.html from template.html and the saved world snapshots.

Inputs (all local files a person saved; nothing here touches the game website):
  obsolete/a4-notes/worlds/snapshots.json     seats, our agreements, pending offers, hardware (latest saved Worlds HTML)
  obsolete/a4-notes/worlds/round2-links.json  other teams' signed agreements seen in the ledger PDF
  TERMS below                        prices and caps read from runs/a4-r1/NetworkArena Grid · Agreements.pdf (Nov 12 00:01 CT)

Usage: python3 obsolete/a4-notes/agreement-dashboard/build.py
"""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORLDS = HERE.parent / "worlds"
ME_TEAM = 10

# Historical terms only: never used as a final signed price or in estimated bills.
# (world, team id, kind) -> terms, transcribed from the Agreements PDF.
TERMS = {
    (2, 22, "buy"): {"price": 1.20, "cap": 450},
    (2, 1, "buy"): {"price": 0.85, "cap": 800, "refund": 10, "minOn": 0.70},
    (1, 8, "backup_buy"): {"fee": 10, "price": 0.15, "cap": 75},
    (4, 1, "sell"): {"price": 0.50, "cap": 400, "refund": 50, "minOn": 0.90,
                     "note": "Round 1: 158 Mb metered, $79.12 received"},
}
CROSS_MS = {"cross_ring.microwave": 12, "cross_ring.ordinary": 22}
HW_NAMES = {"second_cable": "second cable", "repair_crew": "repair crew",
            "upgrades.buffer": "buffer upgrade", "upgrades.program_memory": "program memory"}


def kind_of(row):
    if row["kind"] == "transit":
        return "buy" if "BUY" in row["side"] else "sell"
    if row["kind"] == "backup":
        return "backup_buy" if "BUY" in row["side"] else "backup_sell"
    return row["kind"]  # peer


def main():
    snaps = json.loads((WORLDS / "snapshots.json").read_text())
    links = json.loads((WORLDS / "round2-links.json").read_text())
    out = []
    for w in "1234":
        s = snaps[w]
        wn = int(w)
        as_of = {x["team"]: x["as_id"] for x in s["seats"]}
        me = as_of[ME_TEAM]
        seats = [{"as": x["as_id"], "name": x["name"], "ai": x.get("kind") == "ai"} for x in s["seats"]]
        cross = [{"as": h["as_id"], "ixp": h["ixp"], "far": h["far"], "ms": CROSS_MS[h["key"]],
                  "kind": "microwave" if "micro" in h["key"] else "ordinary"}
                 for h in s["hardware"] if h["key"] in CROSS_MS]
        hw = [HW_NAMES[h["key"]] for h in s["hardware"] if h["as_id"] == me and h["key"] in HW_NAMES]

        # Map labels establish our role, but never the final signed price.
        def signed_terms(other, kind):
            candidates = [e for e in links["evidence_rows"]
                          if e["world"] == wn and "pdf_page" in e
                          and {e["party_a_as"], e["party_b_as"]} == {me, other}
                          and e["kind"] == "transit" and kind in ("buy", "sell")
                          and e.get("round_start", 99) <= 2 <= e.get("round_end", 0)
                          and not e.get("activity_uncertain")
                          and e.get("transit_direction") == (
                              "party_a_buys_from_party_b" if
                              (e["party_a_as"] == me) == (kind == "buy") else
                              "party_b_buys_from_party_a")]
            if len(candidates) != 1:
                return None
            e = candidates[0]
            t = e.get("terms") or {}
            return {"price": t.get("price"), "cap": e.get("max_dollars"),
                    "refund": t.get("refund"), "minOn": t.get("min_on_time"),
                    "note": f"signed ledger R{e['round_start']}–{e['round_end']}"}

        ours = {}
        for a in s["agreements"]:
            k = (as_of[a["team"]], kind_of(a))
            e = ours.setdefault(k, {"as": k[0], "kind": k[1], "state": "signed", "n": 0,
                                    "terms": signed_terms(k[0], k[1]),
                                    "recordedTerms": TERMS.get((wn, a["team"], k[1]))})
            e["n"] += a["n"]
        for o in s["offers"]:
            k = (as_of[o["team"]], kind_of(o))
            ours[("offer", o["id"]) + k] = {"as": k[0], "kind": k[1], "state": "in" if o["dir"] == "in" else "out",
                                    "n": 1, "offerId": o["id"], "terms": None,
                                    "recordedTerms": TERMS.get((wn, o["team"], k[1]))}

        others, seen = [], set()
        for e in links["evidence_rows"]:
            if e["world"] != wn or "pdf_page" not in e:
                continue
            a, b = e["party_a_as"], e["party_b_as"]
            if me in (a, b):
                continue
            kind = "transit" if e["kind"] == "transit" else "peer"
            key = (min(a, b), max(a, b), kind)
            if key in seen:
                continue
            seen.add(key)
            row = {"a": a, "b": b, "kind": kind,
                   "uncertain": e.get("activity_uncertain", False)}
            if kind == "transit":
                direction = e.get("transit_direction")
                row["seller"] = (b if direction == "party_a_buys_from_party_b" else
                                 a if direction == "party_b_buys_from_party_a" else 0)
                row["guess"] = ("direction supported by source" if row["seller"] else
                                "direction unknown; excluded until a hypothetical seller is chosen")
                row["terms"] = {"price": e["terms"].get("price"), "cap": e.get("max_dollars")}
            others.append(row)
        out.append({"w": wn, "me": me, "seats": seats, "cross": cross, "hw": hw,
                    "ours": list(ours.values()), "others": others,
                    "saved": s["source"]["local_file_modified_at"]})

    data = json.dumps(out, ensure_ascii=False, separators=(",", ":"))
    page = (HERE / "template.html").read_text().replace("__DATA__", data)
    (HERE / "page.html").write_text(page)
    print(f"page.html: {len(page)} bytes; " + ", ".join(
        f"W{x['w']} AS{x['me']} ours={len(x['ours'])} others={len(x['others'])} cross={len(x['cross'])}" for x in out))


if __name__ == "__main__":
    main()
