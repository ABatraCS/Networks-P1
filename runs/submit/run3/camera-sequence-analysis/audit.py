"""Camera totals/repeats in matched 4 s intervals, and observed 100 ms bursts.
Usage: python3 audit.py --decoder-root /path/to/compatible/checkout
"""
import argparse
import csv
import importlib.util
import ipaddress
from pathlib import Path
import sys

p = argparse.ArgumentParser()
p.add_argument('--decoder-root', type=Path, required=True)
a = p.parse_args()
root = a.decoder_root.resolve()
sys.path.insert(0, str(root / 'scripts'))
spec = importlib.util.spec_from_file_location('camera_decoder', root / 'scripts/run3-validation.py')
dec = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dec)
out = Path(__file__).resolve().parent
raw = (out.parent / 'team.log').read_bytes()
records, used, _ = dec.decode_records(raw)
assert used == len(raw)
rows = dec.normalize_records(records)
chunks = []
bursts = []
for name, port, ip in [('Cam-A', 103, '10.31.27.44'), ('Cam-B', 101, '10.19.251.119')]:
    totals = {}
    repeat = {0: (0, 0)}
    for r in rows:
        if r['switch'] != 6 or r.get('port') != port:
            continue
        if r['kind'] == 'basic' and r['direction'] == 'ingress':
            # The only non-data packet is the zero-byte announcement.
            assert r['bytes'] % 1000 == 0
            totals[round(r['cutoff_ns'] / 1e9)] = r['bytes'] // 1000
        if r['kind'] == 'repeat_cumulative':
            repeat[round(r['cutoff_ns'] / 1e9)] = (r['equal'], r['below'])
    for end in range(4, 37, 4):
        start = end - 4
        n = totals[end] - totals[start]
        equal = repeat[end][0] - repeat[start][0]
        below = repeat[end][1] - repeat[start][1]
        chunks.append(dict(camera=name, start_s=start, end_s=end, data_attempts=n,
                           equal_highest=equal, below_highest=below,
                           remaining_attempts=n-equal-below,
                           repeat_percent=round(100*(equal+below)/n, 2)))
    ipn = int(ipaddress.ip_address(ip))
    cells = {}
    for r in rows:
        if (r['kind'] == 'camera' and r['switch'] == 6 and r['src'] == ipn
                and r['observation'] == 'source_ip_emission' and r['valid']):
            value = dec.count_range(r['code'])
            assert r['tick'] not in cells or cells[r['tick']] == value
            cells[r['tick']] = value
    assert set(cells) == set(range(150, 250))
    groups = []
    for tick, value in sorted(cells.items()):
        if value[1] == 0:
            continue
        if not groups or tick != groups[-1][-1] + 1:
            groups.append([])
        groups[-1].append(tick)
    for g in groups:
        bursts.append(dict(camera=name, start_s=g[0]/10, end_s=(g[-1]+1)/10,
                           enclosing_bins_ms=len(g)*100,
                           packets_lo=sum(cells[t][0] for t in g),
                           packets_hi=sum(cells[t][1] for t in g)))
for filename, data in [('chunks.csv', chunks), ('bursts.csv', bursts)]:
    with (out / filename).open('w') as f:
        w = csv.DictWriter(f, fieldnames=list(data[0]))
        w.writeheader()
        w.writerows(data)
print(f'Full decode: {used} bytes; {len(chunks)} chunk rows; {len(bursts)} burst rows.')
