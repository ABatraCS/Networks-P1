#!/usr/bin/env python3
"""Counterfactual simulator for our four A4 worlds.

    python3 tools/cfsim/cfsim.py infer    --world 3 --round 6            # data -> assumptions JSON (editable)
    python3 tools/cfsim/cfsim.py run      tools/cfsim/assumptions/w3-r6.json [--overlay V.json] [--seeds 1,2,3]
    python3 tools/cfsim/cfsim.py diff     tools/cfsim/assumptions/w3-r7.json --overlay V.json [--overlay2 W.json]
    python3 tools/cfsim/cfsim.py validate tools/cfsim/assumptions/w3-r6.json   # vs runs/statement/readings/border R6

Everything the game hides from us (other teams' deals, programs, most failures) is an assumption in the
JSON file, each with a `source`. See a4-notes/counterfactual-sim.md. Reads only local files; never the website.
"""
import argparse
import concurrent.futures as cf
import copy
import csv
import hashlib
import importlib.util
import json
import math
import os
import random
import re
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / 'tools/cfsim'
SIM = ROOT / 'target/release/competitive_net_sim'
BASE = ROOT / 'worlds/practice/full.toml'
STARTER = ROOT / 'examples/a4_starter/target/wasm32-unknown-unknown/release/a4_starter.wasm'
TIER1 = ROOT / 'examples/a4_tier1/target/wasm32-unknown-unknown/release/a4_tier1.wasm'
PEERING = ROOT / 'examples/agreements/peering/target/wasm32-unknown-unknown/release/agreement_peering.wasm'
DIARY = ROOT / 'tools/a4_replay/target/release/a4_diary'
TRAFFIC = ROOT / 'tools/a4_replay/target/release/a4_traffic'
CACHE = ROOT / 'target/cfsim-cache'
OUT = ROOT / 'target/cfsim-runs'
RULES = json.load(open(ROOT / 'rules.json'))
MB_SCALE = 0.1
CLASSES = {1: 'Web', 2: 'Video', 3: 'Calls', 4: 'Trading'}
BYTES_PER_MB = 125000.0

_spec = importlib.util.spec_from_file_location('try_hardware', ROOT / 'tools/try-hardware.py')
TH = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(TH)


# ----------------------------------------------------------------------------- topology
def sector(a):
    return (a - 1) // 4


def slot(a):
    return (a - 1) % 4


def hub_at(a, ixp):
    s = sector(a)
    if ixp == s:
        return 10 * a + 1
    if ixp == (s + 1) % 8:
        return 10 * a + 2
    return None


def ixps_of(a):
    return {sector(a), (sector(a) + 1) % 8}


def hubs_at_ixp(j):
    j %= 8
    return [10 * b + 1 for b in range(4 * j + 1, 4 * j + 5)] + \
           [10 * b + 2 for b in range(4 * ((j - 1) % 8) + 1, 4 * ((j - 1) % 8) + 5)]


def pass_mate(a):
    return a + 1 if slot(a) in (0, 2) else a - 1


def owner(switch):
    return 100 if switch == 1000 else switch // 10


def adjacent(a, b, hardware):
    """IXPs (or far ports) at which ASes a and b can interconnect, given cross-ring hardware."""
    pa, pb = set(ixps_of(a)), set(ixps_of(b))
    for h in hardware:
        if h['key'].startswith('cross_ring') or h['key'] == 'consortium':
            if h['as'] == a and h.get('far') is not None:
                pa.add(h['far'])
            if h['as'] == b and h.get('far') is not None:
                pb.add(h['far'])
    return sorted(pa & pb)


# ----------------------------------------------------------------------------- sources
def load_state(path):
    return json.load(open(path))


def seats_from_state(state, world):
    return {m['as_id']: {'team': m['team'], 'ai': m.get('ai', False)} for m in state['worlds'][str(world)]['map']}


def map_hardware(world):
    """Every AS's hardware from the saved Worlds page (runs/NetworkArena Grid · Worlds*.html)."""
    import glob
    for f in sorted(glob.glob(str(ROOT / 'runs/NetworkArena Grid · Worlds*.html'))):
        t = open(f).read()
        m = re.search(r'<script type="application/json" id="mapdata">(.*?)</script>', t, re.S)
        if not m:
            continue
        d = json.loads(m.group(1))
        if d['world'] == world:
            return d['hardware'], f, os.path.getmtime(f)
    return [], None, None


def decode_diary(world, rnd):
    log = ROOT / f'runs/log-w{world}-r{rnd}.log'
    out = CACHE / f'diary-w{world}-r{rnd}'
    if not log.exists():
        return None
    if not (out / 'routes_offered.csv').exists():
        out.mkdir(parents=True, exist_ok=True)
        subprocess.run([str(DIARY), '--log', str(log), '--out', str(out)], check=True, capture_output=True)
    return out


def replay_topology(world, rnd):
    """Link failures and link list touching our switches, from the round's replay (if downloaded)."""
    rep = ROOT / f'runs/replay-w{world}-r{rnd}.simlog'
    if not rep.exists():
        return None
    js = CACHE / f'rep-w{world}-r{rnd}.events.json'
    if js.exists():
        res = json.load(open(js))
        res['links'] = {int(k): v for k, v in res['links'].items()}
        return res
    CACHE.mkdir(parents=True, exist_ok=True)
    tmp = CACHE / f'rep-w{world}-r{rnd}.jsonl'
    subprocess.run([str(TRAFFIC), '--replay', str(rep), '--out', str(tmp)], check=True, capture_output=True)
    links, events = {}, []
    with open(tmp) as fh:
        for line in fh:
            if 'Packet' in line[:60] or 'Table' in line[:60]:
                continue
            d = json.loads(line)
            e = d.get('event')
            if not isinstance(e, dict):
                continue
            k = next(iter(e))
            x = e[k]
            if k == 'LinkAdded':
                nm = lambda s: list(s.values())[0]
                links[x['id']] = [nm(x['a']), nm(x['b'])]
            elif k in ('LinkFailed', 'LinkRestored'):
                events.append([d['at_ns'] / 1e6, k, x['id']])
    os.remove(tmp)
    res = {'links': links, 'events': events, 'source': str(rep.relative_to(ROOT))}
    json.dump(res, open(js, 'w'))
    return res


