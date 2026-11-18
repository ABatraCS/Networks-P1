"""Auction dollar scenarios from saved evidence. No game requests or mutations.

Observed exposure is not a counterfactual simulation. In particular, packets
absent from our replay and remote end-to-end latency are unknown.
"""
import csv
import hashlib
import json
from collections import defaultdict
from pathlib import Path

from tools.money import inputs
from tools.money.company_share import others_q2, gain_for_dq
from tools.network.intentional import CostDropClassifier
from tools.traffic.replay import endpoint, export_path, find_replay
from tools.traffic.build import meter_duration

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / 'target/hardware-analysis'


def company_gain(statement, company, contract, dq):
    q = statement['q'].get(company, 0)
    earned = statement['companies'].get(company, 0)
    # Preserve inconsistent source measurements instead of silently clipping q.
    if not 0 < q <= 1 or not 0 < earned <= contract:
        return None
    rivals = others_q2(contract, earned, q)
    return gain_for_dq(contract, q, rivals, dq)


def cache_value(external_mb, share, fee, outage_s, duration_s, installed_caches=0):
    marginal = share * (1 - share) ** installed_caches
    saving = external_mb * marginal * fee
    # Published demand is half in each town. Assume no working backup during
    # crossing outages, so west-sourced cache traffic loses east home income.
    exposure = external_mb * marginal * .5 * min(outage_s / duration_s, 1)
    return {'fee_saving': saving, 'east_home_income_at_risk': exposure,
            'conditional_low': saving - exposure, 'conditional_high': saving,
            'marginal_share': marginal}


def summarize_replay(path, as_id, rules, readings):
    exported = export_path(path)
    digest = hashlib.sha256(Path(__file__).read_bytes() + str(exported).encode()
                            + Path(readings).read_bytes() + json.dumps(rules, sort_keys=True).encode()).hexdigest()
    cache = CACHE / f'{digest}-{as_id}.json'
    if cache.exists():
        return json.loads(cache.read_text())
    owners, links, ports, packets, candidates = {}, {}, {}, {}, {}
    external, delivered = set(), set()
    external_bytes = defaultdict(int)
    tier_home = defaultdict(int)
    cost_home = defaultdict(int)
    dropped, failures, opened = [], [], {}
    classifier = CostDropClassifier()
    border_egress = []
    summary = None
    with exported.open() as handle:
        for line in handle:
            row = json.loads(line)
            if 'summary' in row:
                summary = row['summary']; continue
            at = row['at_ns'] / 1e9
            kind, e = next(iter(row['event'].items()))
            if kind == 'SwitchAdded': owners[e['id']] = e['owner']
            elif kind == 'LinkAdded':
                links[e['id']] = e
                for side, other in [('a', 'b'), ('b', 'a')]:
                    if 'Switch' in e[side]:
                        ports[(e[side]['Switch'], e[side + '_port'])] = e[other]
            elif kind in ('ProgramInstalled', 'TableEntryInstalled', 'TableEntryDeleted'):
                classifier.update(kind, e)
            elif kind == 'PacketIngress':
                p = e['packet']; pid = p['id']; packets.setdefault(pid, p)
                if p['kind'] != 0: continue
                src, dst = endpoint(p['ip_src']), endpoint(p['ip_dst'])
                origin = ports.get((e['switch'], e['port']), {})
                from_tier = owners.get(origin.get('Switch')) == 100
                if from_tier and owners.get(e['switch']) == as_id:
                    if dst and dst[0] == as_id and dst[2] == 'home':
                        if (p['ip_src'] >> 16) & 255 == 250 and dst[1] in ('Web', 'Video'):
                            external.add(pid)
                            external_bytes[dst[1]] += p['size_bytes']
                        elif src and src[2] == 'home' and src[1] in ('Web', 'Video'):
                            tier_home[src[0]] += p['size_bytes']
                candidate = classifier.candidate(e)
                candidates[(e['switch'], pid)] = (at, candidate)
            elif kind == 'PacketEgress':
                l = links[e['link']]
                sides = [owners.get(l[x].get('Switch')) for x in ('a', 'b')]
                if as_id in sides and any(x not in (None, as_id) for x in sides):
                    border_egress.append((e['packet_id'], e['size_bytes']))
            elif kind == 'PacketDelivered': delivered.add(e['packet_id'])
            elif kind == 'PacketDropped':
                pid = e['packet_id']; p = packets.get(pid)
                switch = e.get('at', {}).get('Switch')
                if not p or p['kind'] != 0 or owners.get(switch) != as_id: continue
                src, dst = endpoint(p['ip_src']), endpoint(p['ip_dst'])
                own_homes = sum(bool(x and x[0] == as_id and x[2] == 'home') for x in (src, dst))
                c = src[1] if src else dst[1] if dst else None
                dropped.append((at, pid, c, own_homes, p['size_bytes']))
                candidate = candidates.pop((switch, pid), None)
                if (candidate and candidate[0] == at and candidate[1] in ('Web', 'Video')
                        and e['reason'] == 'Policy' and src and dst
                        and src[0] == as_id and src[2] == dst[2] == 'home' and dst[0] != as_id):
                    cost_home[dst[0]] += p['size_bytes']
            elif kind == 'LinkFailed': opened[e['id']] = at
            elif kind == 'LinkRestored' and e['id'] in opened:
                failures.append((e['id'], opened.pop(e['id']), at))
    if not summary: raise ValueError('Incomplete replay export')
    duration = meter_duration(readings)
    if not duration: raise ValueError('Missing complete meter duration')
    scales = {l['config']['bandwidth_bps'] / (rules['network']['tier1_link']['capacity_mbps'] * 1e6)
              for l in links.values()
              if {owners.get(l[x].get('Switch')) for x in ('a', 'b')} == {as_id, 100}}
    if len(scales) != 1 or min(scales) <= 0: raise ValueError('Ambiguous billing scale')
    scale = next(iter(scales)); mb = 8 / 1e6 / scale
    meter_mb = sum(r.mb for r in inputs.load_readings(readings))
    border_bytes = sum(size for pid, size in border_egress if packets.get(pid, {}).get('kind') == 0)
    error = abs(border_bytes * mb - meter_mb) / max(1, meter_mb)
    if error > .01: raise ValueError(f'Replay/meter reconciliation differs by {error:.1%}')
    failures.extend((i, t, duration) for i, t in opened.items())
    own_failures = []
    crossing_s = 0
    for i, start, stop in failures:
        l = links[i]
        if not any(owners.get(l[x].get('Switch')) == as_id for x in ('a', 'b')): continue
        crossing = {l[x].get('Switch') for x in ('a', 'b')} == {as_id * 10 + 1, as_id * 10 + 2}
        if crossing: crossing_s += stop - start
        own_failures.append({'link': i, 'start': start, 'stop': stop, 'crossing': crossing,
                             'crew_start': start + (stop-start)*rules['hardware']['repair_crew']['outage_factor']})
    prices = {c['name']: c['home_price_per_mb'] for c in rules['classes']}
    seen = set(); crew_home = 0
    for at, pid, c, n, size in dropped:
        if pid not in seen and any(f['crew_start'] <= at < f['stop'] for f in own_failures):
            seen.add(pid); crew_home += size * mb * n * prices.get(c, 0)
    result = {'duration_s': duration, 'mb_scale': scale, 'meter_difference_fraction': error,
              'external_mb': sum(external_bytes.values()) * mb,
              'external_by_class_mb': {c: b*mb for c,b in external_bytes.items()},
              'external_delivered_mb': sum(packets[p]['size_bytes'] for p in external & delivered)*mb,
              'cost_drop_home_mb': {str(a): b*mb for a,b in cost_home.items()},
              'tier1_incoming_home_mb': {str(a): b*mb for a,b in tier_home.items()},
              'failures': own_failures, 'crossing_outage_s': crossing_s,
              'crew_recovery_window_dropped_home_value': crew_home}
    CACHE.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps(result))
    return result


