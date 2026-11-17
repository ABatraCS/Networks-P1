#!/usr/bin/env python3
"""Plot the byte reports in a simlog: one panel per origin switch, one line
per customer prefix, Mbps between reports against time in seconds, with
drops/s per customer dashed on a right axis. Runs the bytes_report tool next
to this file (via cargo) and reads its --series and --drops output.

    ./plot_series.py run.simlog                      # shows a window
    ./plot_series.py run.simlog bytes.png            # writes a file
    ./plot_series.py run.simlog --world w.toml       # name customers from this world
    ./plot_series.py run.simlog --totals             # running MB instead of Mbps
    ./plot_series.py run.simlog --no-drops           # leave the drops off

The log does not say which world it came from, so customer names (the
world's `[[app]]` presets) come from the world file: `--world`, else the
Makefile's default world.
"""
import math
import os
import subprocess
import sys
from collections import defaultdict

import matplotlib.pyplot as plt

here = os.path.dirname(os.path.abspath(__file__))
repo = os.path.abspath(os.path.join(here, "..", "..", "..", ".."))

args = sys.argv[1:]
world = os.path.join(repo, "worlds", "practice", "a2p1-ring-020.toml")
if "--world" in args:
    i = args.index("--world")
    world = args[i + 1]
    del args[i : i + 2]
rate = "--totals" not in args
if not rate:
    args.remove("--totals")
drops = "--no-drops" not in args
if not drops:
    args.remove("--no-drops")
DROP_BIN_S = 1.0  # drops are counted per this many seconds
if len(args) not in (1, 2):
    sys.exit(__doc__)
log, out = args[0], (args[1] if len(args) == 2 else None)


def customer_names(path):
    """prefix -> 'preset (app id)', from the world's [[app]] tables. The file
    is flat `key = value` TOML, so a line parser is enough (no tomllib < 3.11)."""
    names, app = {}, {}
    try:
        lines = open(path).read().splitlines() + ["[[app]]"]
    except OSError as e:
        print(f"plot_series: no customer names: {e}", file=sys.stderr)
        return names
    for line in lines:
        line = line.split("#", 1)[0].strip()
        if line.startswith("["):
            if "prefix" in app:
                who = app.get("preset") or f"acks of app"
                names[app["prefix"]] = f"{who} ({app.get('id', '?')})"
            app = {} if line == "[[app]]" else {"_skip": True}
        elif "=" in line and "_skip" not in app:
            k, v = (x.strip() for x in line.split("=", 1))
            app[k] = v.strip('"')
    return names


manifest = os.path.join(here, "Cargo.toml")


def tool(flag):
    return subprocess.run(
        ["cargo", "run", "-q", "--manifest-path", manifest, "--release", "--", log, flag],
        check=True, capture_output=True, text=True,
    ).stdout


text = tool("--series")

# (switch, prefix) -> {bin index: drops}, from the log's own drop frames.
dropped = defaultdict(lambda: defaultdict(int))
if drops:
    for line in tool("--drops").splitlines():
        parts = line.split()
        if len(parts) != 4 or parts[0] == "time_ms":
            continue
        t_ms, switch, prefix, _reason = parts
        dropped[(int(switch), prefix)][int(float(t_ms) / 1e3 / DROP_BIN_S)] += 1

# (origin, prefix) -> [(seconds, megabytes)]
series = defaultdict(list)
for line in text.splitlines():
    parts = line.split()
    if len(parts) != 4 or parts[0] == "time_ms":
        continue
    t_ms, origin, prefix, total = parts
    series[(int(origin), prefix)].append((float(t_ms) / 1e3, int(total) / 1e6))

if not series:
    sys.exit(f"plot_series: no byte reports in {log}")

origins = sorted({o for o, _ in series})
prefixes = sorted({p for _, p in series} | {p for _, p in dropped}, key=lambda p: tuple(map(int, p.split("/")[0].split("."))))
names = customer_names(world)
label = {p: f"{names[p]}  {p}" if p in names else p for p in prefixes}
colors = ["#2a78d6", "#eb6834", "#1baf7a", "#eda100", "#e87ba4", "#008300", "#4a3aa7", "#e34948"]
color = {p: colors[i % len(colors)] for i, p in enumerate(prefixes)}

max_drops_per_s = max((n / DROP_BIN_S for bins in dropped.values() for n in bins.values()), default=1)
cols = min(len(origins), 4)
rows = math.ceil(len(origins) / cols)
fig, axes = plt.subplots(rows, cols, figsize=(4 * cols, 2.8 * rows), sharex=True, sharey=True, squeeze=False)
for ax, origin in zip(axes.flat, origins):
    for p in prefixes:
        pts = sorted(series.get((origin, p), []))
        if pts and rate:
            # Mbps over each interval between consecutive reports. A total is
            # re-flooded only when it changes, so a quiet customer's last
            # interval simply never closes; the step holds the last rate.
            xs = [t for t, _ in pts[:-1]]
            ys = [(b - a) * 8 / (t1 - t0) for (t0, a), (t1, b) in zip(pts, pts[1:])]
            if xs:
                ax.step(xs + [pts[-1][0]], ys + [ys[-1]], where="post", color=color[p], lw=1.5, label=p)
        elif pts:
            # Totals only move when a report says so, so a step is the honest shape.
            ax.step([t for t, _ in pts], [mb for _, mb in pts], where="post", color=color[p], lw=1.5, label=p)
    ax.set_title(f"switch {origin}", fontsize=10)
    ax.grid(True, lw=0.5, alpha=0.4)
    if drops and any((origin, p) in dropped for p in prefixes):
        # Right axis, as asked: drops/s in the customer's colour, dashed.
        right = ax.twinx()
        for p in prefixes:
            bins = dropped.get((origin, p))
            if bins:
                xs = [b * DROP_BIN_S for b in range(max(bins) + 1)]
                ys = [bins.get(b, 0) / DROP_BIN_S for b in range(max(bins) + 1)]
                right.step(xs + [xs[-1] + DROP_BIN_S], ys + [ys[-1]], where="post", color=color[p], lw=1, ls="--")
        right.set_ylim(0, max_drops_per_s * 1.1)
        right.set_ylabel("drops/s (dashed)", fontsize=8)
        right.tick_params(labelsize=8)
for ax in axes.flat[len(origins):]:
    ax.axis("off")
for ax in axes[-1]:
    ax.set_xlabel("time (s)")
for row in axes:
    row[0].set_ylabel("Mbps" if rate else "MB")
fig.legend(handles=[plt.Line2D([], [], color=color[p], lw=2, label=label[p]) for p in prefixes],
           loc="lower center", ncol=min(len(prefixes), 3), fontsize=9, frameon=False)
what = "rate per customer (between reports)" if rate else "bytes counted per customer"
fig.suptitle(f"{what}, by switch  ({os.path.basename(world)})", fontsize=11)
fig.tight_layout(rect=(0, 0.06, 1, 0.97))

if out:
    fig.savefig(out, dpi=120)
    print(f"wrote {out}")
else:
    plt.show()