def our_outages(world, rnd, us):
    """(a_switch, b_switch, down_ms, up_ms, source) for links of ours that failed, from replay or diary."""
    topo = replay_topology(world, rnd)
    out = []
    if topo is not None:
        openf = {}
        for t, k, lid in topo['events']:
            a, b = topo['links'][lid]
            if k == 'LinkFailed':
                openf[lid] = (t, a, b)
            elif lid in openf:
                t0, a, b = openf.pop(lid)
                out.append((a, b, round(t0), round(t), 'replay ' + topo['source']))
        for lid, (t0, a, b) in openf.items():
            out.append((a, b, round(t0), 10000, 'replay (no restore)'))
        return out, 'replay'
    d = decode_diary(world, rnd)
    if d is None:
        return [], 'none'
    ports = {}
    for r in csv.DictReader(open(d / 'ports.csv')):
        ports[(int(r['border_switch']), int(r['port']))] = int(r['peer_as'])
    downs, last_t = {}, 0
    for r in csv.DictReader(open(d / 'diary.csv')):
        last_t = max(last_t, int(r['t_ms']))
        if r['record'] != 'link' or r['origin']:
            continue
        key = (int(r['switch']), int(r['port']))
        if r['state'] == 'down':
            downs[key] = int(r['t_ms'])
        elif key in downs:
            out.append(key + (downs.pop(key), int(r['t_ms']), 'diary (hello-detected)'))
    res = []
    for sw, port, t0, t1, src in out:
        if port == 1:  # hub port 1 is the crossing
            res.append((10 * us + 1, 10 * us + 2, t0, t1, src))
        elif (sw, port) in ports and ports[(sw, port)] != 100:
            peer = ports[(sw, port)]
            ixp = [j for j in ixps_of(us) if hub_at(us, j) == sw]
            ph = hub_at(peer, ixp[0]) if ixp else None
            if ph:
                res.append((sw, ph, t0, t1, src))
    return res, f'diary (log covers to {last_t} ms)'


# ----------------------------------------------------------------------------- inference
def team_as(seats):
    return {v['team']: a for a, v in seats.items()}


def settle_model(f):
    terms = {t[0]: float(t[2]) for t in f['terms']}
    units = {t[0]: t[1] for t in f['terms']}
    if not terms:
        return {'model': 'none'}
    if 'cache_mb' in terms:
        return {'model': 'cache_access', 'price': terms['price'], 'cache_mb': terms['cache_mb']}
    if any(k.startswith('price_') for k in terms):
        return {'model': 'backup', **{k: v for k, v in terms.items() if k.startswith('price_')}}
    m = {'model': 'transit_on_time' if 'on time' in units.get('price', '') else 'transit',
         'price': terms.get('price', 0.0), 'free_mb': terms.get('free_mb', terms.get('allowance', 0.0))}
    if 'min_on_time' in terms:
        m.update(min_on_time=terms['min_on_time'], refund=terms.get('refund', 0.0))
    return m


def in_force(f, rnd):
    inf = f.get('in_force')
    if not inf or f['status'] != 'signed' or not f['links']:
        return None
    s, e = inf
    if s <= rnd <= e:
        return 'signed for this round'
    if rnd > e and not f.get('renewal_declined_by') and f['status'] == 'signed':
        return f'assumed renewed (in_force {s}-{e}, no decline recorded)'
    return None


