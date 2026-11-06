"""Enumerate egg-number layouts consistent with won eggs.

Assumes categories occupy contiguous blocks in order Customer, Traffic,
Link, Failure and levels are non-decreasing (easy<medium<hard) inside a
block. Prints marginal category/level odds per unwon egg number.
"""
import itertools
from collections import Counter, defaultdict

KNOWN = {1: ("C", 0), 7: ("T", 0), 10: ("T", 1), 12: ("T", 2),
         14: ("L", 1), 15: ("L", 2), 16: ("L", 2),
         17: ("F", 0), 18: ("F", 1), 19: ("F", 1), 20: ("F", 2)}
TOTAL = Counter({0: 4, 1: 9, 2: 7})
UNWON = [n for n in range(1, 21) if n not in KNOWN]
LEVEL_NAME = "EMH"


def block_layouts():
    for customer_end in range(1, 7):
        for traffic_end in range(12, 14):
            cats = {}
            for n in range(1, 21):
                cats[n] = ("C" if n <= customer_end else "T" if n <= traffic_end
                           else "L" if n <= 16 else "F")
            if all(cats[n] == c for n, (c, _) in KNOWN.items()):
                yield customer_end, traffic_end, cats


def level_assignments(cats):
    known_counts = Counter(lvl for _, lvl in KNOWN.values())
    need = TOTAL - known_counts
    for combo in itertools.product(range(3), repeat=len(UNWON)):
        if Counter(combo) != need:
            continue
        levels = {**{n: l for n, (_, l) in KNOWN.items()}, **dict(zip(UNWON, combo))}
        blocks = defaultdict(list)
        for n in range(1, 21):
            blocks[cats[n]].append(levels[n])
        if all(seq == sorted(seq) for seq in blocks.values()):
            yield levels


def main():
    rows = []
    for customer_end, traffic_end, cats in block_layouts():
        for levels in level_assignments(cats):
            rows.append((customer_end, traffic_end, cats, levels))
    print(f"consistent layouts: {len(rows)}")
    by_split = Counter((c, t) for c, t, _, _ in rows)
    for (c, t), k in sorted(by_split.items()):
        sizes = (c, t - c, 16 - t, 4)
        print(f"  Customer 1-{c}, Traffic {c+1}-{t}, Link {t+1}-16 sizes C/T/L/F={sizes}: {k} level layouts")
    for weighting in ("uniform-over-layouts", "uniform-over-splits"):
        print(f"\n== marginals, {weighting} ==")
        split_weight = {s: 1 / k for s, k in by_split.items()}
        for n in UNWON:
            cat_w, lvl_w, tot = Counter(), Counter(), 0.0
            for c, t, cats, levels in rows:
                w = 1.0 if weighting == "uniform-over-layouts" else split_weight[(c, t)]
                cat_w[cats[n]] += w
                lvl_w[LEVEL_NAME[levels[n]]] += w
                tot += w
            cat_s = " ".join(f"{k}:{v/tot:4.0%}" for k, v in sorted(cat_w.items()))
            lvl_s = " ".join(f"{k}:{lvl_w[k]/tot:4.0%}" for k in LEVEL_NAME)
            print(f"  egg {n:2d}  category {cat_s:28s} level {lvl_s}")


if __name__ == "__main__":
    main()
