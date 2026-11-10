"""Reproduce a broad customer-traffic sweep without changing claim artifacts.

Run with --decoder-root pointing at a checkout supporting run3 tag 57.
Old per-second traffic is a held reconstruction, not an exact packet ledger.
Run3 destination counts begin when an address is learned, not at time zero.
"""
import argparse
import collections
import csv
import hashlib
import importlib.util
import ipaddress
import json
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_csv(name, rows):
    with (OUT / name).open('w') as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--decoder-root', type=Path, required=True)
    args = parser.parse_args()
    decoder_path = args.decoder_root / 'scripts/run3-validation.py'
    sys.path.insert(0, str(decoder_path.parent))
    new = module('sweep_new', decoder_path)
    old = module('sweep_old', ROOT / 'scripts/stress-check.py')
    names_path = OUT.parent / 'customers.txt'
    names = []
    for line in names_path.read_text().splitlines():
        prefix, name = line.split(None, 1)
        names.append((ipaddress.ip_network(prefix), name))
    names.sort(key=lambda value: -value[0].prefixlen)

    def owner(ip):
        return next((name for net, name in names if ipaddress.ip_address(ip) in net), '?')

    def ip_text(ip):
        return str(ipaddress.ip_address(ip))

    summary = {'inputs': {}, 'limitations': [
        'Run1/2 names use the run3 longest-prefix mapping; compared customer addresses recur across these captures.',
        'Old pair times are first logged observations, not connection starts; inventories may omit pairs.',
        'Run2 per-second counters include held estimates. Explicit updates are separately marked.',
        'Run3 host totals include ACKs and zero-byte announcements; byte-derived data counts below require stated sizes.',
        'Destination counters omit packets preceding address-table installation; unknown counts are switch-wide.',
        'No hidden egg identity or new claim outcome is established by this sweep.',
    ]}
    pair_rows = []
    traffic_rows = []
    for run, folder in [(1, ROOT / 'submissions/run1'), (2, ROOT / 'runs/submit/run2')]:
        path = folder / 'team.log'
        records, used, _ = old.decode(path.read_bytes())
        assert used == path.stat().st_size
        summary['inputs'][str(run)] = {'bytes': used, 'sha256': digest(path)}
        for tag, head, cells in records:
            if tag == 6:
                for src, dst in cells:
                    if src != dst:
                        pair_rows.append(dict(run=run, switch=head[0], first_logged_second=head[1],
                            src=ip_text(src), src_owner=owner(src), dst=ip_text(dst), dst_owner=owner(dst)))
        if run == 2:
            ranges = next(c for t, h, c in records if t == 3)
            explicit = {(h[0], h[1], c, k) for t, h, cells in records if t in (4, 18)
                        for c, k, p, b in cells}
            for tag, head, cells in old.filled(records):
                if tag not in (4, 18):
                    continue
                for cust, cls, packets, byte_count in cells:
                    prefix = str(ipaddress.ip_network(ranges[cust - 1])) if cust else '?'
                    traffic_rows.append(dict(switch=head[0], second=head[1], prefix=prefix,
                        owner=owner(ranges[cust - 1][0]) if cust else '?',
                        direction='egress' if cls & 64 else 'ingress', packet_class=cls & 63,
                        packets=packets, bytes=byte_count,
                        explicit_update=(head[0], head[1], cust, cls) in explicit))
    write_csv('older-first-pairs.csv', pair_rows)
    write_csv('run2-held-traffic.csv', traffic_rows)

    path = OUT.parent / 'team.log'
    records, used, _ = new.decode_records(path.read_bytes())
    assert used == path.stat().st_size
    rows = new.normalize_records(records)
    summary['inputs']['3'] = {'bytes': used, 'sha256': digest(path), 'records': len(records)}
    ports = collections.defaultdict(set)
    series = collections.defaultdict(dict)
    for row in rows:
        if row['kind'] == 'source_port':
            ports[row['switch'], row['port']].add(owner(row['src']))
        if row['kind'] == 'basic':
            key = row['switch'], row['port'], row['direction']
            tick = row['cutoff_tick']
            if tick in series[key]:
                assert series[key][tick] == row
            series[key][tick] = row
    windows = []
    for (sw, port, direction), points in sorted(series.items()):
        ordered = sorted(points.items())
        for (ta, a), (tb, b) in zip(ordered, ordered[1:]):
            assert tb - ta == 40
            dp, db = b['packets'] - a['packets'], b['bytes'] - a['bytes']
            assert dp >= 0 and db >= 0
            windows.append(dict(switch=sw, port=port, owner='; '.join(sorted(ports[sw, port])) or '?',
                direction=direction, start_tick=ta, end_tick=tb,
                start_ns=a['cutoff_ns'], end_ns=b['cutoff_ns'], packets=dp, bytes=db,
                packets_per_second=dp * 1e9 / (b['cutoff_ns'] - a['cutoff_ns'])))
    write_csv('run3-host-windows.csv', windows)

    # Match sequence snapshots to the same nominal four-second cutoffs.
    # Keep the actual timestamp skew visible; omit missing initial snapshots.
    repeats = {(r['switch'], r['port'], r['cutoff_tick']): r for r in rows
               if r['kind'] == 'repeat_cumulative'}
    response = []
    for w in windows:
        if w['direction'] != 'ingress' or (w['switch'], w['port']) not in {
                (6, 101), (6, 103), (11, 100), (11, 102), (12, 103), (12, 106)}:
            continue
        a = repeats.get((w['switch'], w['port'], w['start_tick']))
        b = repeats.get((w['switch'], w['port'], w['end_tick']))
        if a is None or b is None:
            continue
        equal, below = b['equal'] - a['equal'], b['below'] - a['below']
        assert equal >= 0 and below >= 0
        # These ports' data are 1000 bytes and their source-ingress ACK count is zero.
        assert w['bytes'] % 1000 == 0
        data = w['bytes'] // 1000
        assert equal + below <= data
        response.append(dict(switch=w['switch'], port=w['port'], owner=w['owner'],
            start_s=w['start_tick'] / 10, end_s=w['end_tick'] / 10,
            data_attempts=data, equal_highest=equal, below_highest=below,
            remaining_attempts_not_proven_unique=data-equal-below,
            repeat_fraction=(equal+below)/data if data else '',
            start_counter_skew_ns=a['cutoff_ns']-w['start_ns'],
            end_counter_skew_ns=b['cutoff_ns']-w['end_ns']))
    write_csv('loss-response-windows.csv', response)

    destinations = [dict(switch=r['switch'], dst=ip_text(r['dst']), owner=owner(r['dst']),
        cutoff_ns=r['cutoff_ns'], tracked_packets=r['packets'], tracked_bytes=r['bytes'])
        for r in rows if r['kind'] == 'destination']
    write_csv('run3-destinations.csv', destinations)
    akamai = [r for r in destinations if r['switch'] == 2 and r['owner'] == 'Akamai']
    request = series[2, 102, 'ingress'][320]
    assert request['bytes'] % 299 == 0
    assert all(r['cutoff_ns'] == request['cutoff_ns'] for r in akamai)
    hot = max(akamai, key=lambda r: r['tracked_packets'])
    summary['akamai'] = dict(cutoff_ns=request['cutoff_ns'],
        source_data_packets_assuming_299_bytes=request['bytes'] // 299,
        learned_destination_count=len(akamai), tracked_packets=sum(r['tracked_packets'] for r in akamai),
        histogram=dict(collections.Counter(r['tracked_packets'] for r in akamai)),
        hotspot=hot,
        hotspot_minimum_fraction=hot['tracked_bytes'] / request['bytes'])
    summary['older_akamai_pairs'] = []
    for run in (1, 2):
        values = [r for r in pair_rows if r['run'] == run and r['switch'] == 2
                  and r['src_owner'] == 'Akamai users' and r['dst_owner'] == 'Akamai']
        summary['older_akamai_pairs'].append(dict(run=run,
            sources=len({r['src'] for r in values}), destinations=len({r['dst'] for r in values}),
            pairs=len({(r['src'], r['dst']) for r in values}),
            first_second=min(r['first_logged_second'] for r in values),
            last_second=max(r['first_logged_second'] for r in values)))
    summary['coverage'] = [r for r in rows if r['kind'] in ('pair_coverage', 'status')]
    summary['loss_response_note'] = ('Equal/below-highest are sequence observations, not an exact retransmission ledger. '
        'A missing zero sequence and unseen resets/extra streams prevent proving remaining attempts are unique. '
        'Four-second source totals cannot identify an exact congestion-control law or subsecond reaction.')
    summary['provenance'] = dict(script_sha256=digest(Path(__file__)), decoder_path=str(decoder_path),
        decoder_sha256=digest(decoder_path), older_decoder_sha256=digest(ROOT / 'scripts/stress-check.py'),
        names_sha256=digest(names_path))
    (OUT / 'summary.json').write_text(json.dumps(summary, indent=2) + '\n')
    print(json.dumps({k: summary[k] for k in ('inputs', 'akamai', 'older_akamai_pairs')}, indent=2))


if __name__ == '__main__':
    main()