def infer(world, rnd, state_path, extra_path=None, us_program=None):
    state = load_state(state_path)
    seats = seats_from_state(state, world)
    t2a = team_as(seats)
    us = state['worlds'][str(world)]['seat']['as_id']
    a = {'world': world, 'round': rnd, 'us': us,
         'generated_from': {'state': str(state_path), 'state_as_of': state['as_of']},
         'seats': {str(k): v for k, v in sorted(seats.items())},
         'programs': {'default': str(STARTER.relative_to(ROOT)),
                      str(us): us_program or 'tools/cfsim/wasm/r6-switch-5a26710c.wasm'},
         'others_default': 'peer_shared_ixp',
         'others_default_choices': ['none', 'peer_shared_ixp'],
         'hardware': [], 'agreements': [], 'inferred_agreements': [], 'failures': {}, 'notes': []}
    # Hardware: every AS's from the saved map; our shared cache partners from state.
    hw, src, mtime = map_hardware(world)
    mine = state['worlds'][str(world)]['hardware']
    our_caches = [m for m in mine if m['key'] == 'shared_cache' and m['state'].startswith('installed')]
    for h in hw:
        e = {'as': h['as_id'], 'key': h['key'], 'source': f'map {Path(src).name} (saved before R6 cutoff)'}
        if 'ixp' in h:
            e.update(ixp=h['ixp'], far=h['far'])
        if h['key'] == 'shared_cache':
            if h['as_id'] == us and our_caches:
                # one map row per cache: pair the n-th map row with the n-th installed cache in the state
                m = our_caches.pop(0)
                e['partners'] = sorted(t2a[p] for p in m.get('partners', []) if p in t2a)
                e['source'] += f'; partners from state hardware #{m["id"]} ({m["state"]})'
            else:
                e['partners'] = []
                e['note'] = 'partners unknown: modelled as a cache for the owner only'
        if h['key'] == 'private_interconnect':
            e['note'] = 'partner unknown: not modelled'
        if h['key'] == 'upgrades.buffer':
            e['note'] = 'which switch is unknown: applied to both hubs'
        a['hardware'].append(e)
    a['hardware_since_filter'] = 'items with since <= round are used'
    # Our agreements.
    for f in sorted(state['agreement_files'], key=lambda f: f['id']):
        if f['world'] != world:
            continue
        why = in_force(f, rnd)
        if not why:
            continue
        names = {w: p['team'] for w, p in zip(f['parties_as_written'], f['parties'])}
        links = []
        for x, y, kind in f['links']:
            links.append([t2a[names.get(x, x)], t2a[names.get(y, y)], kind])
        a['agreements'].append({'id': f['id'], 'links': links, 'cap': f['cap'], 'settle': settle_model(f),
                                'terms_raw': f['terms'], 'file': f['file'],
                                'source': f'state agreement_files #{f["id"]}: {why}'})
    # Other teams' deals inferred from the AS paths our switches logged.
    d = decode_diary(world, rnd if (ROOT / f'runs/log-w{world}-r{rnd}.log').exists() else rnd - 1)
    seen = {}
    if d:
        for r in csv.DictReader(open(d / 'routes_offered.csv')):
            path = [int(x) for x in r['as_path'].split()]
            rel = r['rel']
            if rel in ('tier1', 'backup') or len(path) < 2:
                continue
            for i in range(len(path) - 1):
                x, y = path[i], path[i + 1]
                if us in (x, y) or x == 100 or y == 100:
                    continue
                if i == 0 and rel == 'provider':
                    lab, conf = 'peer', 'link exists; label unknown (learned via our provider) -> peer assumed'
                else:
                    lab, conf = 'transit', f'{y} buys transit from {x} (a {rel} announced it to us; usual rule)'
                key = (y, x) if lab == 'transit' else tuple(sorted((x, y)))
                if key in seen:
                    continue
                seen[key] = 1
                links = [[y, x, 'transit']] if lab == 'transit' else [[x, y, 'peer']]
                a['inferred_agreements'].append({'links': links, 'confidence': conf,
                                                 'source': f'diary {d.name} routes_offered path {r["as_path"]}'})
    # Failures of our own links.
    outs, how = our_outages(world, rnd, us) if (ROOT / f'runs/log-w{world}-r{rnd}.log').exists() else ([], 'none')
    obs = [{'link': [x, y], 'down_ms': t0, 'up_ms': t1, 'source': s} for x, y, t0, t1, s in outs]
    # A neighbour whose own traffic came back to it through us ('returned' > 0 in an epoch) had its crossing
    # down in that epoch. The time inside the 5 s epoch is unknown: assumed a pass failure (2.7 s, halved with a
    # repair crew) centred in the epoch, which also takes down its pass-mate's crossing.
    rp = ROOT / f'runs/readings-w{world}-r{rnd}.csv'
    crew = {h['as'] for h in a['hardware'] if h['key'] == 'repair_crew'}
    if rp.exists():
        ev = defaultdict(int)
        for r in csv.DictReader(open(rp)):
            if int(r['to']) == us and int(r['returned']) > 0:
                ev[(int(r['from']), int(r['epoch']))] += int(r['returned'])
        for (x, e), b in sorted(ev.items()):
            d = int(2700 * (0.5 if x in crew else 1))
            t0 = e * 5000 + (5000 - d) // 2
            obs.append({'link': [10 * x + 1, 10 * x + 2], 'down_ms': t0, 'up_ms': t0 + d,
                        'source': f'readings: {b / BYTES_PER_MB:.1f} Mb of AS{x} returned through us in epoch {e}; '
                                  'timing assumed (centred), pass failure assumed', 'pass': True})
    if (ROOT / f'runs/log-w{world}-r{rnd}.log').exists():
        a['failures'] = {'mode': 'observed+storm', 'observed_source': how, 'observed': obs, 'expand': True,
                         'storm_includes_us': False,
                         '_doc': 'observed: our own outages (replay/diary) and neighbours whose traffic came back '
                                 'through us; storm: a seeded sample in the game\'s failure shape for everyone else'}
    else:
        a['failures'] = {'mode': 'storm', 'observed_source': 'none: future round', 'observed': [], 'expand': True,
                         'storm_includes_us': True,
                         '_doc': 'future round: a seeded sample in the game\'s failure shape (6-7 passes 2.7 s, one '
                                 'IXP port and one crossing 3 s), us included; each seed draws its own'}
    if extra_path:
        ex = json.load(open(extra_path)).get(f'w{world}', {})
        for h in ex.get('hardware', []):
            h = dict(h)
            if 'team' in h:
                h['as'] = t2a[h.pop('team')]
            if h.get('since', 0) <= rnd:
                a['hardware'].append(h)
        for g in ex.get('other_agreements', []):
            ta, tb = t2a.get(g['a']), t2a.get(g['b'])
            if ta is None or tb is None:
                a['notes'].append(f'unknown team in {g}')
                continue
            if rnd < g['rounds'][0] or rnd > g['rounds'][1]:
                continue
            a['inferred_agreements'].append({'links': [[ta, tb, g.get('label', 'peer')]],
                                             'confidence': 'pair and rounds from the ledger; label/terms unknown',
                                             'source': g['source']})
    # Real statement for score.
    st = ROOT / f'runs/statement-w{world}-r{rnd}.json'
    ref = st if st.exists() else ROOT / f'runs/statement-w{world}-r{rnd - 1}.json'
    if ref.exists():
        s = json.load(open(ref))
        a['score_ref'] = {'floor': s.get('floor'), 'par': s.get('par'), 'source': str(ref.relative_to(ROOT)) +
                          ('' if ref == st else ' (previous round: this round has no statement yet)')}
    return a


# ----------------------------------------------------------------------------- overlays
def apply_overlay(a, ov):
    a = copy.deepcopy(a)
    if not ov:
        return a
    if 'program_us' in ov:
        a['programs'][str(a['us'])] = ov['program_us']
    a['programs'].update(ov.get('programs', {}))
    if 'others_default' in ov:
        a['others_default'] = ov['others_default']
    if ov.get('drop_agreements_all'):
        a['agreements'] = []
    drop = set(ov.get('drop_agreements', []))
    a['agreements'] = [g for g in a['agreements'] if g.get('id') not in drop]
    for r in ov.get('relabel', []):
        for g in a['agreements']:
            if g.get('id') == r['id']:
                g['links'] = r['links']
    a['agreements'] += ov.get('add_agreements', [])
    a['inferred_agreements'] += ov.get('add_other_agreements', [])
    if ov.get('drop_inferred'):
        a['inferred_agreements'] = []
    a['hardware'] += ov.get('add_hardware', [])
    dh = ov.get('drop_hardware', [])
    a['hardware'] = [h for h in a['hardware'] if not any(h['as'] == d['as'] and h['key'] == d['key'] for d in dh)]
    if 'failures' in ov:
        a['failures'].update(ov['failures'])
    a['overlay'] = ov.get('label', 'overlay')
    return a


