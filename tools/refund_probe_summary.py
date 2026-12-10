"""Summarise refund-probe lines: per file, the billing behaviour across the random rounds."""
import collections, json, sys

meta = json.load(open(sys.argv[2]))
by_file = collections.defaultdict(list)
for line in open(sys.argv[1]):
    if line.startswith("PROBE "):
        r = json.loads(line[6:])
        by_file[r["id"]].append(r)

near = lambda x, y, tol=0.01: abs(x - y) <= tol

def verdict(r, cap, cache):
    a, full, only = r["actual"], r["all_on_time"], r["on_time_only"]
    if any(isinstance(x, str) for x in (a, full, only)):
        return "error", None
    sign = 1 if full >= 0 else -1  # measure from the payer's side
    a, full, only = a * sign, full * sign, only * sign
    if cap and near(full, cap) and near(a, cap):
        return "file clamps at its cap (no info)", None
    if near(full, 0) and near(a, 0):
        return "nothing owed, e.g. under free allowance (no info)", None
    if near(a, full):
        return ("every Mb billed" if not near(a, only) else "late/lost had no effect (no info)"), None
    if near(a, only):
        return "late/lost free", None
    if cache and any(near(a, full * s, max(0.05 * full, 0.01)) for s in r["web_video_share"]):
        return "fixed amount scaled by on-time share (late free, nothing paid back)", None
    if near(a, 0):
        return "refund, bill floored at $0", None
    if a < full:
        return "refund", round(full - a, 2)
    return "above all-on-time (odd)", None

for fid, rows in by_file.items():
    m = meta[str(fid)]
    counts, deltas = collections.Counter(), []
    for r in rows:
        v, d = verdict(r, m.get("cap"), m["cache"])
        counts[v] += 1
        if d is not None:
            deltas.append((d, r))
    note = ""
    if deltas:
        ds = {d for d, _ in deltas}
        if len(ds) == 1:
            note = f" -> fixed refund ${ds.pop():.2f} a round"
        else:
            negative = sum(1 for _, r in deltas if (r["actual"] * (1 if r["all_on_time"] >= 0 else -1)) < 0)
            note = f" -> refund varies with late/lost Mb (${min(ds):.2f} to ${max(ds):.2f}; payer receives money in {negative} rounds)"
    print(f"#{fid} W{m['world']} {m['role']} with {', '.join(m['with'])} ({m['src']}): "
          + "; ".join(f"{k} {v}" for k, v in counts.most_common()) + note)
