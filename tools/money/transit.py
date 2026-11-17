"""Historical settlement receipts and border volumes, without inventing transit paths.

Statements settle per counterpart, and readings meter per AS pair. Neither
identifies the next neighbour used by a particular customer's packets.
"""
import json
from collections import defaultdict
from dataclasses import asdict


def _agreements(state, world, round_number, team):
    """Matching saved agreements are context, never an allocation of dollars."""
    me = state.get("team")
    labels = []
    for agreement in state.get("agreements", []):
        first, last = agreement["rounds"]
        if agreement["world"] != world or not first <= round_number <= last:
            continue
        if {agreement["a"], agreement["b"]} != {me, team}:
            continue
        kind = agreement["kind"]
        role = "customer" if agreement["b"] == me else "provider"
        relationship = f"{kind} {role}" if kind in ("transit", "backup") else kind
        labels.append(f"{relationship} · agreement {agreement['id']}")
    for agreement in state.get("agreement_files", []):
        active = agreement.get("in_force")
        if agreement["world"] != world or agreement.get("status") != "signed" or not active:
            continue
        if not active[0] <= round_number <= active[1]:
            continue
        alias = dict(zip(agreement.get("parties_as_written", []),
                         [p["team"] for p in agreement.get("parties", [])]))
        for a, b, kind in agreement.get("links") or []:
            a, b = alias.get(a, a), alias.get(b, b)
            if {a, b} != {me, team}:
                continue
            role = "customer" if b == me else "provider"
            relationship = f"{kind} {role}" if kind in ("transit", "backup") else kind
            labels.append(f"{relationship} · file {agreement['id']}")
    return sorted(set(labels))


def history(files, statement, link_rows):
    state_path = files.statement.parent / "state.json"
    state = json.loads(state_path.read_text()) if state_path.is_file() else {}
    names = {s["as_id"]: s.get("team") for s in
             state.get("worlds", {}).get(str(files.world), {}).get("map", [])}
    by_neighbour = defaultdict(list)
    for row in link_rows or []:
        names[row.neighbour] = row.team or names.get(row.neighbour)
        by_neighbour[row.neighbour].append(asdict(row))
    received = []
    for neighbour, amount in statement["paid_by"].items():
        asn = int(neighbour)
        rows = by_neighbour[asn]
        total = lambda key, direction=None: sum(r[key] for r in rows if direction is None or r["direction"] == direction)
        received.append({
            "neighbour": asn, "team": names.get(asn) or f"AS {asn}",
            "received": amount, "paid": statement["paid_to"].get(str(asn), 0.0),
            "agreements": _agreements(state, files.world, files.round, names.get(asn)),
            "in_mb": None if link_rows is None else total("mb", "in"),
            "out_mb": None if link_rows is None else total("mb", "out"),
            "on_time_mb": None if link_rows is None else total("on_time_mb"),
            "classes": rows,
        })
    received.sort(key=lambda row: (-row["received"], row["neighbour"]))
    outgoing_total = sum(row.mb for row in link_rows or [] if row.direction == "out")
    outgoing = []
    for asn, rows in by_neighbour.items():
        sent = [r for r in rows if r["direction"] == "out"]
        volume = sum(r["mb"] for r in sent)
        if not volume:
            continue
        outgoing.append({
            "neighbour": asn, "team": names.get(asn) or ("Tier-1" if asn == 100 else f"AS {asn}"),
            "agreements": _agreements(state, files.world, files.round, names.get(asn)),
            "mb": volume, "on_time_mb": sum(r["on_time_mb"] for r in sent),
            "share": volume / outgoing_total, "classes": sent,
        })
    return {
        "received": received, "received_total": sum(statement["paid_by"].values()),
        "outgoing": None if link_rows is None else sorted(outgoing, key=lambda row: (-row["mb"], row["neighbour"])),
        "agreement_source": str(state_path) if state else None, "agreement_as_of": state.get("as_of"),
        "statement_source": str(files.statement), "readings_source": str(files.readings) if files.readings else None,
    }