# ----------------------------------------------------------------------------- build
def _set_field(lines, key, value):
    return [re.sub(rf'^(\s*{key}\s*=\s*).*$', lambda m: f'{m.group(1)}{value}', ln) for ln in lines]


def edit_links(text, fn):
    out = []
    for h, lines in TH.blocks(text):
        if h == 'link':
            a, b = int(TH.field(lines, 'a')), int(TH.field(lines, 'b'))
            lines = fn(a, b, lines)
        out.extend(lines)
    return '\n'.join(out) + '\n'


def drop_empty_apps(text):
    """Clean up after try-hardware's add_cache when an AS gets two caches: a second cache for the same homes
    leaves the first one's remainder source with no homes (removed), and two caches can pick the same cache
    prefix (moved to a free /24 in 10.a.64-199)."""
    empty = {TH.field(ls, 'id') for h, ls in TH.blocks(text) if h == 'a4.app' and TH.field(ls, 'to') == '[]'}
    used = {TH.field(ls, 'prefix') for h, ls in TH.blocks(text) if h == 'app'}
    seen, out = set(), []
    for h, lines in TH.blocks(text):
        if h in ('a4.app', 'app') and TH.field(lines, 'id') in empty:
            continue
        if h == 'app':
            pre = TH.field(lines, 'prefix')
            if pre in seen:
                o = pre.strip('"').split('.')
                for third in range(64, 200):
                    cand = f'"{o[0]}.{o[1]}.{third}.0/24"'
                    if cand not in used:
                        break
                used.add(cand)
                lines = _set_field(lines, 'prefix', cand)
                pre = cand
            seen.add(pre)
        out.extend(lines)
    return '\n'.join(out) + '\n'


def insert_before_a4(text, chunk):
    i = text.index('\n[a4]')
    return text[:i] + '\n' + chunk + '\n' + text[i:]


def build(a, seed, out_dir):
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    text = BASE.read_text()
    text = text.replace('seed = 0', f'seed = {seed}', 1)
    text = text.replace(
        '"../../examples/a4_tier1/target/wasm32-unknown-unknown/release/a4_tier1.wasm"', json.dumps(str(TIER1)))
    rnd = a['round']
    hw = [h for h in a['hardware'] if h.get('since', 0) <= rnd and not h.get('disabled')]
    # programs
    out = []
    for h, lines in TH.blocks(text):
        if h == 'a4.as':
            asid = TH.field(lines, 'id')
            prog = a['programs'].get(asid, a['programs']['default'])
            lines = _set_field(lines, 'program', json.dumps(str((ROOT / prog).resolve())))
            if any(x['as'] == int(asid) and x['key'] == 'upgrades.program_memory' for x in hw):
                lines = lines + ['memory_bytes = 268435456']
        out.extend(lines)
    text = '\n'.join(out) + '\n'
    up = RULES['hardware']
    # capacity / latency edits
    for h in hw:
        x, k = h['as'], h['key']
        if k == 'second_cable':
            add = up['second_cable']['capacity_mbps'] * MB_SCALE
            text = edit_links(text, lambda p, q, ls, x=x, add=add: _set_field(
                ls, 'capacity_mbps', f"{float(TH.field(ls, 'capacity_mbps')) + add:g}")
                if {p, q} == {10 * x + 1, 10 * x + 2} else ls)
        elif k == 'low_latency_access':
            text = TH.low_latency(text, x, up['low_latency_access']['latency_ms'])
        elif k == 'upgrades.buffer':
            pass  # handled on [[switch]] below
        elif k == 'cdn_cache':
            text = drop_empty_apps(TH.add_cache(text, x, up['cdn_cache']['share']))
        elif k == 'shared_cache':
            text = drop_empty_apps(TH.add_cache(text, x, up['shared_cache']['share'], h.get('partners', [])))
    # buffer upgrades
    buf = {x['as'] for x in hw if x['key'] == 'upgrades.buffer'}
    if buf:
        out = []
        for h, lines in TH.blocks(text):
            if h == 'switch' and int(TH.field(lines, 'as_id')) in buf and int(TH.field(lines, 'id')) % 10 in (1, 2):
                lines = lines[:3] + [f'queue_capacity_bytes = {12500 + up["upgrades"]["buffer_bytes_per_port"]}'] + lines[3:]
            out.extend(lines)
        text = '\n'.join(out) + '\n'
    # links across the ring
    used = set()
    chunk = []
    for h in hw:
        if not (h['key'].startswith('cross_ring') or h['key'] == 'consortium'):
            continue
        x = h['as']
        hub = hub_at(x, h['ixp'])
        sw = 10 * x + 5
        while sw in used:
            sw += 1
        used.add(sw)
        kind = 'microwave' if 'microwave' in h['key'] else 'ordinary'
        spec = up['cross_ring'][kind]
        h['_switch'] = sw
        chunk += ['[[switch]]', f'id = {sw}', f'as_id = {x}', '',
                  '[[link]]', f'a = {hub}', f'b = {sw}', f'capacity_mbps = {spec["capacity_mbps"] * MB_SCALE:g}',
                  f'latency_us = {int(spec["latency_ms"] * 1000)}', '']
        for far in hubs_at_ixp(h['far']):
            if owner(far) == x:
                continue
            chunk += ['[[link]]', f'a = {sw}', f'b = {far}',
                      f'capacity_mbps = {up["cross_ring"]["far_port_mbps"] * MB_SCALE:g}', 'latency_us = 1000', '']
    if chunk:
        text = insert_before_a4(text, '\n'.join(chunk))
    # agreements: ours (by id, as the game orders them), then other teams' assumed ones
    pairs_ours = set()
    lines = []

    def agreement(links):
        parties = sorted({p for l in links for p in l[:2]})
        return ['', '[[a4.agreement]]', f'parties = {json.dumps(parties)}',
                f'links = {json.dumps([[l[0], l[1], l[2]] for l in links])}',
                f'program = {json.dumps(str(PEERING))}', 'terms = { }', f'caps = {json.dumps([0] * len(parties))}']

    for g in sorted(a['agreements'], key=lambda g: g.get('id', 10 ** 9)):
        if g.get('disabled'):
            continue
        lines += agreement(g['links'])
        for l in g['links']:
            pairs_ours.add(tuple(sorted(l[:2])))
    others = set()
    for g in a['inferred_agreements']:
        if g.get('disabled'):
            continue
        ok = all(adjacent(l[0], l[1], hw) for l in g['links'])
        if not ok:
            g['_skipped'] = 'not adjacent in the modelled hardware'
            continue
        key = tuple(sorted(g['links'][0][:2]))
        if key in pairs_ours or key in others:
            continue
        others.add(key)
        lines += agreement(g['links'])
    if a['others_default'] == 'peer_shared_ixp':
        n = [x for x in range(1, 33)]
        for i in n:
            for j in n:
                iso = set(a.get('others_isolated', []))
                same_sector = sector(i) == sector(j)
                if i < j and a['us'] not in (i, j) and (i, j) not in others and adjacent(i, j, hw) \
                        and ((i not in iso and j not in iso) or same_sector):
                    lines += agreement([[i, j, 'peer']])
    text += '\n'.join(lines) + '\n'
    world_path = out_dir / 'world.toml'
    world_path.write_text(text)
    fail_path = out_dir / 'failures.toml'
    fail_path.write_text(failures_toml(a, hw, seed))
    return world_path, fail_path


