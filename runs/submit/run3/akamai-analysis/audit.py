"""Audit archived Akamai observations and two public-simulator controls.

python3 runs/submit/run3/akamai-analysis/audit.py \
  --decoder-root /tmp/networks-fortnite-review-5670e37
Controls are optional; see FINDINGS.md for their commands. No hidden-world
packet trace exists here. Old pair inventories are not packet counters.
"""
import argparse
import collections
import csv
import hashlib
import importlib.util
import ipaddress
import json
from pathlib import Path
import sys

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
SERVER = ipaddress.ip_network('10.41.47.0/24')
CLIENT = ipaddress.ip_network('10.44.205.0/24')
HOT = int(ipaddress.ip_address('10.41.47.224'))


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def belongs(addr, net):
    return ipaddress.ip_address(addr) in net


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_csv(name, rows):
    with (OUT / name).open('w') as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]))
        w.writeheader()
        w.writerows(rows)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--decoder-root', type=Path, required=True)
    args = p.parse_args()
    old_path = ROOT / 'scripts/stress-check.py'
    new_path = args.decoder_root / 'scripts/run3-validation.py'
    sys.path.insert(0, str(new_path.parent))
    old, new = module('aka_old', old_path), module('aka_new', new_path)
    summary = {'inputs': [], 'older': [], 'controls': {}}
    pair_rows = []
    for run, path in [(1, ROOT / 'submissions/run1/team.log'),
                      (2, ROOT / 'runs/submit/run2/team.log'),
                      (3, ROOT / 'runs/submit/run3/team.log')]:
        raw = path.read_bytes()
        records, used, _ = (old.decode(raw) if run < 3 else new.decode_records(raw))
        assert used == len(raw)
        summary['inputs'].append(dict(run=run, path=str(path.relative_to(ROOT)),
                                     sha256=digest(path), bytes=used, records=len(records)))
        if run == 3:
            rows = new.normalize_records(records)
            break
        requests = []
        for tag, head, cells in records:
            if tag != 6 or head[0] != 2:
                continue
            for src, dst in cells:
                if belongs(src, CLIENT) and belongs(dst, SERVER):
                    r = dict(run=run, first_logged_second=head[1],
                             src=str(ipaddress.ip_address(src)), dst=str(ipaddress.ip_address(dst)))
                    requests.append(r)
                    pair_rows.append(r)
        summary['older'].append(dict(run=run, sources=len({r['src'] for r in requests}),
            destinations=len({r['dst'] for r in requests}), pairs=len(requests),
            hot_sources=sorted({r['src'] for r in requests if r['dst']=='10.41.47.224'}),
            cold_pairs_by_second=dict(sorted(collections.Counter(r['first_logged_second']
                for r in requests if r['dst']!='10.41.47.224').items()))))
    write_csv('older-request-inventory.csv', pair_rows)
    points = {}
    for r in rows:
        if r['kind'] == 'basic' and (r['switch'], r['port']) in [(2, 102), (7, 103)]:
            key = r['switch'], r['direction'], r['cutoff_tick']
            if key in points:
                assert points[key] == r
            points[key] = r
    windows = []
    for tick in range(40, 361, 40):
        a, b = points[2, 'ingress', tick-40], points[2, 'ingress', tick]
        c = points[7, 'egress', tick]
        reply = points[7, 'ingress', tick]
        returned = points[2, 'egress', tick]
        assert (b['packets'], b['bytes']) == (c['packets'], c['bytes'])
        assert (reply['packets'], reply['bytes']) == (returned['packets'], returned['bytes'])
        assert b['bytes'] % 299 == 0
        windows.append(dict(start_s=(tick-40)/10, end_s=tick/10,
            source_cutoff_ns=b['cutoff_ns'], receiver_cutoff_ns=c['cutoff_ns'],
            source_packets=b['packets'], source_bytes=b['bytes'],
            cumulative_requests_assuming_299_bytes=b['bytes']//299,
            interval_requests_assuming_299_bytes=(b['bytes']-a['bytes'])//299,
            return_packets=returned['packets'], return_bytes=returned['bytes']))
    write_csv('run3-windows.csv', windows)
    dest = [r for r in rows if r['kind']=='destination' and r['switch']==2 and belongs(r['dst'], SERVER)]
    assert len({r['dst'] for r in dest}) == len(dest)
    assert all(r['cutoff_ns']==points[2, 'ingress', 320]['cutoff_ns'] for r in dest)
    assert all(r['bytes']==299*r['packets'] for r in dest)
    write_csv('run3-destinations.csv', [dict(dst=str(ipaddress.ip_address(r['dst'])),
        packets=r['packets'], bytes=r['bytes'], cutoff_ns=r['cutoff_ns']) for r in dest])
    hot = next(r for r in dest if r['dst']==HOT)
    total = points[2, 'ingress', 320]['bytes']//299
    summary['run3'] = dict(cutoff_ns=hot['cutoff_ns'], total_requests_assuming_299_bytes=total,
        hot_tracked_packets=hot['packets'], hot_fraction_if_all_from_user_port=hot['packets']/total,
        learned_destinations=len(dest), tracked_requests=sum(r['packets'] for r in dest),
        destination_histogram=dict(collections.Counter(r['packets'] for r in dest)),
        candidate_unattributed_requests=total-sum(r['packets'] for r in dest),
        endpoint_equalities_checked=18,
        ack_counters=[r for r in rows if r['kind']=='acks' and (r['switch'],r['port']) in [(2,102),(7,103)]],
        sequence_counters=[r for r in rows if r['kind']=='repeat_cumulative' and (r['switch'],r['port']) in [(2,102),(7,103)]],
        coverage=[r for r in rows if r['kind'] in ('status','pair_coverage','summary_end','counter_reset') and r['switch'] in (2,7)])
    write_csv('run3-logged-pairs.csv', [dict(switch=r['switch'],src=str(ipaddress.ip_address(r['src'])),
        dst=str(ipaddress.ip_address(r['dst'])),packet_class=r['class']) for r in rows
        if r['kind']=='pair' and (belongs(r['src'], CLIENT) or belongs(r['src'], SERVER))])
    for name in ('balanced', 'fixed'):
        base = ROOT / 'runs/akamai-investigation'
        team, trace = base / (name+'.team'), base / (name+'.jsonl')
        if not team.exists() or not trace.exists():
            continue
        rec, used, _ = new.decode_records(team.read_bytes())
        assert used == team.stat().st_size
        norm = new.normalize_records(rec)
        ds = [r for r in norm if r['kind']=='destination' and r['switch']==2 and belongs(r['dst'],SERVER)]
        assert len({r['cutoff_ns'] for r in ds}) == 1
        cutoff = ds[0]['cutoff_ns']
        exact, ack_src, active, tracked = collections.Counter(), collections.Counter(), {}, collections.Counter()
        tracked_bytes = collections.Counter()
        diagnostics = collections.Counter()
        for line in trace.open():
            frame = json.loads(line)
            ns = frame['at_ns']
            kind, obj = next(iter(frame['event'].items()))
            if kind in ('PacketDropped', 'ObservationDropped', 'TeamLogRefused'):
                diagnostics[kind] += 1
            if ns >= cutoff:
                continue
            if kind == 'TableEntryInstalled' and obj['switch']==2 and obj['table']==7:
                entry = obj['entry']
                if 1 <= entry['id'] <= 350:
                    active[entry['id']] = entry['key']
            elif kind == 'TableEntryDeleted' and obj['switch']==2 and obj['table']==7:
                active.pop(obj['entry_id'], None)
            elif kind == 'PacketIngress':
                packet = obj['packet']
                if obj['switch']==2 and obj['port']>=100 and packet['kind']==0 and packet['size_bytes']>0:
                    dst = packet['ip_dst']
                    exact[dst] += 1
                    if dst in active.values():
                        tracked[dst] += 1
                        tracked_bytes[dst] += packet['size_bytes']
                if obj['switch']==7 and obj['port']>=100 and packet['kind']==4:
                    ack_src[packet['ip_src']] += 1
        for r in ds:
            assert (r['packets'],r['bytes']) == (tracked[r['dst']],tracked_bytes[r['dst']])
        summary['controls'][name] = dict(cutoff_ns=cutoff, decoded_bytes=used,
            actual_requests=sum(exact.values()), actual_destinations=len(exact),
            actual_destination_histogram=dict(collections.Counter(exact.values())),
            logged_destination_histogram=dict(collections.Counter(r['packets'] for r in ds)),
            destination_counter_checks=len(ds), untracked_requests=sum(exact.values())-sum(tracked.values()),
            full_run_diagnostics=dict(diagnostics),
            ack_sources={str(ipaddress.ip_address(k)):v for k,v in ack_src.items()},
            team_sha256=digest(team), trace_sha256=digest(trace),
            world_sha256=digest(OUT / ('balanced-control.toml' if name=='balanced' else 'fixed-peer-control.toml')))
    summary['provenance'] = {str(p):digest(p) for p in [Path(__file__), old_path, new_path,
        ROOT/'runs/submit/run3/customers.txt', ROOT/'runs/submit/run3/switch.wasm',
        ROOT/'target/release/competitive_net_sim', ROOT/'target/release/simlog_dump']}
    (OUT/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print(json.dumps({k:summary[k] for k in ('older','controls')}, indent=2))


if __name__ == '__main__':
    main()
