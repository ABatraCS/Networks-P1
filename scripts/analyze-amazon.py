#!/usr/bin/env python3
"""Extract auditable Amazon evidence from the two archived truth logs.

Run from anywhere: python3 scripts/analyze-amazon.py [--out DIRECTORY]
Uses the repository decoder; never runs a simulation or submits a claim.
Run1 unknown counters remain unknown. Run2 held counters remain estimates.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import ipaddress as ip
import json
import os
from pathlib import Path
import runpy
from collections import Counter, defaultdict

ROOT = Path(__file__).resolve().parents[1]
DECODER = runpy.run_path(str(ROOT / "scripts/stress-check.py"))
PROTO = {0: "other", 1: "TCP", 2: "UDP", 3: "ACK", 4: "new_pair_hash"}


def write_csv(path, rows):
    if not rows:
        path.write_text("")
        return
    with path.open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, default=ROOT / "runs/submit/run2/amazon-analysis")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    names = []
    for line in (ROOT / "runs/submit/run2/customers.txt").read_text().splitlines():
        prefix, name = line.split(maxsplit=1)
        names.append((ip.ip_network(prefix), name))
    names.sort(key=lambda n: -n[0].prefixlen)

    def identify(addr):
        return next(((str(n), name) for n, name in names if ip.ip_address(addr) in n), ("unlisted", "unlisted"))

    def amazon(addr):
        return "Amazon" in identify(addr)[1]

    all_pairs, traffic, raw_traffic, raw_context, sizes, totals = [], [], [], [], [], []
    summary = {"scope": [dict(cidr=str(n), name=name) for n, name in names if "Amazon" in name], "runs": {}}
    series = {}
    flow_sources = defaultdict(dict)
    for run in (1, 2):
        path = ROOT / f"runs/submit/run{run}/team.log"
        data = path.read_bytes()
        raw, used, by_bytes = DECODER["decode"](data)
        assert used == len(data), f"run{run}: incomplete decode {used}/{len(data)}"
        records = DECODER["filled"](raw)
        ranges = {i + 1: (addr, prefix) for t, _, cells in raw if t == 3 for i, (addr, prefix) in enumerate(cells)}
        selected = {i for i, (a, _) in ranges.items() if amazon(a)}
        assert (len(selected) == 0 if run == 1 else len(selected) == 6)
        pairs, ann, flow_pairs = [], [], defaultdict(list)
        observed = defaultdict(set)
        explicit = set()
        cumulative = defaultdict(lambda: [0, 0])
        persecond = defaultdict(lambda: [0, 0])

        def label(cust):
            if cust == 0:
                return "unresolved", "unresolved (not assigned to Amazon)"
            addr, prefix = ranges[cust]
            return f"{ip.ip_address(addr)}/{prefix}", identify(addr)[1]

        def traffic_row(h, c, evidence):
            switch, sec = h[:2]
            cust, cls, packets, nbytes = c
            cidr, name = label(cust)
            return dict(run=run, switch=switch, second=sec, customer=cust, cidr=cidr,
                        name=name, class_code=cls, protocol=PROTO[cls & 63],
                        direction="receive" if cls & 64 else "send",
                        unnumbered=bool(cls & 128), packets=packets, bytes=nbytes, evidence=evidence)

        for t, h, cells in raw:
            if t in (4, 18):
                observed[h[0]].add(h[1])
                for c in cells:
                    explicit.add((h[0], h[1], c[0], c[1]))
                    if c[0] in selected or (c[0] == 0 and h[0] in (7, 8, 12)):
                        raw_traffic.append(traffic_row(h, c, "explicit"))
            if t == 6:
                for a, b in cells:
                    if not (amazon(a) or amazon(b)):
                        continue
                    sa, sn = identify(a)
                    da, dn = identify(b)
                    row = dict(run=run, switch=h[0], report_second=h[1], source=str(ip.ip_address(a)),
                               source_range=sa, source_name=sn, destination=str(ip.ip_address(b)),
                               destination_range=da, destination_name=dn, self_announcement=a == b)
                    all_pairs.append(row)
                    if a == b:
                        ann.append(row)
                    else:
                        pairs.append(row)
                        flow_pairs[sa, str(ip.ip_address(b))].append(row)
            if t == 25:
                for c in cells:
                    if c[0] in selected:
                        sizes.append(dict(run=run, switch=h[0], window=h[1], customer=c[0],
                                          samples=c[1], q1_code=c[2], q2_code=c[3], q3_code=c[4],
                                          approximate_q1_bytes=2 ** ((c[2]-1)/16),
                                          approximate_q2_bytes=2 ** ((c[3]-1)/16),
                                          approximate_q3_bytes=2 ** ((c[4]-1)/16)))
            # Preserve all records on relevant switches to make negative checks auditable.
            if t in (7, 8, 9, 10, 11, 12, 22, 25, 35, 36) and (h[0] in (7, 8, 12) or t in (22, 35, 36)):
                raw_context.append(dict(run=run, tag=t, head=h, cells=cells))
        for t, h, cells in records:
            if t not in (4, 18):
                continue
            for c in cells:
                cust, cls, packets, nbytes = c
                if cust not in selected and not (cust == 0 and h[0] in (7, 8, 12)):
                    continue
                evidence = "explicit" if (h[0], h[1], cust, cls) in explicit else "held_estimate"
                traffic.append(traffic_row(h, c, evidence))
                cumulative[h[0], cust, cls][0] += packets
                cumulative[h[0], cust, cls][1] += nbytes
                persecond[h[0], h[1], cust, cls][0] += packets
                persecond[h[0], h[1], cust, cls][1] += nbytes
        series[run] = persecond
        for (sw, cust, cls), (p, b) in sorted(cumulative.items()):
            row = traffic_row((sw, -1), (cust, cls, p, b), "absolute" if run == 1 else "held_estimate")
            del row["second"]
            totals.append(row)
        flows = []
        for (src, dst), rows in sorted(flow_pairs.items()):
            srcs = {r["source"] for r in rows}
            flow_sources[src, dst][run] = srcs
            flows.append(dict(source_range=src, destination=dst, observed_sources=len(srcs),
                              report_seconds=sorted({r["report_second"] for r in rows}),
                              switches=sorted({r["switch"] for r in rows}),
                              sources=sorted(srcs, key=ip.ip_address)))
        summary["runs"][str(run)] = dict(
            bytes=len(data), decoded_bytes=used, sha256=hashlib.sha256(data).hexdigest(),
            normalized_record_count=len(raw), normalized_tag_counts=dict(Counter(t for t, _, _ in raw)),
            bytes_by_record_kind=by_bytes, dictionary_count=len(ranges), amazon_dictionary_ids=sorted(selected),
            amazon_pair_rows=len(pairs), amazon_self_announcements=len(ann), flows=flows,
            traffic_missing_seconds={str(s): sorted(set(range(39)) - observed[s]) for s in (7, 8, 12)},
            traffic_seconds={str(s): sorted(observed[s]) for s in (7, 8, 12)},
        )
        if run == 2:
            # Supplied simulator assigns host ports in app/announcement order.
            announcements = [a for t, h, cells in raw if t == 6 and h[:2] == (12, 0)
                             for a, b in cells if a == b]
            assert len(announcements) == 7
            host_ports = {addr: 100+i for i, addr in enumerate(announcements)}
            buckets = defaultdict(list)
            seen = set()
            for t, h, cells in raw:
                if t != 18 or h[0] != 12:
                    continue
                for cust, cls, p, b in cells:
                    if not p or cust <= 30 or cls & 63 == 4:
                        continue
                    addr, prefix = ranges[cust]
                    if addr not in host_ports or (addr, cls) in seen:
                        continue
                    seen.add((addr, cls))
                    code = (cls & 63) + (8 if cls & 64 else 4 if cls & 128 else 0)
                    key = (addr << 4) + code + 1
                    port_field = host_ports[addr] + bool(cls & 64)
                    bucket = (key + port_field) & 124
                    buckets[bucket].append(dict(address=str(ip.ip_address(addr)), class_code=cls,
                                                first_report_second=h[1], inferred_port=host_ports[addr]))
            target = int(ip.ip_address("10.27.6.3"))
            bucket = ((target << 4) + 4 + host_ports[target]) & 124
            assert len(buckets[bucket]) == 3
            summary["s12_ack_collision"] = dict(target="10.27.6.3", class_code=3, bucket=bucket,
                assumption="Host ports follow startup announcement order, as in supplied simulator",
                recorded_resident_keys=buckets[bucket])
    summary["source_overlap"] = []
    for (src, dst), runs in sorted(flow_sources.items()):
        a, b = runs.get(1, set()), runs.get(2, set())
        summary["source_overlap"].append(dict(source_range=src, destination=dst,
            run1=len(a), run2=len(b), intersection=len(a & b), union=len(a | b),
            run1_only=sorted(a-b, key=ip.ip_address), run2_only=sorted(b-a, key=ip.ip_address)))

    # Run1: a conditional two-size mixture, not recovered source identity.
    mixture = []
    for sec in range(39):
        p, b = series[1][7, sec, 0, 1]
        n200 = (1000*p-b) / 800
        rp, rb = series[1][8, sec, 0, 65]
        assert n200 >= 0 and n200.is_integer() and rb == 200*rp
        mixture.append(dict(second=sec, s7_unknown_numbered_tcp_packets=p,
                            s7_unknown_numbered_tcp_bytes=b,
                            conditional_200byte_packets=int(n200),
                            conditional_1000byte_packets=p-int(n200),
                            s8_unknown_received_tcp_packets=rp, s8_unknown_received_tcp_bytes=rb))
    write_csv(args.out / "run1-mixture.csv", mixture)
    for filename, rows in [("pairs.csv", all_pairs), ("traffic-held.csv", traffic),
                           ("traffic-explicit.csv", raw_traffic), ("totals.csv", totals), ("sizes.csv", sizes)]:
        write_csv(args.out / filename, rows)
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (args.out / "raw-context.json").write_text(json.dumps(raw_context, indent=2) + "\n")

    os.environ.setdefault("MPLCONFIGDIR", "/tmp/amazon-analysis-matplotlib")
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, axes = plt.subplots(2, 1, figsize=(12, 7.3), constrained_layout=True)
    colors = ["#1976b9", "#e28319", "#872a91"]
    for cust, name, color in zip((17, 22, 18), ("Shoppers 10.29.156/24 (excludes .200)",
            "Shoppers 10.34.207/24", "Prime 10.29.156.200"), colors):
        yy = [sum(series[2][7, s, cust, cls][0] for cls in (1, 129)) for s in range(39)]
        axes[0].step(range(40), yy + [yy[-1]], where="post", label=name, color=color)
    axes[0].set(title="Run2: Prime stays active while shoppers cycle off", ylabel="TCP packets/s (held estimates)")
    axes[0].legend(loc="upper right", fontsize=9)
    yy = [series[1][8, s, 0, 65][0] for s in range(39)]
    axes[1].step(range(40), yy + [yy[-1]], where="post", label="Run1: S8 unknown receive, all 200 B (Prime inference)", color="#555555")
    yy = [series[2][8, s, 59, 65][0] for s in range(39)]
    axes[1].step(range(40), yy + [yy[-1]], where="post", label="Run2: Prime peer 10.11.144.70 receive (held)", color=colors[2])
    axes[1].set(title="Prime-like traffic is continuous in both runs; run1 identity is indirect",
                ylabel="TCP packets/s", xlabel="Measurement second, intervals [s,s+1)", ylim=(0, 58))
    axes[1].legend(loc="lower right", fontsize=9)
    for ax in axes:
        ax.set_xlim(0, 39)
        ax.set_xticks(range(0, 40, 2))
        ax.grid(alpha=.2)
    fig.savefig(args.out / "amazon-traffic.png", dpi=160)
    fig.savefig(args.out / "amazon-traffic.svg")
    plt.close(fig)
    print(json.dumps({"output": str(args.out), "decoded": {k: v["decoded_bytes"] for k, v in summary["runs"].items()},
                      "flows": summary["source_overlap"]}, indent=2))


if __name__ == "__main__":
    main()