def ixp_links_of_hub(h, hw_switches):
    """All IXP (and far-port) links of hub h in the base map plus cross-ring far ports."""
    j = None
    a = owner(h)
    for x in ixps_of(a):
        if hub_at(a, x) == h:
            j = x
    res = [(h, o) for o in hubs_at_ixp(j) if owner(o) != a]
    res += [(sw, h) for sw, far in hw_switches if far == j and owner(sw) != a]
    return res


def failures_toml(a, hw, seed):
    f = a['failures']
    crew = {h['as'] for h in hw if h['key'] == 'repair_crew'}
    hw_switches = [(h['_switch'], h['far']) for h in hw if '_switch' in h]
    rows = []
    us = a['us']
    if f.get('mode') in ('observed', 'observed+storm'):
        for o in f.get('observed', []):
            x, y = o['link']
            t0, t1 = o['down_ms'], o['up_ms']
            rows.append((x, y, t0, t1))
            if not f.get('expand'):
                continue
            ox, oy = owner(x), owner(y)
            if o.get('pass') and f.get('expand'):
                m = pass_mate(ox)
                rows.append((10 * m + 1, 10 * m + 2, t0, int(t0 + 2700 * (0.5 if m in crew else 1))))
                continue
            if {x, y} == {10 * us + 1, 10 * us + 2}:
                # our crossing: a pass failure (2.7 s) also takes the pass-mate's crossing; a lone crossing is 3 s
                full = (t1 - t0) * (2 if us in crew else 1)
                if abs(full - 2700) < 250:
                    m = pass_mate(us)
                    d = 2700 * (0.5 if m in crew else 1)
                    rows.append((10 * m + 1, 10 * m + 2, t0, int(t0 + d)))
            else:
                other = y if ox == us else x
                o_as = owner(other)
                if o_as in (us, 100):
                    continue
                # a neighbour's IXP port: every IXP link of its hub fails
                for p, q in ixp_links_of_hub(other, hw_switches):
                    if owner(p) != us and owner(q) != us:
                        rows.append((p, q, t0, t1))
    if f.get('mode') in ('storm', 'observed+storm'):
        rng = random.Random(seed * 7919 + a['world'])
        sectors = rng.sample([s for s in range(8)], 7 if rng.random() < 0.5 else 6)
        for s in sectors:
            north = rng.random() < 0.5
            pair = [4 * s + 1, 4 * s + 2] if north else [4 * s + 3, 4 * s + 4]
            if us in pair and not f.get('storm_includes_us'):
                continue
            t0 = rng.randint(500, 7000)
            for x in pair:
                rows.append((10 * x + 1, 10 * x + 2, t0, int(t0 + 2700 * (0.5 if x in crew else 1))))
        cand = [x for x in range(1, 33) if x != us or f.get('storm_includes_us')]
        x = rng.choice(cand)
        t0 = rng.randint(500, 6500)
        h = 10 * x + rng.choice((1, 2))
        for p, q in ixp_links_of_hub(h, hw_switches):
            if us not in (owner(p), owner(q)) or f.get('storm_includes_us'):
                rows.append((p, q, t0, int(t0 + 3000 * (0.5 if x in crew else 1))))
        x = rng.choice(cand)
        t0 = rng.randint(500, 6500)
        rows.append((10 * x + 1, 10 * x + 2, t0, int(t0 + 3000 * (0.5 if x in crew else 1))))
    seen, body = set(), ['[schedule]', 'world = "full"', f'seed = {seed}', 'recovery_budget_ms = 1000',
                         'duration_ms = 10000', '']
    for x, y, t0, t1 in rows:
        k = (min(x, y), max(x, y), t0)
        if k in seen:
            continue
        seen.add(k)
        body += ['[[failure]]', f'link = [{x}, {y}]', f'down_ms = {int(t0)}', f'up_ms = {int(t1)}', '']
    return '\n'.join(body) + '\n'


# ----------------------------------------------------------------------------- run + money
def run_once(a, seed, tag, team_logs=False):
    d = OUT / tag / f'seed{seed}'
    world, fails = build(a, seed, d)
    cmd = [str(SIM), 'run-a4', str(world), '--failures', str(fails), '--json', str(d / 'statement.json'),
           '--readings-dir', str(d / 'readings')]
    if team_logs:
        cmd += ['--team-logs', str(d / 'logs')]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode != 0:
        raise RuntimeError(f'sim failed ({tag} seed {seed}): {p.stderr[-2000:]}')
    (d / 'stdout.txt').write_text(p.stdout)
    sts = json.load(open(d / 'statement.json'))
    st = next(s for s in sts if s['as_id'] == a['us'])
    rd = json.load(open(d / 'readings' / f'as-{a["us"]}.json'))
    return {'seed': seed, 'dir': str(d), 'statement': st, 'readings': rd['readings'],
            'all': {s['as_id']: s['utility'] for s in sts}}


def rsum(readings, frm, to, cls=None, field='bytes'):
    return sum(r[field] for r in readings if r['from'] == frm and r['to'] == to and (cls is None or r['class'] in cls))


