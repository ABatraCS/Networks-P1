"""Trading performance from saved statements, replays and meters. No network reads."""
import json
import math
from collections import Counter, defaultdict
from functools import lru_cache
from pathlib import Path

from tools.money import inputs
from tools.money.company_share import others_q2
from tools.traffic import replay

ROOT = Path(__file__).resolve().parents[2]
EPS = 1e-8


def comparison(statement, contract, rivals):
    q = statement.get('q', {}).get('Jane Street')
    earned = statement.get('companies', {}).get('Jane Street')
    other = others_q2(contract, earned, q) if q is not None and earned is not None else None
    if other is not None and other < -EPS:
        other = None
    return {'q': q, 'earned': earned, 'contract': contract,
            'share': earned / contract if earned is not None else None,
            'equal_share': 1 / (rivals + 1),
            'rivals_q2': max(0, other) if other is not None else None,
            'rivals_rms_q': math.sqrt(max(0, other) / rivals) if other is not None else None}


def outcome(total, low, high):
    if total <= EPS:
        return 'unobserved'
    if low >= total - EPS:
        return 'full'
    if high <= EPS:
        return 'none'
    if low > EPS:
        return 'partial' if high < total - EPS else 'reached'
    return 'unknown'


def cohort_bound(amount, total, on_time):
    """A subset of an aggregate meter: allocate successes adversarially."""
    return max(0, on_time - (total - amount)), min(amount, on_time)


