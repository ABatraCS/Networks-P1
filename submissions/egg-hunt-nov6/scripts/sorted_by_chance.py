"""Chance that won eggs' levels look sorted inside each category block.

Null model: within each category, the numbers of its eggs are a random
permutation of its levels. We only observe won eggs, so test whether the
observed won eggs (by number) have non-decreasing levels.
"""
import itertools
from math import factorial

OBSERVED = {"Traffic": [0, 1, 2], "Link": [1, 2, 2], "Failure": [0, 1, 1, 2]}


def chance_sorted(levels):
    perms = list(itertools.permutations(levels))
    return sum(list(p) == sorted(p) for p in perms) / len(perms)


def main():
    total = 1.0
    for name, levels in OBSERVED.items():
        p = chance_sorted(levels)
        total *= p
        print(f"{name:8s} levels {levels}: P(sorted by chance) = {p:.3f}")
    print(f"joint P(all sorted by chance) = {total:.4f} (1 in {1/total:.0f})")


if __name__ == "__main__":
    main()