def settle(g, readings, us):
    """Dollars we receive (+) or pay (-) under agreement g, from the sim's readings."""
    m = g['settle']
    links = g['links']
    kind = m['model']
    cap = g.get('cap') or 0
    if kind == 'none':
        return 0.0
    if kind in ('transit', 'transit_on_time'):
        buyer, seller = links[0][0], links[0][1]
        fld = 'on_time' if kind == 'transit_on_time' else 'bytes'
        b = rsum(readings, buyer, seller, field=fld) + rsum(readings, seller, buyer, field=fld)
        if m.get('buyer_on_time_only'):  # buyer's traffic billed on time only, seller's as it crosses (W3 #2021)
            b = rsum(readings, buyer, seller, field='on_time') + rsum(readings, seller, buyer)
        mb = max(0.0, b / BYTES_PER_MB - m.get('free_mb', 0))
        base = min(mb, m.get('base_mb', mb))  # optional volume tier: `above_price` beyond `base_mb`
        pay = m['price'] * base + m.get('above_price', 0.0) * (mb - base)
        if 'min_on_time' in m:
            tot = rsum(readings, buyer, seller) + rsum(readings, seller, buyer)
            ot = rsum(readings, buyer, seller, field='on_time') + rsum(readings, seller, buyer, field='on_time')
            if m.get('refund_buyer_dir_only'):  # threshold on the buyer's traffic to the seller only (R9 $0.50 files)
                tot = rsum(readings, buyer, seller)
                ot = rsum(readings, buyer, seller, field='on_time')
            if tot and ot / tot < m['min_on_time']:
                pay -= m['refund']
        if 'refund_late_mb' in m:  # refund per late-or-lost Mb of the buyer's traffic to the seller (R9 W3 files)
            pay -= m['refund_late_mb'] * (rsum(readings, buyer, seller)
                                          - rsum(readings, buyer, seller, field='on_time')) / BYTES_PER_MB
        if 'refund_per_bad_mb' in m:  # $ back per Mb of the buyer's traffic to the seller that is late or lost
            bad = rsum(readings, buyer, seller, field='late') + rsum(readings, buyer, seller, field='lost')
            pay -= m['refund_per_bad_mb'] * bad / BYTES_PER_MB
        if m.get('allow_negative'):  # net below 0 = seller pays buyer, capped either way
            pay = max(-cap, min(pay, cap)) if cap else pay
        else:
            pay = max(0.0, min(pay, cap)) if cap else max(0.0, pay)
        return pay if seller == us else -pay
    if kind == 'backup':
        total = 0.0
        names = {1: 'price_web', 2: 'price_video', 3: 'price_calls', 4: 'price_trading'}
        for buyer, seller, _ in links:
            owed = 0.0
            for r in readings:
                if r['from'] == buyer and r['to'] == seller and names.get(r['class']) in m:
                    p = m[names[r['class']]]
                    late = r['returned'] - r['returned_on_time']
                    owed += p * (r['returned_on_time'] - late) / BYTES_PER_MB
            if cap:
                owed = max(-cap, min(cap, owed))
            total += owed if seller == us else -owed
        return total
    if kind == 'cache_access':
        payer, owner_ = links[0][0], links[0][1]
        sent = rsum(readings, owner_, payer, cls=(1, 2))
        ot = rsum(readings, owner_, payer, cls=(1, 2), field='on_time')
        if not sent:
            return 0.0
        pay = m['price'] * m['cache_mb'] * min(1.0, ot / sent)
        pay = min(pay, cap) if cap else pay
        return pay if owner_ == us else -pay
    raise ValueError(kind)


def money(a, r):
    st = r['statement']
    res = {'homes': sum(st['homes'].values()), 'companies': sum(st['companies'].values()),
           'value': st['value'], 'tier1_fee': st['tier1_fee'], 'tier1_mb': st['tier1_mb']}
    for c, v in st['homes'].items():
        res[f'home_{c}'] = v
    for c, v in st['companies'].items():
        res[f'co_{c}'] = v
    for c, v in st['q'].items():
        res[f'q_{c}'] = v
    for c in ('Web', 'Video', 'Calls'):
        off = st['offered_mb'].get(c, 0)
        res[f'ontime_{c}'] = st['on_time_mb'].get(c, 0) / off if off else 0
    settl = 0.0
    for g in a['agreements']:
        if g.get('disabled'):
            continue
        v = settle(g, r['readings'], a['us'])
        res[f'settle_{g.get("id", "new")}'] = v
        settl += v
    res['settlements'] = settl
    res['utility'] = st['value'] + settl - st['tier1_fee']
    ref = a.get('score_ref') or {}
    if ref.get('floor') is not None and ref.get('par') is not None:
        res['score'] = max(-100, min(200, 100 * (res['utility'] - ref['floor']) / (ref['par'] - ref['floor'])))
    return res


def chosen_routes(run_dir, us):
    """Our policy's chosen route per destination AS at t=0, from the sim's team log (a4_diary)."""
    d = Path(run_dir)
    out = d / 'diary'
    if not (out / 'routes_offered.csv').exists():
        subprocess.run([str(DIARY), '--log', str(d / 'logs' / f'as-{us}.log'), '--out', str(out)],
                       check=True, capture_output=True)
    res = {}
    for r in csv.DictReader(open(out / 'routes_offered.csv')):
        if r['t_ms'] != '0':
            continue
        o = r['prefix'].split('.')
        dest = 'default' if r['prefix'].startswith('0.0.0.0') else int(o[1])
        res.setdefault(dest, set()).add(f"{r['rel']}:{r['as_path'].replace(' ', '>')}")
    return {k: ' | '.join(sorted(v)) for k, v in res.items()}


def run_many(a, seeds, tag, team_logs=False, jobs=3):
    with cf.ThreadPoolExecutor(max_workers=jobs) as ex:
        futs = [ex.submit(run_once, a, s, tag, team_logs and i == 0) for i, s in enumerate(seeds)]
        rs = [f.result() for f in futs]
    for r in rs:
        r['money'] = money(a, r)
    return rs


