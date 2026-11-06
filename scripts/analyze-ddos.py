#!/usr/bin/env python3
"""Recheck archived evidence for the UDP fan-in hypothesis; no new truth run."""
import hashlib
import ipaddress
import json
import runpy
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'runs/ddos-validation'
D = runpy.run_path(str(ROOT / 'scripts/stress-check.py'))

def main():
    result = {}
    for run in (1, 2):
        folder = ROOT / f'runs/submit/run{run}'
        data = (folder / 'team.log').read_bytes()
        records, used, _ = D['decode'](data)
        assert used == len(data)
        names = [(ipaddress.ip_network(p), n) for p, n in
                 (line.split(maxsplit=1) for line in (folder / 'customers.txt').read_text().splitlines())]
        home = next(net for net, name in names if name == 'Home users')
        fastly = next(net for net, name in names if name == 'Fastly')
        dictionary = {i + 1: (ipaddress.IPv4Address(a), prefix)
                      for t, _, cells in records if t == 3 for i, (a, prefix) in enumerate(cells)}
        home_ids = {i for i, (a, _) in dictionary.items() if a in home}
        series = defaultdict(lambda: [0] * 39)
        coverage = defaultdict(set)
        for t, h, cells in D['filled'](records):
            if t not in (4, 18):
                continue
            coverage[h[0]].add(h[1])
            for c, cls, p, b in cells:
                if cls & 63 != 2:
                    continue
                if h[0] == 2 and not cls & 64:
                    series['s2_all_udp_packets'][h[1]] += p
                    if c in home_ids:
                        series['s2_home_udp_packets'][h[1]] += p
                        series['s2_home_udp_bytes'][h[1]] += b
                if h[0] == 7 and cls & 64 and c == 0:
                    series['s7_unknown_udp_packets'][h[1]] += p
        pairs = [dict(switch=h[0], second=h[1], src=str(ipaddress.IPv4Address(a)),
                      dst=str(ipaddress.IPv4Address(b)))
                 for t, h, cells in records if t == 6 for a, b in cells
                 if a != b and ipaddress.IPv4Address(a) in home]
        routes = [dict(switch=h[0], second=h[1], customer=c, direction=direction, mask=mask)
                  for t, h, cells in records if t == 10 and h[0] in (2, 7)
                  for c, direction, mask in cells if c in home_ids]
        result[f'run{run}'] = dict(sha256=hashlib.sha256(data).hexdigest(), bytes=len(data), decoded=used,
                                  home_range=str(home), fastly_range=str(fastly),
                                  home_counter_ids=sorted(home_ids),
                                  coverage={str(s): sorted(coverage[s]) for s in (2, 7)},
                                  series=dict(series), sampled_home_pairs=pairs, source_routes=routes)
    result['limits'] = [
        'Held endpoint totals are estimates; sampled pairs contain no protocol or per-source rate.',
        'Run1 lacks named Home-users counters. Aggregate S2/S7 behavior is corroboration only.',
        'Routes identify physical forwarding. Existing port reconstruction associates S7 port 101 with Fastly.',
        'The truth logs do not establish eight active UDP sources per second, concentration on one exact IP, or source dominance.',
        'These archives are incompatible with the new exact-pair logger format; no new detector pass on truth is claimed.',
    ]
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / 'EVIDENCE.json').write_text(json.dumps(result, indent=2) + '\n')
    for run in ('run1', 'run2'):
        r = result[run]
        print(run, 'decoded', r['decoded'], 'home IDs', r['home_counter_ids'],
              'S2 UDP at seconds 10/20/35', [r['series']['s2_all_udp_packets'][i] for i in (10, 20, 35)])

if __name__ == '__main__':
    main()