def world_analysis(files, world, rules, replay_roots):
    s = inputs.load_statement(files.statement)
    source = find_replay(files.world, files.round, [files.statement.parent, *replay_roots])
    if source is None or files.readings is None: raise ValueError('Replay and readings are required')
    r = summarize_replay(source, s['as_id'], rules, files.readings)
    readings = inputs.load_readings(files.readings)
    duration = r['duration_s']
    fee = rules['tier1_fee_per_mb']; share = rules['hardware']['cdn_cache']['share']
    installed = [h for h in world.get('hardware', []) if h.get('state', '').startswith('installed')]
    # Round 3 predates Auction 2: these are first-unit counterfactuals on R3,
    # not an assertion that a current inventory is the historical inventory.
    cache = cache_value(r['external_mb'], share, fee, r['crossing_outage_s'], duration)
    second = cache_value(r['external_mb'], share, fee, r['crossing_outage_s'], duration, 1)
    expected_cache_mb = sum(rules['traffic']['external'].values()) * duration * share
    sector = world['seat']['sector']; count = rules['world']['ixps']
    links = []
    for hub, ixp in [('west', sector), ('east', (sector+1) % count)]:
        far = (ixp + count//2) % count
        partners = [m for m in world['map'] if m['sector'] in (far, (far-1)%count)]
        dropped = sum(r['cost_drop_home_mb'].get(str(m['as_id']), 0) for m in partners)
        incoming = sum(r['tier1_incoming_home_mb'].get(str(m['as_id']), 0) for m in partners)
        # Counterfactual: every far endpoint peers, the new routes win, and
        # every cost-dropped home packet arrives on time. No upstream fee
        # savings, company gain, or speculative missing inbound volume added.
        links.append({'hub': hub, 'far_ixp': far, 'partners': partners,
                      'recoverable_outbound_home_mb': dropped, 'incoming_tier1_home_mb': incoming,
                      'conditional_home_fee_gain': dropped + incoming*fee})
    for l in links:
        l['trading'] = {}
        for kind in ('microwave', 'ordinary'):
            # Trading endpoints attach at west hubs, not home access links.
            # Nominal propagation includes both 0.1ms app links (R3 replay);
            # queueing/serialization are extra and reverse routing is unknown.
            reachable = sum(rules['hardware']['cross_ring'][kind]['latency_ms']
                            + rules['network']['ixp_port']['latency_ms'] + .2
                            + (rules['network']['crossing']['latency_ms'] if l['hub'] == 'east' else 0)
                            + (rules['network']['crossing']['latency_ms'] if m['sector'] != l['far_ixp'] else 0)
                            < classes_target(rules, 'Trading') for m in l['partners'])
            l['trading'][kind] = {'nominal_under_30ms_destinations': reachable,
                                 'max_new_q': reachable / (rules['world']['ases_per_world']-rules['world']['ases_per_sector']),
                                 'conditional_company_gain': company_gain(s, 'Jane Street',
                                     next(c['company_contract_per_sector'] for c in rules['classes'] if c['name']=='Trading'),
                                     reachable/(rules['world']['ases_per_world']-rules['world']['ases_per_sector']))}
    classes = {c['name']:c for c in rules['classes']}
    missing_home = {c:max(0, s['offered_mb'].get(c,0)-s['on_time_mb'].get(c,0))*x['home_price_per_mb']
                    for c,x in classes.items()}
    calls_late = sum(x.late_mb for x in readings if x.class_name=='Calls')
    calls_missing = missing_home['Calls']
    company_headroom = {c['company']: company_gain(s,c['company'],c['company_contract_per_sector'],1)
                        for c in rules['classes']}
    at_ixps = []
    for ixp in [sector, (sector+1)%count]:
        at_ixps.append({'ixp':ixp, 'candidates':[m for m in world['map']
            if m['as_id'] != s['as_id'] and m['sector'] in (ixp, (ixp-1)%count)]})
    return {'world':files.world, 'round':files.round, 'as_id':s['as_id'], 'utility':s['utility'],
            'tier1_fee':s['tier1_fee'], 'statement':str(files.statement), 'replay':str(source),
            'replay_sha256':hashlib.sha256(source.read_bytes()).hexdigest(), 'observed':r,
            'cache':cache, 'second_cache':second, 'expected_cache_mb':expected_cache_mb,
            'shared_cache_ixps':at_ixps, 'cross_ring':links,
            'calls_missing_income':calls_missing, 'calls_late_meter_mb':calls_late,
            'low_latency_home_ceiling': min(calls_missing,calls_late*classes['Calls']['home_price_per_mb'])
                + sum(min(missing_home[c],sum(x.late_mb for x in readings if x.class_name==c)*classes[c]['home_price_per_mb']) for c in ('Web','Video')),
            'company_headroom':company_headroom, 'paid_to':s['paid_to'], 'paid_by':s['paid_by'],
            'already_has_crew':any(h['key']=='repair_crew' for h in installed),
            'warnings': [f"{c}: recorded q={q:.6f} is outside [0,1]; no q-based gain calculated."
                         for c,q in s['q'].items() if not 0 <= q <= 1]}


def classes_target(rules, name):
    return next(c['target_ms'] for c in rules['classes'] if c['name'] == name)


def build(roots, replay_roots=()):
    roots = [Path(p) for p in roots]
    state_path = next((p/'state.json' for p in roots if (p/'state.json').exists()),None)
    state = json.loads(state_path.read_text()) if state_path else {}
    rules = json.loads((ROOT/'rules.json').read_text())
    latest = {}
    for f in inputs.find_rounds(roots):
        if f.world not in latest or f.round > latest[f.world].round: latest[f.world] = f
    worlds = []
    for w, files in sorted(latest.items()):
        try: worlds.append(world_analysis(files,state['worlds'][str(w)],rules,replay_roots))
        except (KeyError,ValueError,OSError,TypeError) as e: worlds.append({'world':w,'error':str(e)})
    return {'as_of':state.get('as_of'), 'rules_provisional':rules['provisional'],
            'rules_sha256':hashlib.sha256((ROOT/'rules.json').read_bytes()).hexdigest(),
            'basis':'Latest downloaded round per world; conditional scenarios, not replayed counterfactuals or future utility predictions.',
            'rounds_remaining':max(0, rules['scoring']['rounds_counted']-state.get('next_round',{}).get('n',4)+1),
            'worlds':worlds}