def summarize(rs):
    keys = []
    for r in rs:
        for k in r['money']:
            if k not in keys:
                keys.append(k)
    out = {}
    for k in keys:
        vs = [r['money'].get(k, 0.0) for r in rs]
        out[k] = (statistics.mean(vs), statistics.pstdev(vs) if len(vs) > 1 else 0.0)
    return out


ORDER = ['utility', 'score', 'value', 'homes', 'home_Calls', 'home_Video', 'home_Web', 'companies', 'co_Zoom',
         'co_Jane Street', 'co_Netflix', 'co_Amazon', 'q_Zoom', 'q_Jane Street', 'q_Netflix', 'q_Amazon',
         'ontime_Calls', 'ontime_Video', 'ontime_Web', 'settlements', 'tier1_fee', 'tier1_mb']


def fmt_table(cols, names):
    keys = [k for k in ORDER if any(k in c for c in cols)]
    keys += sorted({k for c in cols for k in c if k not in keys})
    w = max(len(k) for k in keys) + 2
    head = 'line'.ljust(w) + ''.join(n.rjust(20) for n in names)
    if len(cols) >= 2:
        head += ''.join(f'{"d(" + n + ")":>16}' for n in names[1:])
    lines = [head]
    for k in keys:
        row = k.ljust(w)
        for c in cols:
            m, s = c.get(k, (0.0, 0.0))
            row += (f'{m:12.3f} ±{s:5.3f}' if k.startswith(('q_', 'ontime_')) else f'{m:12.1f} ±{s:5.1f}').rjust(20)
        for c in cols[1:]:
            d = c.get(k, (0.0, 0.0))[0] - cols[0].get(k, (0.0, 0.0))[0]
            row += (f'{d:+16.3f}' if k.startswith(('q_', 'ontime_')) else f'{d:+16.1f}')
        lines.append(row)
    return '\n'.join(lines)


def paired_diff(rs0, rs1, key='utility'):
    d = [b['money'][key] - a['money'][key] for a, b in zip(rs0, rs1)]
    return statistics.mean(d), (statistics.pstdev(d) if len(d) > 1 else 0.0), d


# ----------------------------------------------------------------------------- validation
def real_readings(world, rnd):
    p = ROOT / f'runs/readings-w{world}-r{rnd}.csv'
    return [dict(r, **{k: int(r[k]) for k in ('from', 'to', 'class', 'bytes', 'on_time', 'late', 'lost',
                                                'returned', 'returned_on_time')}) for r in csv.DictReader(open(p))]


def per_neighbour(readings, us):
    t = defaultdict(lambda: [0, 0, 0, 0])
    for r in readings:
        if r['from'] == us:
            t[r['to']][0] += r['bytes']
            t[r['to']][1] += r['on_time']
        elif r['to'] == us:
            t[r['from']][2] += r['bytes']
            t[r['from']][3] += r['on_time']
    return t


def validate(a, seeds, tag):
    rs = run_many(a, seeds, tag, team_logs=True)
    summ = summarize(rs)
    real = json.load(open(ROOT / f'runs/statement-w{a["world"]}-r{a["round"]}.json'))
    rm = {'utility': real['utility'], 'value': real['value'], 'homes': sum(real['homes'].values()),
          'companies': sum(real['companies'].values()), 'tier1_fee': real['tier1_fee'], 'tier1_mb': real['tier1_mb'],
          'settlements': sum(real['paid_by'].values()) - sum(real['paid_to'].values())}
    for c, v in real['homes'].items():
        rm[f'home_{c}'] = v
    for c, v in real['companies'].items():
        rm[f'co_{c}'] = v
    for c, v in real['q'].items():
        rm[f'q_{c}'] = v
    for c in ('Web', 'Video', 'Calls'):
        off = real['offered_mb'].get(c, 0)
        rm[f'ontime_{c}'] = real['on_time_mb'].get(c, 0) / off if off else 0
    if real.get('floor') is not None:
        rm['score'] = max(-100, min(200, 100 * (real['utility'] - real['floor']) / (real['par'] - real['floor'])))
    realcol = {k: (v, 0.0) for k, v in rm.items()}
    us = a['us']
    print(f'\n== W{a["world"]} R{a["round"]} validation: real statement vs sim ({len(seeds)} seeds, '
          f'others_default={a["others_default"]})')
    print(fmt_table([realcol, {k: v for k, v in summ.items() if not k.startswith('settle_')}], ['real', 'sim']))
    # settlements by neighbour
    print('\nsettlements by counterparty AS, $ received (+) / paid (-): real statement vs sim (agreement ids)')
    realcp = defaultdict(float)
    for k, v in real['paid_by'].items():
        realcp[int(k)] += v
    for k, v in real['paid_to'].items():
        realcp[int(k)] -= v
    simcp, ids = defaultdict(float), defaultdict(list)
    for g in a['agreements']:
        cp = [p for l in g['links'] for p in l[:2] if p != us][0] if g['links'] else None
        k = f'settle_{g.get("id", "new")}'
        if cp is not None and k in summ:
            simcp[cp] += summ[k][0]
            if g['settle']['model'] != 'none':
                ids[cp].append(f'#{g.get("id")} {g["settle"]["model"]}')
    for cp in sorted(set(realcp) | {c for c in simcp if simcp[c] or ids[c]}):
        print(f'  AS{cp:<3} {a["seats"].get(str(cp), {}).get("team", "?")[:16]:<17} real {realcp.get(cp, 0):8.1f}  '
              f'sim {simcp.get(cp, 0):8.1f}   {", ".join(ids[cp])}')
    # per neighbour traffic
    rr = real_readings(a['world'], a['round'])
    real_n = per_neighbour(rr, us)
    sim_n = defaultdict(lambda: [0, 0, 0, 0])
    for r in rs:
        for k, v in per_neighbour(r['readings'], us).items():
            for i in range(4):
                sim_n[k][i] += v[i] / len(rs)
    print('\nper-neighbour Mb (real readings vs sim mean): out = us->them, in = them->us; ot = on-time share')
    print(f'{"AS":>4} {"team":<18}{"real out":>9}{"sim out":>9}{"real in":>9}{"sim in":>9}'
          f'{"ot out r/s":>12}{"ot in r/s":>12}')
    seats = a['seats']
    for n in sorted(set(real_n) | set(sim_n)):
        R, S = real_n.get(n, [0, 0, 0, 0]), sim_n.get(n, [0, 0, 0, 0])
        f = lambda b: b / BYTES_PER_MB
        ot = lambda x, y: f'{(x / y if y else 0):.2f}'
        name = seats.get(str(n), {}).get('team', 'Tier-1' if n == 100 else '?')
        print(f'{n:>4} {name[:17]:<18}{f(R[0]):9.1f}{f(S[0]):9.1f}{f(R[2]):9.1f}{f(S[2]):9.1f}'
              f'{ot(R[1], R[0]) + "/" + ot(S[1], S[0]):>12}{ot(R[3], R[2]) + "/" + ot(S[3], S[2]):>12}')
    # our chosen routes at t=0: sim (first seed) vs the real round's diary
    d = decode_diary(a['world'], a['round'])
    if d:
        real_rt = {}
        for r in csv.DictReader(open(d / 'routes_offered.csv')):
            if r['t_ms'] != '0':
                continue
            o = r['prefix'].split('.')
            dest = 'default' if r['prefix'].startswith('0.0.0.0') else int(o[1])
            real_rt.setdefault(dest, set()).add(f"{r['rel']}:{r['as_path'].replace(' ', '>')}")
        real_rt = {k: ' | '.join(sorted(v)) for k, v in real_rt.items()}
        sim_rt = chosen_routes(rs[0]['dir'], us)
        keys = sorted(set(real_rt) | set(sim_rt), key=lambda x: (-1 if x == 'default' else x))
        same = [k for k in keys if real_rt.get(k) == sim_rt.get(k)]
        print(f'\nchosen routes at t=0: {len(same)} of {len(keys)} destinations identical to the real diary')
        for k in keys:
            if real_rt.get(k) != sim_rt.get(k):
                print(f'  {str(k):>7}: real {real_rt.get(k, "-")}  ||  sim {sim_rt.get(k, "-")}')
    return rs, summ, realcol


