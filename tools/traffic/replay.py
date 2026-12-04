"""Local replay decoding and own-customer traffic; no website access.

Replay egress measures transmissions, not remote delivery or counterfactual earnings.
"""
import csv
import hashlib
import json
import subprocess
from collections import defaultdict
from functools import lru_cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DECODER = ROOT / 'tools/a4_replay/target/release/a4_traffic'
SOURCE = ROOT / 'tools/a4_replay/src/bin/a4_traffic.rs'
CACHE = ROOT / 'target/traffic-replay'


def find_replay(world, round_number, roots):
    paths = sorted({p.resolve() for root in roots for p in Path(root).rglob(f'replay-w{world}-r{round_number}.simlog') if p.is_file()})
    if not paths:
        return None
    if len({hashlib.sha256(p.read_bytes()).digest() for p in paths}) != 1:
        raise ValueError(f'Conflicting saved replays for W{world} R{round_number}')
    return paths[0]


def export_path(path):
    path = Path(path)
    if not DECODER.is_file():
        raise ValueError('Replay decoder missing: build a4_traffic in tools/a4_replay')
    digest = hashlib.sha256(path.read_bytes() + SOURCE.read_bytes() + str(DECODER.stat().st_mtime_ns).encode()).hexdigest()[:24]
    out = CACHE / f'{digest}.jsonl'
    if not out.is_file():
        CACHE.mkdir(parents=True, exist_ok=True)
        run = subprocess.run([str(DECODER), '--replay', str(path), '--out', str(out)], capture_output=True, text=True)
        if run.returncode:
            raise ValueError(f'Replay decoding failed: {run.stderr[-300:]}')
    return out


def endpoint(ip):
    """A4 endpoint address schema. Own endpoints additionally require AppAdded evidence."""
    a, as_id, subnet, host = ((ip >> n) & 255 for n in (24, 16, 8, 0))
    if a != 10 or host != 1:
        return None
    roles = {1: ('Web','home'), 2: ('Video','home'), 3: ('Calls','home'),
             129: ('Web','home'), 130: ('Video','home'), 131: ('Calls','home'),
             17: ('Web','company'), 18: ('Video','company'), 19: ('Calls','company'), 32: ('Trading','company')}
    if subnet not in roles:
        return None
    return as_id, *roles[subnet]


def analyze(path, as_id, readings, raw_rules, duration):
    path, readings = Path(path), Path(readings)
    signature = (path.stat().st_mtime_ns, path.stat().st_size,
                 readings.stat().st_mtime_ns, readings.stat().st_size,
                 SOURCE.stat().st_mtime_ns, DECODER.stat().st_mtime_ns if DECODER.exists() else 0)
    return _analyze(path, as_id, readings, json.dumps(raw_rules, sort_keys=True), duration, signature)