def analyze(frames, as_id, readings, raw_rules):
    owners, links, packets, apps = {}, {}, {}, set()
    sent = []
    dropped = set()
    complete = False
    for frame in frames:
        if 'summary' in frame:
            complete = True
            continue
        kind, e = next(iter(frame['event'].items()))
        if kind == 'SwitchAdded':
            owners[e['id']] = e['owner']
        elif kind == 'LinkAdded':
            links[e['id']] = e
        elif kind == 'AppAdded':
            apps.add(e['ip'])
        elif kind == 'PacketIngress':
            p = e['packet']
            src, dst = replay.endpoint(p.get('ip_src') or 0), replay.endpoint(p.get('ip_dst') or 0)
            if (p.get('kind') == 0 and p.get('ip_proto') == 0 and src and dst
                    and src[1] == dst[1] == 'Trading'):
                packets.setdefault(p['id'], p)
        elif kind == 'PacketEgress' and owners.get(e['switch']) == as_id:
            link = links[e['link']]
            other = next((owners.get(link[side].get('Switch')) for side in ('a', 'b')
                          if link[side].get('Switch') != e['switch']), None)
            if other not in (None, as_id):
                sent.append((e, other))
        elif kind == 'PacketDropped':
            dropped.add(e['packet_id'])
    if not complete:
        raise ValueError('Replay has no completion summary')
    own_ip = (10 << 24) | (as_id << 16) | (32 << 8) | 1
    if own_ip not in apps:
        raise ValueError('Own Jane Street endpoint is absent from replay')
    scales = {link['config']['bandwidth_bps'] / (raw_rules['network']['tier1_link']['capacity_mbps'] * 1e6)
              for link in links.values()
              if {owners.get(link[k].get('Switch')) for k in ('a', 'b')} == {as_id, 100}}
    if len(scales) != 1 or next(iter(scales)) <= 0:
        raise ValueError('Cannot infer replay scale from fixed Tier-1 capacity')
    scale = next(iter(scales))
    mb = 8 / 1e6 / scale
    epoch_ns = raw_rules['meter_epoch_s'] * 1e9
    total = Counter()
    groups = defaultdict(Counter)
    traversals = Counter()
    via = defaultdict(set)
    outgoing = {pid: p for pid, p in packets.items() if p['ip_src'] == own_ip}
    for e, peer in sent:
        pid = e['packet_id']
        if pid not in packets:
            continue
        # Meters use arrival at the far switch, not departure time.
        key = (peer, int(e['arrive_at_ns'] // epoch_ns))
        total[key] += e['size_bytes'] * mb
        if pid in outgoing:
            groups[key][pid] += e['size_bytes'] * mb
            traversals[pid] += 1
            via[pid].add(peer)
    meters = {(r.dst, r.epoch): r for r in readings if r.src == as_id and r.class_name == 'Trading'}
    valid = {key for key, value in total.items() if key in meters
             and abs(value - meters[key].mb) <= EPS
             and abs(meters[key].on_time_mb + meters[key].late_mb + meters[key].lost_mb - value) <= EPS}
    by_dest = defaultdict(list)
    for pid, p in outgoing.items():
        by_dest[replay.endpoint(p['ip_dst'])[0]].append(pid)
    rows = []
    per_sector = raw_rules['world']['ases_per_sector']
    for dest in range(1, raw_rules['world']['ases_per_world'] + 1):
        if (dest - 1) // per_sector == (as_id - 1) // per_sector:
            continue  # Jane Street trades outside its own sector only.
        ids = set(by_dest[dest])
        offered = sum(outgoing[pid]['size_bytes'] * mb for pid in ids)
        low, high, covered = 0.0, 0.0, set()
        for key, group in groups.items():
            subset = ids.intersection(group)
            # Repeated exits can double count one packet's outcome. Leave those
            # packets unknown rather than summing non-independent bounds.
            subset = {pid for pid in subset if traversals[pid] == 1}
            if key not in valid or not subset:
                continue
            amount = sum(group[pid] for pid in subset)
            lo, hi = cohort_bound(amount, total[key], meters[key].on_time_mb)
            low += lo
            high += hi
            covered.update(subset)
        unknown = ids - covered
        high += sum(outgoing[pid]['size_bytes'] * mb for pid in unknown if pid not in dropped)
        rows.append({'as_id': dest, 'observed_mb': offered, 'on_time_low_mb': low,
                     'on_time_high_mb': high, 'status': outcome(offered, low, high),
                     'forwarded_mb': sum(outgoing[pid]['size_bytes'] * mb for pid in ids if traversals[pid]),
                     'local_drop_mb': sum(outgoing[pid]['size_bytes'] * mb for pid in ids if pid in dropped),
                     'via': sorted({peer for pid in ids for peer in via[pid]}),
                     'bounded_mb': sum(outgoing[pid]['size_bytes'] * mb for pid in covered)})
    return {'status': 'ok', 'mb_scale': scale, 'destinations': rows,
            'counts': dict(Counter(r['status'] for r in rows)),
            'matched_cohorts': len(valid), 'total_cohorts': len(set(total) | set(meters)),
            'repeated_exit_packets': sum(n > 1 for n in traversals.values())}


@lru_cache(maxsize=24)
def _cached(exported, signature, as_id, readings, rules_json):
    with Path(exported).open() as handle:
        return analyze((json.loads(line) for line in handle), as_id,
                       inputs.load_readings(Path(readings)), json.loads(rules_json))


def build(roots, replay_roots=()):
    roots = [Path(p) for p in roots]
    raw = json.loads((ROOT / 'rules.json').read_text())
    rule = next(c for c in raw['classes'] if c['name'] == 'Trading')
    state_path = next((p / 'state.json' for p in roots if (p / 'state.json').is_file()), None)
    state = json.loads(state_path.read_text()) if state_path else {}
    rounds = []
    for f in inputs.find_rounds(roots):
        entry = {'world': f.world, 'round': f.round, 'statement_source': str(f.statement)}
        try:
            s = inputs.load_statement(f.statement)
            a = s['as_id']
            entry.update(as_id=a, **comparison(s, rule['company_contract_per_sector'], raw['world']['ases_per_sector'] - 1))
            world = state.get('worlds', {}).get(str(f.world), {})
            names = {n['as_id']: n.get('team') or f"AS {n['as_id']}" for n in world.get('map', [])}
            sector = (a - 1) // raw['world']['ases_per_sector']
            entry['sector_mates'] = [{'as_id': n, 'team': names.get(n, f'AS {n}'), 'q': None}
                                     for n in range(sector * raw['world']['ases_per_sector'] + 1,
                                                    (sector + 1) * raw['world']['ases_per_sector'] + 1) if n != a]
            entry['reach'] = {'status': 'unavailable', 'error': 'No saved replay and matching meter readings'}
            try:
                source = replay.find_replay(f.world, f.round, [f.statement.parent, *replay_roots])
                if source and f.readings:
                    exported = replay.export_path(source)
                    signature = (exported.stat().st_mtime_ns, exported.stat().st_size,
                                 f.readings.stat().st_mtime_ns, f.readings.stat().st_size)
                    result = _cached(str(exported), signature, a, str(f.readings), json.dumps(raw, sort_keys=True))
                    entry['reach'] = {**result, 'source': str(source), 'readings_source': str(f.readings),
                                      'destinations': [{**r, 'team': names.get(r['as_id'], f"AS {r['as_id']}")}
                                                       for r in result['destinations']]}
            except (OSError, ValueError, KeyError, TypeError) as error:
                entry['reach'] = {'status': 'unavailable', 'error': str(error)}
        except (OSError, ValueError, KeyError, TypeError) as error:
            entry['error'] = str(error)
        rounds.append(entry)
    return {'rounds': rounds, 'names_as_of': state.get('as_of'), 'target_ms': rule['target_ms'],
            'rules_provisional': raw.get('provisional'),
            'comparison_method': 'Own q and income are statement values. Rivals RMS q = sqrt(q² × (contract / income − 1) / 3), inferred from R10. It is not their arithmetic average or any individual rival q. Zero own q or income cannot identify rival q.',
            'reach_method': 'Outgoing Jane Street traffic only. Fully reached means every observed outgoing byte is proven on time; partially reached means some proven on time and some proven not on time. Reached, extent uncertain proves some success but cannot distinguish full from partial. These are bounds, not estimated percentages. In each matching neighbour/arrival-epoch Trading meter bucket, subset successes lie between max(0, on_time − (total − subset)) and min(subset, on_time). Transit is included in bucket totals but excluded from our destinations. Buckets must reconcile exactly; repeated border exits remain unknown unless locally dropped.',
            'limits': 'Company q includes both directions; outbound reach is not q. Replay does not show remote delivery or traffic lost before entering our network. Unobserved destinations are unknown, not failures. Individual sector-mate q, earnings and destination coverage are not exposed by our saved data. Names use the dated saved API snapshot; results use the selected round downloads. No API request is made by this tab.'}