# ----------------------------------------------------------------------------- CLI
def load_assumptions(p):
    return json.load(open(p))


def seeds_arg(s):
    return [int(x) for x in s.split(',')]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest='cmd', required=True)
    p = sub.add_parser('infer')
    p.add_argument('--world', type=int, required=True)
    p.add_argument('--round', type=int, required=True)
    p.add_argument('--state', default=str(ROOT / 'runs/state.json'))
    p.add_argument('--extra', default=str(HERE / 'known/extra.json'))
    p.add_argument('--program', default=None, help='our wasm, relative to the repo root')
    p.add_argument('--out', default=None)
    for name in ('run', 'diff', 'validate'):
        p = sub.add_parser(name)
        p.add_argument('assumptions')
        p.add_argument('--overlay', action='append', default=[], help='variant overlay JSON (diff: one per column)')
        p.add_argument('--seeds', type=seeds_arg, default=[1, 2, 3])
        p.add_argument('--jobs', type=int, default=3)
        p.add_argument('--others', default=None, help='override others_default (none | peer_shared_ixp)')
        p.add_argument('--failures', default=None, help='override failures.mode (observed | storm | observed+storm | none)')
        p.add_argument('--json', default=None, help='write the summary here')
        p.add_argument('--routes', action='store_true', help='print our chosen route per destination (first seed)')
    args = ap.parse_args()
    if args.cmd == 'infer':
        a = infer(args.world, args.round, args.state, args.extra if os.path.exists(args.extra) else None, args.program)
        out = args.out or HERE / f'assumptions/w{args.world}-r{args.round}.json'
        Path(out).parent.mkdir(parents=True, exist_ok=True)
        json.dump(a, open(out, 'w'), indent=1)
        print(f'wrote {out}: {len(a["agreements"])} of our agreements, {len(a["inferred_agreements"])} inferred others, '
              f'{len(a["hardware"])} hardware rows, {len(a["failures"]["observed"])} observed outages '
              f'({a["failures"]["observed_source"]})')
        return
    base = load_assumptions(args.assumptions)
    if args.others:
        base['others_default'] = args.others
    if args.failures:
        base['failures']['mode'] = args.failures
    tag0 = Path(args.assumptions).stem + (f'-{args.others}' if args.others else '') + \
        (f'-{args.failures}' if args.failures else '')
    if args.cmd == 'validate':
        validate(base, args.seeds, tag0 + '-validate')
        return
    variants = [(tag0, base)]
    for ov in args.overlay:
        o = json.load(open(ov))
        variants.append((tag0 + '-' + o.get('label', Path(ov).stem), apply_overlay(base, o)))
    if args.cmd == 'run':
        variants = variants[-1:]
    results = []
    for tag, a in variants:
        rs = run_many(a, args.seeds, tag, team_logs=args.routes, jobs=args.jobs)
        results.append((tag, a, rs))
    cols = [summarize(rs) for _, _, rs in results]
    names = [t.split('-')[-1] if i else 'baseline' for i, (t, _, _) in enumerate(results)]
    print(f'\nW{base["world"]} R{base["round"]}, seeds {args.seeds}, others_default={base["others_default"]}, '
          f'failures={base["failures"].get("mode")}; mean ± sd over seeds')
    print(fmt_table(cols, names))
    for i in range(1, len(results)):
        m, s, d = paired_diff(results[0][2], results[i][2])
        print(f'paired utility diff {names[i]} - baseline: {m:+.1f} (sd {s:.1f}; per seed {[round(x, 1) for x in d]})')
    if args.routes:
        rts = [chosen_routes(rs[0]['dir'], base['us']) for _, _, rs in results]
        print('\nchosen route per destination AS at t=0 (first seed); rel:AS path')
        for dest in sorted({k for r in rts for k in r}, key=lambda x: (-1 if x == 'default' else x)):
            cells = [r.get(dest, '-') for r in rts]
            mark = '' if len(set(cells)) == 1 else '   <== differs'
            print(f'  {str(dest):>7}: ' + '  ||  '.join(cells) + mark)
    if args.json:
        json.dump({'variants': [{'tag': t, 'summary': c, 'per_seed': [r['money'] for r in rs]}
                                for (t, _, rs), c in zip(results, cols)]}, open(args.json, 'w'), indent=1)


if __name__ == '__main__':
    main()