@lru_cache(maxsize=32)
def _analyze(path, as_id, readings, rules_json, duration, signature):
    raw_rules = json.loads(rules_json)
    records = []
    packets, links, owners, apps, app_ids = {}, {}, {}, set(), set()
    summary = None
    with export_path(path).open() as handle:
        for line in handle:
            row = json.loads(line)
            if 'summary' in row:
                summary = row['summary']; continue
            name, ev = next(iter(row['event'].items()))
            if name == 'SwitchAdded': owners[ev['id']] = ev['owner']
            elif name == 'LinkAdded': links[ev['id']] = ev
            elif name == 'AppAdded':
                apps.add(ev['ip'])
                if endpoint(ev['ip']) and endpoint(ev['ip'])[0] == as_id: app_ids.add(ev['id'])
            elif name == 'PacketIngress': packets.setdefault(ev['packet']['id'], ev['packet'])
            if name in ('PacketEgress','PacketDropped','LinkFailed','LinkRestored'):
                records.append((row['at_ns'] / 1e9, name, ev))
    if not summary:
        raise ValueError('Replay export has no completion summary')
    own = {ip for ip in apps if endpoint(ip) and endpoint(ip)[0] == as_id}
    if len(own) != 10:
        raise ValueError(f'Expected 10 known own customer endpoints; found {len(own)}')
    hubs = {10 * as_id + 1, 10 * as_id + 2}
    crossing_ids = {i for i,l in links.items() if {l['a'].get('Switch'),l['b'].get('Switch')} == hubs}
    if not crossing_ids:
        raise ValueError('Own hub-to-hub crossing is absent from replay topology')
    tier = [l['config']['bandwidth_bps'] for l in links.values()
            if {owners.get(l['a'].get('Switch')),owners.get(l['b'].get('Switch'))} == {as_id,100}]
    scales = {b / (raw_rules['network']['tier1_link']['capacity_mbps'] * 1e6) for b in tier}
    if len(scales) != 1 or next(iter(scales)) <= 0:
        raise ValueError('Cannot infer replay Mb scale from fixed Tier-1 links')
    scale = next(iter(scales)); mb_per_byte = 8 / 1e6 / scale
    border_bytes = 0
    for _, name, ev in records:
        if name != 'PacketEgress': continue
        p = packets.get(ev['packet_id']); l = links[ev['link']]
        sides = [owners.get(l[k].get('Switch')) for k in ('a','b')]
        if p and p['kind'] == 0 and as_id in sides and any(s not in (as_id,None) for s in sides):
            border_bytes += ev['size_bytes']
    with open(readings, newline='') as handle:
        meter_bytes = sum(int(r['bytes']) for r in csv.DictReader(handle))
    difference = abs(border_bytes / scale - meter_bytes) / max(1,meter_bytes)
    if difference > .01:
        raise ValueError(f'Replay and meter byte totals disagree by {difference:.1%}; scale not validated')
    classified = {}
    for pid,p in packets.items():
        if p['kind'] != 0: continue
        ips = [p.get('ip_src'),p.get('ip_dst')]
        ours = [endpoint(ip) for ip in ips if ip in own]
        if not ours: continue  # No own customer endpoint: transit or control.
        if len({e[1] for e in ours}) != 1: continue
        remote = next((ip for ip in ips if ip not in own), ips[0])
        remote_as = (remote >> 16) & 255
        if remote_as == 250: remote_as = 100
        classified[pid] = (str(remote_as), ours[0][1], sum(e[2] == 'home' for e in ours),
                           sum(e[2] == 'company' for e in ours))
    tiles = defaultdict(lambda: defaultdict(lambda: {'mb':0, 'home_mb':0, 'company_mb':0}))
    crossing = defaultdict(lambda: defaultdict(lambda: {'mb':0}))
    for pid,(remote,c,homes,companies) in classified.items():
        amount = packets[pid]['size_bytes'] * mb_per_byte
        tiles[remote][c]['mb'] += amount
        tiles[remote][c]['home_mb'] += amount * homes
        tiles[remote][c]['company_mb'] += amount * companies
    intervals, active, link_intervals = [], {}, []
    for t,name,ev in records:
        if name == 'LinkFailed' and ev['id'] in crossing_ids: active.setdefault(ev['id'],t)
        elif name == 'LinkRestored' and ev['id'] in active:
            start = active.pop(ev['id'])
            intervals.append([start,t]); link_intervals.append({'link':ev['id'],'start_s':start,'end_s':t})
    replay_end = summary['last_at_ns'] / 1e9
    end = duration if duration and abs(duration-replay_end) < .1 else replay_end
    intervals.extend([start,end] for start in active.values())
    link_intervals.extend({'link':link,'start_s':start,'end_s':end} for link,start in active.items())
    drops = defaultdict(float); outage_drops = defaultdict(float); home_dollars = 0.0
    directions = defaultdict(float); seen_drops = set()
    for t,name,ev in records:
        pid = ev.get('packet_id')
        if pid not in classified: continue
        remote,c,homes,_ = classified[pid]; amount = packets[pid]['size_bytes'] * mb_per_byte
        if name == 'PacketEgress' and ev['link'] in crossing_ids:
            amount = ev['size_bytes'] * mb_per_byte
            crossing[remote][c]['mb'] += amount
            directions['west_to_east' if ev['switch'] == min(hubs) else 'east_to_west'] += amount
        elif name == 'PacketDropped' and (owners.get(ev.get('at',{}).get('Switch')) == as_id or ev.get('at',{}).get('App') in app_ids) and pid not in seen_drops:
            seen_drops.add(pid); drops[c] += amount
            if any(start <= t < stop for start,stop in intervals):
                outage_drops[c] += amount
                home_dollars += amount * homes * next(x['home_price_per_mb'] for x in raw_rules['classes'] if x['name']==c)
    crossing_mb = sum(directions.values())
    return {'status':'ok','source':str(path),'scope':'own homes and companies only; transit excluded',
            'tiles':dict(tiles),'crossing_tiles':dict(crossing),'packet_count':len(classified),
            'duration_s':end,'duration_source':'meter duration, checked against replay end' if end==duration else 'last replay event',
            'mb_scale':scale,'meter_difference_fraction':difference,'replay_end_s':replay_end,
            'link':f'hub {min(hubs)} ↔ hub {max(hubs)}','link_ids':sorted(crossing_ids),
            'crossing_mb':crossing_mb,'crossing_mbps':crossing_mb/end if end>0 else None,'directions_mb':dict(directions),
            'outages':intervals,'link_outages':link_intervals,'local_dropped_mb':dict(drops),'during_outage_dropped_mb':dict(outage_drops),
            'during_outage_home_value':home_dollars,'counterfactual_lost_dollars':None,
            'limits':'Replay counts observed packets, not traffic lost before reaching our AS. Remote delivery and on-time outcomes are unknown. Crossing counts transmissions, including repeated traversals. Outage windows mean at least one crossing link failed, not necessarily all parallel links. Local drops during an outage are not proof that the outage caused them. Company income uses competitive q² shares; no per-Mb company dollar loss is inferred.'}


