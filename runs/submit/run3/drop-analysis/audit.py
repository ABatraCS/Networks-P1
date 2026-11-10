"""Audit raw run3 refusals, endpoint totals and sequence observations.

Pass a checkout containing the matching run3 decoder, e.g. commit 5670e37.
The older decoder in the main working tree does not support this log's tag 57.
"""
import argparse
import hashlib
import importlib.util
import ipaddress
import json
import sys
from collections import defaultdict
from pathlib import Path

p = argparse.ArgumentParser()
p.add_argument('--decoder-root', type=Path, required=True)
args = p.parse_args()
run = Path(__file__).resolve().parents[1]
decoder_path = args.decoder_root / 'scripts/run3-validation.py'
sys.path.insert(0, str(decoder_path.parent))
spec = importlib.util.spec_from_file_location('drop_audit_decoder', decoder_path)
decoder = importlib.util.module_from_spec(spec)
spec.loader.exec_module(decoder)
raw = (run / 'team.log').read_bytes()
records, used, _ = decoder.decode_records(raw)
assert used == len(raw), (used, len(raw))
rows = decoder.normalize_records(records)
networks = []
for line in (run / 'customers.txt').read_text().splitlines():
    prefix, name = line.split(None, 1)
    networks.append((ipaddress.ip_network(prefix), name))
networks.sort(key=lambda item: -item[0].prefixlen)

def owner(ip):
    return next((name for net, name in networks if ipaddress.ip_address(ip) in net), '?')

coverage = defaultdict(set)
drops = defaultdict(list)
for tag, head, cells in records:
    if tag == 8:
        sw, second, _ = head
        coverage[sw].add(second)
        for port, customer, report in cells:
            if customer or report:
                drops[sw, port].append(dict(second=second, customer=customer, report=report))

names = defaultdict(set)
latest = {}
for row in rows:
    kind = row['kind']
    if kind == 'source_port':
        names[row['switch'], row['port']].add(owner(row['src']))
    if kind not in ('basic', 'acks', 'repeat_cumulative'):
        continue
    # Align sequence observations with the final endpoint counters (~36 s).
    if row['cutoff_ns'] > 36_100_000_000:
        continue
    key = (kind, row['switch'], row['port'], row.get('direction', ''))
    if key not in latest or row['cutoff_ns'] > latest[key]['cutoff_ns']:
        latest[key] = row

endpoints = []
for (sw, port), owners in sorted(names.items()):
    item = dict(switch=sw, port=port, names=sorted(owners))
    for kind in ('basic', 'acks'):
        for direction in ('ingress', 'egress'):
            item[kind + '_' + direction] = latest.get((kind, sw, port, direction))
    item['sequence'] = latest.get(('repeat_cumulative', sw, port, ''))
    endpoints.append(item)

out = dict(
    log_bytes=len(raw), decoded_bytes=used, records=len(records),
    log_sha256=hashlib.sha256(raw).hexdigest(),
    decoder_path=str(decoder_path),
    decoder_sha256=hashlib.sha256(decoder_path.read_bytes()).hexdigest(),
    drop_coverage={sw: dict(seconds=sorted(secs), missing=list(sorted(set(range(39))-secs)))
                   for sw, secs in sorted(coverage.items())},
    nonzero_drop_ports=[dict(switch=sw, port=port,
        customer=sum(r['customer'] for r in samples),
        report=sum(r['report'] for r in samples),
        customer_before_36=sum(r['customer'] for r in samples if r['second'] < 36),
        nonzero_seconds=len(samples), samples=samples)
        for (sw, port), samples in sorted(drops.items())],
    endpoints=endpoints,
)
print(json.dumps(out, indent=2))
