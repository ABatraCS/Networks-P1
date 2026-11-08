"""Per switch app/interface port: customers seen there, final cumulative traffic, ACKs, sequence repeats and arrival TTL."""
import json
import sys
from collections import defaultdict
from pathlib import Path

from run3_load import ip_text, owner

rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]


def latest(kind, key_fields, filter_fn=lambda row: True):
    """Keep the row with the latest cutoff per key; cumulative readings replace, never add."""
    best = {}
    for row in rows:
        if row["kind"] != kind or not filter_fn(row):
            continue
        key = tuple(row[field] for field in key_fields)
        if key not in best or row["cutoff_ns"] > best[key]["cutoff_ns"]:
            best[key] = row
    return best


owners_at = defaultdict(set)
for row in rows:
    if row["kind"] == "source_port":
        owners_at[(row["switch"], row["port"])].add(owner(row["src"]))

basic_in = latest("basic", ["switch", "port"], lambda row: row["direction"] == "ingress")
basic_out = latest("basic", ["switch", "port"], lambda row: row["direction"] == "egress")
ack_in = latest("acks", ["switch", "port"], lambda row: row["direction"] == "ingress")
ack_out = latest("acks", ["switch", "port"], lambda row: row["direction"] == "egress")
repeats = latest("repeat_cumulative", ["switch", "port"])
ttl = latest("ttl", ["switch", "port"])

keys = sorted(set(basic_in) | set(repeats) | set(ttl) | set(ack_in))
print(f"{'sw':>3} {'port':>4} {'cut s':>5} {'in pkts':>8} {'in B/p':>6} {'in ack':>7} {'out pkts':>8} {'out B/p':>7} {'out ack':>7} "
      f"{'eq-seq':>7} {'below':>6} {'ttl>64':>7} {'ttl>66':>7}  customers")
for key in keys:
    bi, bo, ai, ao, rp, tt = (table.get(key) for table in (basic_in, basic_out, ack_in, ack_out, repeats, ttl))
    def per(row):
        return f"{row['bytes'] / row['packets']:.0f}" if row and row["packets"] else "-"
    cut = max((row["cutoff_ns"] for row in (bi, rp, tt) if row), default=0) / 1e9
    print(f"{key[0]:>3} {key[1]:>4} {cut:5.1f} {bi['packets'] if bi else '-':>8} {per(bi):>6} {ai['packets'] if ai else '-':>7} "
          f"{bo['packets'] if bo else '-':>8} {per(bo):>7} {ao['packets'] if ao else '-':>7} "
          f"{rp['equal'] if rp else '-':>7} {rp['below'] if rp else '-':>6} {tt['gt64'] if tt else '-':>7} {tt['gt66'] if tt else '-':>7}  "
          f"{', '.join(sorted(owners_at.get(key, [])))}")
