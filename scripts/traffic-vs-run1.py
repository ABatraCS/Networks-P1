#!/usr/bin/env python3
"""Hold a simulated run's traffic to truth run 1's, customer by customer.

    scripts/traffic-vs-run1.py submissions/run1/team.log runs/truth-like/1.0.team

Both are team logs of our_logger (the format in examples/our_logger/src/lib.rs).
Prints each customer's mean bytes a second entering the network (TRAFFIC,
ingress cells, classes 0-3), matched by prefix, and every port's LINKS bytes a
second, summed. Run 1 named only 15 customers; the rest are its `cust0`, so
the totals over every customer are the comparison that counts.

Exit 0 when both logs decode, 1 when either holds no TRAFFIC.
"""

from __future__ import annotations

import argparse
import importlib.util
import ipaddress
import sys
from collections import defaultdict
from pathlib import Path

TAG_CUSTOMERS, TAG_TRAFFIC, TAG_LINKS = 3, 4, 9
EGRESS_BIT, CLASS_MASK, NEW_CONNECTIONS = 0x40, 0x3F, 4


def stress_check():
    """scripts/stress-check.py as a module, for its decoder."""
    spec = importlib.util.spec_from_file_location("stress_check", Path(__file__).with_name("stress-check.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def rates(records: list) -> tuple[dict[str, float], float]:
    """Mean ingress bytes a second per customer prefix, and LINKS bytes a second."""
    names = {k + 1: f"{ipaddress.IPv4Address(prefix)}/{length}"
             for tag, _, cells in records if tag == TAG_CUSTOMERS
             for k, (prefix, length) in enumerate(cells)}
    traffic = [(head, cells) for tag, head, cells in records if tag == TAG_TRAFFIC]
    links = [(head, cells) for tag, head, cells in records if tag == TAG_LINKS]
    seconds = max(len({head[1] for head, _ in traffic}), 1)
    by_customer = defaultdict(int)
    for _, cells in traffic:
        for customer, cls, _, nbytes in cells:
            if not cls & EGRESS_BIT and cls & CLASS_MASK != NEW_CONNECTIONS:
                by_customer[names.get(customer, f"cust{customer}")] += nbytes
    link_seconds = max(len({head[1] for head, _ in links}), 1)
    link_bytes = sum(nbytes for _, cells in links for _, nbytes in cells)
    return {name: b / seconds for name, b in by_customer.items()}, link_bytes / link_seconds


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("run1", type=Path, help="truth run 1's team log")
    ap.add_argument("sim", type=Path, help="a simulated run's team log")
    args = ap.parse_args()
    decode = stress_check().decode
    (real, real_links), (sim, sim_links) = (rates(decode(p.read_bytes())[0]) for p in (args.run1, args.sim))
    if not real or not sim:
        print(f"no TRAFFIC in {args.run1 if not real else args.sim}", file=sys.stderr)
        return 1
    print(f"{'customer':22} {'run 1 B/s':>10} {'sim B/s':>10} {'sim/run 1':>9}")
    for name in sorted(real, key=lambda k: -real[k]):
        print(f"{name:22} {real[name]:10.0f} {sim.get(name, 0):10.0f} {sim.get(name, 0) / real[name]:9.2f}")
    print(f"every customer: run 1 {sum(real.values()):,.0f} B/s, sim {sum(sim.values()):,.0f} B/s, "
          f"sim/run 1 {sum(sim.values()) / sum(real.values()):.2f}")
    print(f"LINKS, every port: run 1 {real_links:,.0f} B/s, sim {sim_links:,.0f} B/s, "
          f"sim/run 1 {sim_links / real_links:.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