def allocate_income(observed, statement, raw_rules):
    """Allocate actual class income by observed own-home / own-company volume.

    Overlapping home/company packets can receive both income streams, but their
    traffic volume still counts once. No observed eligible traffic means income
    remains unallocated; transit and another AS's companies receive none.
    """
    tiles = {key: {name: {**cell, 'home_dollars': 0.0, 'company_dollars': 0.0}
                   for name, cell in classes.items()} for key, classes in observed['tiles'].items()}
    allocated = {'homes': {}, 'companies': {}}
    unallocated = {'homes': {}, 'companies': {}}
    for c in raw_rules['classes']:
        name = c['name']
        cells = [classes[name] for classes in tiles.values() if name in classes]
        for kind, label, weight, output in [('homes', name, 'home_mb', 'home_dollars'),
                                           ('companies', c['company'], 'company_mb', 'company_dollars')]:
            earned = statement.get(kind, {}).get(label, 0.0)
            total = sum(cell.get(weight, 0.0) for cell in cells)
            for cell in cells:
                cell[output] = earned * cell.get(weight, 0.0) / total if total > 0 else 0.0
            allocated[kind][label] = earned if total > 0 else 0.0
            unallocated[kind][label] = earned if total <= 0 else 0.0
    return {'tiles': tiles, 'allocated': allocated, 'unallocated': unallocated,
            'basis': 'Actual statement income per class, allocated by observed own-home and own-company endpoint Mb separately.',
            'limits': 'Destination attribution is an estimate, not measured per-packet earnings. Observed volumes include late and dropped packets and omit traffic lost before reaching us. Local home/company packets can receive both payments; transit is excluded. Income with no observed matching endpoints remains unallocated.'}
