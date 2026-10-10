#!/usr/bin/env python3
"""Compare sweep results for one or more builds, as markdown.

    compare.py BUILD...            per-run F1/F2 table, summary, per-run detail
    compare.py --diff A B          only the runs where A and B differ

Reads out/<build>/<world>-x<load>.json written by sweep.sh.
"""
import glob
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")
GRADED_LOADS = (1.0, 1.5)
SMALL_PRESETS = ("janestreet", "fortnite")  # the 200-byte senders


def load_build(build):
    runs = {}
    for path in glob.glob(os.path.join(OUT, build, "*.json")):
        m = re.match(r"(.+)-x([0-9.]+)\.json$", os.path.basename(path))
        if not m:
            continue
        try:
            with open(path) as f:
                runs[(m.group(1), float(m.group(2)))] = json.load(f)
        except (OSError, ValueError):
            pass
    if not runs:
        sys.exit(f"no results under {os.path.join(OUT, build)}; run sweep.sh first")
    return runs


def mn(xs):
    xs = [x for x in xs if x is not None]
    return min(xs) if xs else None


def mx(xs):
    xs = [x for x in xs if x is not None]
    return max(xs) if xs else None


def metrics(d):
    """Everything the tables need from one run's JSON card, or None."""
    if d is None:
        return None
    s = d.get("series") or {}
    ctl = s.get("control") or {}
    cust = d.get("customers") or []
    return {
        "status": d.get("status"),
        "passed": bool(d.get("passed")),
        "f1": mn(c.get("min_share_pct") for c in cust),
        "f2": mn(s.get("utilization_pct") or []),
        "f3": d.get("link_down_declarations", 0),
        "ctl_drops": sum(ctl.get("control_drops") or []),
        "ack_drops": sum(ctl.get("ack_drops") or []),
        "gap": mx(ctl.get("worst_gap_ms") or []),
        "drops": sum((d.get("drops_by_reason") or {}).values()),
        "goodput": sum(c.get("goodput_mbps") or 0 for c in cust),
        "small_p99": mx(c.get("worst_p99_ms") for c in cust
                        if c.get("preset") in SMALL_PRESETS),
    }


def fmt_load(l):
    return f"{l:g}"


def num(v, nd=0):
    return "–" if v is None else f"{v:.{nd}f}"


def cell(m):
    if m is None or m["status"] == "n/a":
        return "n/a"
    return f"{num(m['f1'])}/{num(m['f2'])} {'ok' if m['passed'] else 'FAIL'}"


def rng(xs, nd=1, unit=""):
    xs = [x for x in xs if x is not None]
    if not xs:
        return "–"
    lo, hi = min(xs), max(xs)
    s = f"{lo:.{nd}f}" if f"{lo:.{nd}f}" == f"{hi:.{nd}f}" else f"{lo:.{nd}f}–{hi:.{nd}f}"
    return s + unit


def table(header, rows):
    out = ["| " + " | ".join(header) + " |", "|" + "---|" * len(header)]
    out += ["| " + " | ".join(str(c) for c in r) + " |" for r in rows]
    return "\n".join(out)


def main(argv):
    diff = False
    if argv and argv[0] == "--diff":
        diff = True
        argv = argv[1:]
        if len(argv) != 2:
            sys.exit("usage: compare.py --diff A B")
    if not argv:
        sys.exit(__doc__.strip())
    builds = argv
    data = {b: {k: metrics(v) for k, v in load_build(b).items()} for b in builds}
    keys = sorted(set().union(*(d.keys() for d in data.values())))

    # (a) worst F1 / worst F2 per world x load
    rows = []
    for k in keys:
        cells = [cell(data[b].get(k)) for b in builds]
        if diff and cells[0] == cells[1]:
            continue
        rows.append([k[0], fmt_load(k[1])] + cells)
    print("**Worst F1 / worst F2**" + (" (runs that differ)" if diff else "") + "\n")
    print(table(["world", "load"] + builds, rows) if rows else "_no differences_")
    print()

    # (b) summary, one column per build
    def col(b):
        ms = [data[b].get(k) for k in keys]
        ok = [m for m in ms if m is not None and m["status"] != "n/a"]
        graded = [data[b].get(k) for k in keys if k[1] in GRADED_LOADS]
        graded = [m for m in graded if m is not None]
        return [
            f"{sum(m['passed'] for m in ok)} of {len(keys)}",
            f"{sum(m['passed'] for m in graded)} of {sum(1 for k in keys if k[1] in GRADED_LOADS)}",
            f"{sum(m['ack_drops'] for m in ok):,} / {sum(m['ctl_drops'] for m in ok):,}",
            f"{sum(m['f3'] for m in ok)}",
            rng([m["gap"] for m in ok], 1, " ms"),
            num(mx(m["small_p99"] for m in ok), 1) + " ms",
            f"{sum(m['drops'] for m in ok):,}",
            f"{sum(m['goodput'] for m in ok):.2f} Mbit/s",
        ]
    labels = [
        "runs passed",
        "graded runs (×1, ×1.5) passed",
        "ack / control drops, all runs",
        "`link_down` declarations, all runs",
        "worst greeting gap (per-run range)",
        "worst JS/Fortnite p99",
        "customer drops, all runs",
        "summed goodput, all runs",
    ]
    cols = [col(b) for b in builds]
    print(table([""] + builds, [[lab] + [c[i] for c in cols] for i, lab in enumerate(labels)]))
    print()

    # (c) per-run detail
    print("**Per run:** F3 link_down · control+ack drops · worst greeting gap ms · "
          "customer drops · goodput Mbit/s · worst JS/Fortnite p99 ms\n")
    rows = []
    for k in keys:
        cells = []
        for b in builds:
            m = data[b].get(k)
            if m is None or m["status"] == "n/a":
                cells.append("n/a")
            else:
                cells.append(f"{m['f3']} · {m['ctl_drops'] + m['ack_drops']} · {num(m['gap'], 1)} · "
                             f"{m['drops']} · {m['goodput']:.2f} · {num(m['small_p99'], 1)}")
        if diff and cells[0] == cells[1]:
            continue
        rows.append([k[0], fmt_load(k[1])] + cells)
    print(table(["world", "load"] + builds, rows) if rows else "_no differences_")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except BrokenPipeError:
        sys.stderr.close()
