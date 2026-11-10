#!/usr/bin/env python3
"""Compare archived UDP endpoint rates with raw inter-switch port byte rates."""
import collections
import csv
import hashlib
import ipaddress
import itertools
import json
import os
from pathlib import Path
import runpy
import statistics

ROOT = Path(__file__).resolve().parents[4]
OUT = Path(__file__).resolve().parent
D = runpy.run_path(str(ROOT / "scripts/stress-check.py"))
labels = sorted(
    [(ipaddress.ip_network(a), n) for a, n in
     (line.split(maxsplit=1) for line in
      (ROOT / "runs/submit/run2/customers.txt").read_text().splitlines())],
    key=lambda x: -x[0].prefixlen,
)


def label(addr):
    return next((n for net, n in labels if ipaddress.ip_address(addr) in net), "unknown")


def reconstruct_s7(raw, names):
    # This assumes the archived simulator's startup scheduling / host-port order.
    order = [label(a) for t, h, cells in raw if t == 6 and h[0] == 7
             for a, b in cells if a == b]
    keys = {(names[c][0], cl) for t, h, cells in raw if t == 18 and h[0] == 7
            for c, cl, p, b in cells if c > 30 and (cl & 63) != 4 and p > 0}
    layouts = []
    for vault, mapper in itertools.permutations(range(12), 2):
        remaining = iter(order)
        apps = ["Vault's peer" if i == vault else "Mapper's target" if i == mapper
                else next(remaining) for i in range(12)]
        # Duplicate shopper labels are not used by the fallback-key constraints.
        ports = {a: 100 + i for i, a in enumerate(apps)}
        buckets = collections.defaultdict(set)
        for a, cl in keys:
            rx = bool(cl & 64)
            code = (cl & 63) + (8 if rx else 4 if cl & 128 else 0)
            key = 16 * a + code + 1
            buckets[(key + ports[label(a)] + int(rx)) & 124].add(key)
        if max(map(len, buckets.values())) <= 3:
            layouts.append({str(100 + i): a for i, a in enumerate(apps)})
    return dict(resolved_fallback_keys=len(keys), compatible_layouts=layouts)


summary, port_rows, udp_rows, series = {}, [], [], {}
for run in (1, 2):
    data = (ROOT / f"runs/submit/run{run}/team.log").read_bytes()
    raw, used, tags = D["decode"](data)
    assert used == len(data), (run, used, len(data))
    names = {i + 1: (a, p) for t, h, cells in raw if t == 3
             for i, (a, p) in enumerate(cells)}
    udp = collections.defaultdict(lambda: [0] * 39)
    udp_bytes = collections.defaultdict(lambda: [0] * 39)
    links, neighbours, routes = collections.defaultdict(dict), {}, []
    coverage = collections.defaultdict(set)
    explicit = {(h[0], h[1], c, cl) for t, h, cells in raw if t in (4, 18)
                for c, cl, p, b in cells}
    for t, h, cells in D["filled"](raw):
        if t in (4, 18):
            coverage[h[0]].add(h[1])
            for c, cl, p, b in cells:
                if cl & 63 != 2:
                    continue
                key = (h[0], c, bool(cl & 64))
                udp[key][h[1]] += p
                udp_bytes[key][h[1]] += b
                a, prefix = names.get(c, (0, 0))
                udp_rows.append(dict(run=run, switch=h[0], second=h[1], customer=c,
                    endpoint=f"{ipaddress.ip_address(a)}/{prefix}" if c else "unknown",
                    direction="host_egress_offered" if cl & 64 else "host_ingress",
                    class_code=cl, packets=p, bytes=b,
                    evidence="explicit" if (h[0], h[1], c, cl) in explicit else "held"))
        elif t == 9:
            for port, b in cells:
                links[h[0], port][h[1]] = b
        elif t == 12:
            for port, neighbour, *_ in cells:
                neighbours[h[0], port] = neighbour
        elif t == 10 and h[0] in (2, 7):
            for c, direction, mask in cells:
                if c in (15, 26, 28):
                    routes.append(dict(switch=h[0], second=h[1], customer=c,
                                       direction=direction, mask=mask))
    rows = []
    for (switch, port), seconds in sorted(links.items()):
        for sec, b in sorted(seconds.items()):
            port_rows.append(dict(run=run, switch=switch, port=port,
                                 neighbour=neighbours.get((switch, port)), second=sec,
                                 ingress_bytes_all_protocols=b))
        if not set(range(10, 35)) <= seconds.keys():
            continue
        before = statistics.mean(seconds[i] for i in range(10, 15))
        during = statistics.mean(seconds[i] for i in range(15, 30))
        after = statistics.mean(seconds[i] for i in range(30, 35))
        rows.append(dict(switch=switch, port=port, neighbour=neighbours.get((switch, port)),
                         before_Bps=before, during_Bps=during, after_Bps=after,
                         excess_Bps=during - (before + after) / 2))
    # Run1 receiver attribution is sender-oriented; c0 remains unresolved there.
    receive = udp[7, 0, True]
    receive_bytes = udp_bytes[7, 0, True]
    s7raw = [links[7, 0][i] for i in range(39)]
    residual = [b - u for b, u in zip(s7raw, receive_bytes)]
    entry = dict(decoded=used, sha256=hashlib.sha256(data).hexdigest(),
                 raw_record_bytes=tags, coverage={str(s): sorted(v) for s, v in coverage.items()},
                 s7_ports=[r for r in rows if r["switch"] == 7],
                 all_ports_ranked_by_excess=sorted(rows, key=lambda r: -r["excess_Bps"]),
                 unknown_s7_udp_packets=receive, unknown_s7_udp_total=sum(receive),
                 s7_p0_residual_Bps=residual,
                 s7_p0_residual_range=[min(residual), max(residual)])
    if run == 2:
        entry.update(home_udp_packets=udp[2, 28, False],
                     home_udp_total=sum(udp[2, 28, False]),
                     routes=routes, s7_mapping=reconstruct_s7(raw, names))
    summary[run] = entry
    series[run] = (links, udp, residual)

