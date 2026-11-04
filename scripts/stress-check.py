#!/usr/bin/env python3
"""Check a long, loaded truth run of our_logger for anything that overflowed.

    scripts/stress-check.py --team runs/stress.team --dump runs/stress.dump \
        --out runs/stress.out [--cap 65536] [--run-ms 50000] [--expect-gap 5:30-34]

Reads the team log (the record format in examples/our_logger/src/lib.rs),
the simulator's trace as `simlog_dump` prints it, and the simulator's own
stdout and stderr. Checks:

- the log against its cap, and every write the cap refused;
- every switch's program still running (a timer whose input passes 4096 B
  stops the switch, on stderr), and how near the counters a timer carries
  came to the widths the timer-size test assumes, and how many slots the
  busiest switch used against the number it assumes;
- every counter field that saturates in the log format (TRAFFIC pkts u16 and
  bytes u24, LINKS bytes u24, DROPS u32, LATENCY count u8 and delays u16
  in 10 us);
- reports and punts lost: export and event budgets, reports refused at a
  port (DROPS `report`), and seconds whose TRAFFIC never arrived (but for
  those a plant cuts a switch off for, given as `--expect-gap`);
- the last second each record kind covers, against the run's length.

Exit 0 when nothing overflowed, 1 when something did.
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from collections import Counter, defaultdict
from pathlib import Path

NAMES = {33: "burst_candidates", 34: "drop_candidates", 35: "bursts", 36: "drop_bursts", 30: "address_traffic", 31: "address_map", 32: "local_traffic", 1: "silent", 2: "heard", 3: "customers", 4: "traffic", 5: "latency", 6: "pairs",
         7: "capacity", 8: "drops", 9: "links", 10: "routes", 11: "min_ttl", 12: "latency",
         13: "traffic", 14: "links", 15: "min_ttl", 16: "port_traffic", 17: "hosts", 18: "customer_delta", 19: "silent", 20: "heard", 21: "low_ttl", 22: "low_ttl_hosts", 23: "size_quintiles", 24: "size_quintiles", 25: "size_quartiles_log",
         26: "latency"}
# Written deltas: LATENCY_DELTA (26) as the rows that moved since the last
# LATENCY (12) read for the switch, read back as a 12.
LATENCY_DELTA, LATENCY_SHORT = 26, 12
FLAG_NEIGHBOUR, FLAG_COUNT, FLAG_FLAT, FLAG_DELAYS = 1, 2, 4, 8
# The short tags, read back as the old ones: their 3-byte byte counts are
# unpacked as a u16 and a u8 and joined. PORT_TRAFFIC is laid out as short
# TRAFFIC, `cust` a host port; it keeps its tag.
SHORT = {18: (18, lambda c: (c[0], c[1], c[2], c[3] | c[4] << 16)),
         13: (4, lambda c: (c[0], c[1], c[2], c[3] | c[4] << 16)),
         16: (16, lambda c: (c[0], c[1], c[2], c[3] | c[4] << 16)),
         14: (9, lambda c: (c[0], c[1] | c[2] << 16)),
         15: (11, lambda c: c)}
# Per tag: the head after the tag (struct format), whether it ends in a count
# of cells, and each cell's format.
HEAD = {33: ("<6B", "<9BQ"), 34: ("<6B", "<BH11BQ"), 35: ("<6B", "<9B"), 36: ("<6B", "<BH11B"), 30: ("<BHB", "<IBBHHB"), 31: ("<BB", "<IB"), 32: ("<BHB", "<BBHHB"), 1: ("<BBHI", None), 2: ("<BBHI", None), 3: ("<B", "<IB"), 4: ("<BHB", "<BBHI"),
        5: ("<BHB", "<HBHIII"), 6: ("<BHB", "<II"), 7: ("<BB", "<HI"), 8: ("<BHB", "<HII"),
        9: ("<BHB", "<HI"), 10: ("<BHB", "<BBB"), 11: ("<BHB", "<HB"),
        12: ("<BHB", "<BBBHHH"), 13: ("<BHB", "<BBHHB"), 14: ("<BHB", "<BHB"), 15: ("<BHB", "<BB"),
        16: ("<BHB", "<BBHHB"), 17: ("<BB", "<BI"), 18: ("<BHB", "<BBHHB"), 19: ("<BBHH", None), 20: ("<BBHH", None), 21: ("<HBHBBB", None), 22: ("<HBHBBBBB", None), 23: ("<BHHB", "<BBHHHHH"), 24: ("<BBB", "<BBHHHHH"), 25: ("<BBB", "<BBBBB")}
# Absolute customer counters, legacy host-port deltas, and customer deltas.
TRAFFIC = (4, 16, 18)
U8, U16, U24, U32 = 0xFF, 0xFFFF, 0xFF_FFFF, 0xFFFF_FFFF
# The widths lib.rs's timer-size test assumes for a counter on the wire.
PKTS_BOUND, BYTES_BOUND = 1 << 21, 1 << 28
# Sparse active-slot envelope used by the timer-size regression test.
# Actual array lengths depend on the startup customer contract.
HOT_TRAFFIC, HOT_ROUTE = 64, 64


def read_delta(log: bytes, i: int, last: dict) -> tuple[tuple, list, int] | None:
    """The head and cells of the short record the delta at log[i] stands
    for, and where it ends; None if it is cut short, or names a switch or
    row nothing read before holds."""
    try:
        switch, time, n = struct.unpack_from("<BHB", log, i + 1)
        rows, j = [list(c) for c in last[switch]], i + 5
        for _ in range(n):
            row, j = rows[log[j]], j + 1
            flags, j = log[j], j + 1
            if flags & ~(FLAG_NEIGHBOUR | FLAG_COUNT | FLAG_FLAT | FLAG_DELAYS):
                return None
            if flags & FLAG_NEIGHBOUR:
                row[1], j = log[j], j + 1
            if flags & FLAG_COUNT:
                row[2], j = log[j], j + 1
            if flags & FLAG_FLAT:
                row[3:], j = struct.unpack_from("<H", log, j) * 3, j + 2
            if flags & FLAG_DELAYS:
                row[3:], j = struct.unpack_from("<HHH", log, j), j + 6
    except (IndexError, KeyError, struct.error):
        return None
    return (switch, time, len(rows)), [tuple(r) for r in rows], j


def decode(log: bytes) -> tuple[list, int, Counter]:
    """Every record as (tag, head, cells), a short tag read as its old one;
    the bytes they cover; and the bytes of each kind."""
    out, i, by_bytes, last = [], 0, Counter(), {}
    while i < len(log):
        tag = log[i]
        if tag == LATENCY_DELTA:
            read = read_delta(log, i, last)
            if read is None:
                break
            head, cells, j = read
            by_bytes[NAMES[tag]] += j - i
            tag = LATENCY_SHORT
        elif tag not in HEAD:
            break
        else:
            head_fmt, cell_fmt = HEAD[tag]
            size = struct.calcsize(head_fmt)
            if i + 1 + size > len(log):
                break
            head = struct.unpack_from(head_fmt, log, i + 1)
            j, cells = i + 1 + size, []
            if cell_fmt:
                cs = struct.calcsize(cell_fmt)
                if j + head[-1] * cs > len(log):
                    break
                cells = [struct.unpack_from(cell_fmt, log, j + k * cs) for k in range(head[-1])]
                j += head[-1] * cs
            if tag == 25 and head[1] > 7:
                break
            if tag == 24:
                switch, window, count = head
                if window > 7:
                    break
                head = (switch, window * 5, 39 if window == 7 else (window + 1) * 5, count)
                tag = 23
            by_bytes[NAMES[tag]] += j - i
        if tag == LATENCY_SHORT:
            last[head[0]] = cells
        if tag in SHORT:
            tag, widen = SHORT[tag]
            cells = [widen(c) for c in cells]
        tag = {19: 1, 20: 2}.get(tag, tag)
        out.append((tag, head, cells))
        i = j
    if any(t in (30, 31, 32) for t, _, _ in out):
        ranges = list(next((c for t, _, c in out if t == 3), []))
        for t, h, cells in out:
            if t == 31:
                start = h[0] - 1
                if start != len(ranges):
                    raise ValueError("missing or conflicting address dictionary entries")
                ranges.extend(cells)
        converted = []
        for t, h, cells in out:
            if t == 31:
                continue
            if t == 32:
                t, cells = 18, [(c, k, p, lo | hi << 16) for c, k, p, lo, hi in cells]
            elif t == 30:
                values = []
                for addr, prefix, cls, pkts, lo, hi in cells:
                    if prefix == 255:
                        customer = 0
                    else:
                        key = (addr, prefix)
                        if key not in ranges:
                            ranges.append(key)
                        customer = ranges.index(key) + 1
                    values.append((customer, cls, pkts, lo | hi << 16))
                t, cells = 18, values
            converted.append((t, h, cells))
        out = [(t, h, list(ranges) if t == 3 else c) for t, h, c in converted]
    return out, i, by_bytes


def filled(records: list) -> list:
    """Customer/legacy port deltas expanded chronologically, as held.rs."""
    sent = defaultdict(set)
    for tag, head, cells in records:
        if tag in (16, 18):
            sent[(head[0], head[1])].update((c[0], c[1]) for c in cells)
    held, begun, out = defaultdict(dict), set(), list(records)
    order = sorted((i for i, (tag, _, _) in enumerate(records) if tag in (16, 18)),
                   key=lambda i: (records[i][1][0], records[i][1][1]))
    for i in order:
        tag, head, cells = records[i]
        switch, sec = head[0], head[1]
        first = (switch, sec) not in begun
        begun.add((switch, sec))
        if first and sec % 10 == 0:
            held[switch].clear()
        carried = [c for key, c in held[switch].items() if key not in sent[(switch, sec)]] if first else []
        for c in cells:
            if c[1] != 4:
                if c[2] == 0:
                    held[switch].pop((c[0], c[1]), None)
                else:
                    held[switch][(c[0], c[1])] = c
        out[i] = (tag, head, [c for c in cells if c[2] > 0] + carried)
    return out


def expected_gap(arg: str) -> tuple[int, set[int]]:
    """`S:FROM-TO` as (switch, the seconds FROM to TO)."""
    m = re.fullmatch(r"(\d+):(\d+)-(\d+)", arg)
    if not m or int(m[2]) > int(m[3]):
        raise argparse.ArgumentTypeError(f"{arg!r} is not SWITCH:FROM-TO, e.g. 5:30-34")
    return int(m[1]), set(range(int(m[2]), int(m[3]) + 1))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--team", type=Path, required=True, help="the run's team log")
    ap.add_argument("--dump", type=Path, required=True, help="simlog_dump of the run's trace")
    ap.add_argument("--out", type=Path, required=True, help="the simulator's stdout and stderr")
    ap.add_argument("--cap", type=int, default=65536, help="the team log cap, B (default 65536, a truth run)")
    ap.add_argument("--run-ms", type=int, default=50000, help="the run's duration_ms")
    ap.add_argument("--expect-gap", type=expected_gap, action="append", default=[], metavar="S:FROM-TO",
                    help="seconds a plant cuts switch S off for, whose TRAFFIC can't arrive (repeatable)")
    args = ap.parse_args()
    log, dump, out = args.team.read_bytes(), args.dump.read_text(), args.out.read_text()
    records, used, by_bytes = decode(log)
    records = filled(records)
    fail = []

    def check(ok: bool, line: str) -> None:
        print(f"  {'ok  ' if ok else 'FAIL'}  {line}")
        if not ok:
            fail.append(line)

    # The log against its cap.
    full = [int(m.group(1)) for m in re.finditer(r"^\s*(\d+) ns\s+S\d+\s+log write.*LOST \(log full\)", dump, re.M)]
    kinds = Counter(NAMES[t] for t, _, _ in records)
    print(f"log: {len(log)} of {args.cap} B ({100 * len(log) / args.cap:.1f}%), {args.cap - len(log)} B spare, "
          f"{len(records)} records")
    print("  by kind: " + ", ".join(f"{k} ({by_bytes[k]} B)" for k, _ in by_bytes.most_common()))
    check(used == len(log), f"every byte decodes ({used} of {len(log)})")
    check(not full, f"writes lost to the cap: {len(full)}"
          + (f", the first at {full[0] / 1e9:.2f} s" if full else ""))

    # Programs still running, and the timer input.
    died = re.findall(r"program failed: switch (\d+) stopped at t=(\d+) ms in (\w+)", out)
    check(not died, "switch programs stopped: "
          + (", ".join(f"S{s} at {t} ms in {f}" for s, t, f in died) if died else "none"))
    check("did not fit" not in out, "an event over the 4096 B input buffer: "
          + ("yes" if "did not fit" in out else "none"))
    # The counters a timer carries, rebuilt from TRAFFIC and LINKS: the run's
    # total per slot. The test that sizes the timer assumes pkts < 2^21 and
    # bytes < 2^28; past that a slot takes one byte more on the wire.
    pkts, bytes_, new, link, host_in = (defaultdict(int) for _ in range(5))
    for t, (switch, *_), cells in records:
        if t in TRAFFIC:
            for cust, cls, p, b in cells:
                if cls == 4:
                    new[switch, cust] += p
                    continue
                # Copy (the egress and unnumbered bits), block, class.
                slot = (cls & 0xC0, cust, cls & 3)
                pkts[switch, slot] += p
                bytes_[switch, slot] += b
                if not cls & 0x40:
                    host_in[switch] += p
        elif t == 9:
            for port, b in cells:
                link[switch, port] += b
    top = lambda d: max(d.values(), default=0)
    check(top(pkts) < PKTS_BOUND and top(new) < PKTS_BOUND,
          f"largest packet counter {top(pkts):,} of the {PKTS_BOUND:,} the timer-size test assumes")
    check(max(top(bytes_), top(link)) < BYTES_BOUND,
          f"largest byte counter {max(top(bytes_), top(link)):,} of {BYTES_BOUND:,}")
    print(f"  info  packets in from hosts at one switch (bounds a C_TTL host slot): {top(host_in):,}")
    routes = defaultdict(set)
    for t, (switch, *_), cells in records:
        if t == 10:
            for cust, d, ports in cells:
                routes[switch] |= {(cust, d, i) for i in range(8) if ports >> i & 1}
    used_slots = Counter(s for s, _ in pkts)
    busiest = max(used_slots, key=used_slots.get, default=None)
    check(used_slots[busiest] <= HOT_TRAFFIC, f"traffic slots in use at the busiest switch (S{busiest}): "
          f"{used_slots[busiest]} of the {HOT_TRAFFIC} the timer-size test assumes")
    top_route = max(routes, key=lambda s: len(routes[s]), default=None)
    check(len(routes.get(top_route, ())) <= HOT_ROUTE, f"route slots in use at the busiest switch (S{top_route}): "
          f"{len(routes.get(top_route, ()))} of {HOT_ROUTE}")

    # Fields that saturate in the log format.
    traffic = [c for t, _, cells in records if t in TRAFFIC for c in cells]
    links = [c for t, _, cells in records if t == 9 for c in cells]
    drops = [c for t, _, cells in records if t == 8 for c in cells]
    lat = [c for t, _, cells in records if t == 12 for c in cells]
    for name, values, cap in [("TRAFFIC pkts (u16)", [c[2] for c in traffic], U16),
                              ("TRAFFIC bytes (u24)", [c[3] for c in traffic], U24),
                              ("LINKS bytes (u24)", [c[1] for c in links], U24),
                              ("DROPS customer (u32)", [c[1] for c in drops], U32),
                              ("DROPS report (u32)", [c[2] for c in drops], U32),
                              ("LATENCY count (u8)", [c[2] for c in lat], U8),
                              ("LATENCY p99 (u16, 10 us)", [c[5] for c in lat], U16)]:
        top_v = max(values, default=0)
        check(top_v < cap, f"{name}: largest {top_v:,} of {cap:,} ({100 * top_v / cap:.2f}%)")

    # Reports and punts lost.
    lost = Counter(m.group(1) for m in re.finditer(r"LOST (report over export budget|report over the size cap|event over budget)", dump))
    where = Counter(m.group(1) for m in re.finditer(r"S(\d+)\s+LOST event over budget", dump))
    check(not lost["report over export budget"] and not lost["report over the size cap"],
          f"reports over the export budget: {lost['report over export budget']}, over the size cap: "
          f"{lost['report over the size cap']}")
    print(f"  info  events lost to the 80/s budget: {lost['event over budget']}"
          + (" (" + ", ".join(f"S{s} {n}" for s, n in sorted(where.items(), key=lambda x: int(x[0]))) + ")" if where else ""))
    print(f"  info  reports refused at a port (DROPS report): {sum(c[2] for c in drops):,}; "
          f"customer packets refused: {sum(c[1] for c in drops):,}")
    seconds = defaultdict(set)
    for t, (switch, sec, _), _ in (r for r in records if r[0] in TRAFFIC):
        seconds[switch].add(sec)
    last = max((s for ss in seconds.values() for s in ss), default=0)
    switches = sorted({h[0] for t, h, _ in records if t in (*TRAFFIC, 5, 7, 9)})
    expected = defaultdict(set)
    for switch, secs in args.expect_gap:
        expected[switch] |= secs
    for switch, secs in sorted(expected.items()):
        print(f"  info  TRAFFIC S{switch} expected lost (a plant cuts it off): "
              f"{sorted(secs)}, lost {sorted(secs - seconds[switch])}")
    gaps = {s: sorted(set(range(last + 1)) - seconds[s] - expected[s]) for s in switches}
    gaps = {s: g for s, g in gaps.items() if g}
    check(not gaps, f"TRAFFIC from {len(switches)} switches, every second 0 to {last}: "
          + ("; ".join(f"S{s} lost {g}" for s, g in gaps.items()) if gaps else "all arrived"))

    # How far each kind reaches, against the run's length.
    run_s = args.run_ms // 1000
    reach = {}
    for t, head, _ in records:
        if t in (*TRAFFIC, 5, 6, 8, 9, 10, 11, 12):
            reach[NAMES[t]] = max(reach.get(NAMES[t], 0), head[1])
    print(f"last second each kind covers (the run is {run_s} s; the last full second is {run_s - 1}):")
    print("  " + ", ".join(f"{k} {v}" for k, v in sorted(reach.items())))
    ttl_ends = sorted({h[1] for t, h, _ in records if t == 11})
    print(f"  min_ttl windows end at {ttl_ends}")
    for k in ("latency", "min_ttl"):
        if reach.get(k, 0) < run_s - 5:
            print(f"  note  {k} stops at {reach.get(k, 0)} s: RUN_NS in lib.rs is 40 s")

    print("PASS: nothing overflowed" if not fail else f"FAIL: {len(fail)} check(s)")
    return 1 if fail else 0


if __name__ == "__main__":
    sys.exit(main())