for filename, rows in (("port-bytes.csv", port_rows), ("udp-endpoints.csv", udp_rows)):
    with (OUT / filename).open("w") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
(OUT / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")

os.environ.setdefault("MPLCONFIGDIR", "/tmp/networks-udp-port-matplotlib")
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

fig, axes = plt.subplots(3, 1, figsize=(11, 10), sharex=True, constrained_layout=True)
links, udp, residual = series[2]
for port, neighbour in ((0, 2), (1, 6), (2, 8), (3, 12)):
    axes[0].stairs([links[7, port][i] / 1000 for i in range(39)], range(40),
                   label=f"S7 p{port} from S{neighbour}", linewidth=1.8)
axes[0].set(title="Raw bytes arriving on each S7 inter-switch port (all protocols)", ylabel="kB/s")
axes[0].legend(ncol=2, loc="upper right")
axes[1].stairs(udp[2, 28, False], range(40), label="Home users sent", linewidth=3, color="#186fa5")
axes[1].stairs(udp[7, 0, True], range(40), label="S7 unknown destination offered", linewidth=1.5,
               color="#d67c1c", linestyle="--")
axes[1].set(title="UDP endpoint counters: matching 64-byte burst (explicit + held)", ylabel="packets/s")
axes[1].legend(loc="upper right")
axes[2].stairs([x / 1000 for x in residual], range(40), color="#187d52", linewidth=1.8)
axes[2].set(title="S7 p0 bytes minus unknown-destination UDP bytes", ylabel="remaining kB/s",
            xlabel="Reported second", ylim=(0, 160))
for ax in axes:
    ax.axvspan(15, 30, color="#edc46c", alpha=.17, zorder=-1)
    ax.grid(axis="y", alpha=.2)
    ax.set_xlim(0, 39)
fig.suptitle("Truth run 2: UDP burst matches S2 → S7 → Fastly attachment p101\n"
             "Host-port assignment comes from ROUTES + port reconstruction, not a host-port rate counter",
             fontsize=13)
fig.savefig(OUT / "udp-port-match.png", dpi=160)
fig.savefig(OUT / "udp-port-match.svg")
for run, entry in summary.items():
    print("Run", run, "S7 ports:", json.dumps(entry["s7_ports"]))
    print("Unknown UDP total:", entry["unknown_s7_udp_total"],
          "remaining p0 bytes/s range:", entry["s7_p0_residual_range"])
