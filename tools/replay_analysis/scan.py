# Summarise one world's decoded replay (a4_traffic jsonl) for our AS.
# Usage: python3 -I scan.py W.jsonl OUR_AS
# Mb are real Mb: replay bytes x 10 (mb_scale 0.1) x 8 / 1e6. Control (packet_id 0) excluded.
import json, sys, collections
path, us = sys.argv[1], int(sys.argv[2])
CLS = {1:'Web',2:'Video',3:'Calls',129:'Web',130:'Video',131:'Calls',17:'Web',18:'Video',19:'Calls',32:'Trading',65:'cache',66:'cache'}
ROLE = {1:'homeW',2:'homeW',3:'homeW',129:'homeE',130:'homeE',131:'homeE',17:'co',18:'co',19:'co',32:'JS',65:'cache',66:'cache'}
def ep(ip):
    return (ip >> 16) & 255, (ip >> 8) & 255
def mb(b): return round(b * 10 * 8 / 1e6, 2)
owner, links, port_link, pkt = {}, {}, {}, {}
fails = []
egress = collections.Counter(); ingress = collections.Counter()
drops = collections.Counter(); drop_t = collections.Counter(); drop_dst = collections.Counter()
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]; t = d['at_ns'] / 1e9
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded':
        links[e['id']] = e
        for side, port in (('a', 'a_port'), ('b', 'b_port')):
            if 'Switch' in e[side]: port_link[(e[side]['Switch'], e[port])] = e['id']
    elif k in ('LinkFailed', 'LinkRestored'): fails.append((t, k, e['id']))
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id'] == 0: continue
        pkt.setdefault(p['id'], p)
        l = port_link.get((e['switch'], e['port']))
        if l is not None:
            other = links[l]['a'] if links[l]['b'].get('Switch') == e['switch'] else links[l]['b']
            if 'Switch' in other and owner.get(other['Switch']) != us:
                ingress[(l, CLS.get(ep(p['ip_dst'])[1] if ep(p['ip_dst'])[0] == us else ep(p['ip_src'])[1], '?'))] += p['size_bytes']
    elif k == 'PacketEgress':
        if e['packet_id'] == 0: continue
        p = pkt.get(e['packet_id'])
        l = links[e['link']]
        other = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        if 'Switch' in other and owner.get(other['Switch']) != us and p:
            s_as, s_sub = ep(p['ip_src']); d_as, d_sub = ep(p['ip_dst'])
            c = CLS.get(s_sub if s_as == us else d_sub, '?')
            egress[(e['link'], c, 'ours' if s_as == us else 'transit')] += e['size_bytes']
    elif k == 'PacketDropped':
        if e['packet_id'] == 0: continue
        at = e['at'].get('Switch')
        p = pkt.get(e['packet_id'])
        if not p: drops[(at, e['reason'], 'unknown')] += 0; continue
        s_as, s_sub = ep(p['ip_src']); d_as, d_sub = ep(p['ip_dst'])
        c = CLS.get(d_sub if d_as == us else s_sub, '?')
        flow = ('in:' + ROLE.get(d_sub, str(d_sub))) if d_as == us else (('out:' + ROLE.get(s_sub, str(s_sub))) if s_as == us else 'transit')
        drops[(at, e['reason'], c, flow)] += p['size_bytes']
        drop_t[(round(t * 2) / 2, e['reason'])] += p['size_bytes']
        drop_dst[(at, e['reason'], d_as)] += p['size_bytes']
def desc(lid):
    l = links[lid]; f = []
    for side, port in (('a', 'a_port'), ('b', 'b_port')):
        s = l[side]
        f.append(f"sw{s['Switch']}(AS{owner.get(s['Switch'])}):{l[port]}" if 'Switch' in s else f"app{s.get('App')}")
    return f"link{lid} {f[0]}<->{f[1]} {l['config']['latency_ns']/1e6:g}ms {l['config']['bandwidth_bps']/1e6:g}Mbps"
mine = sorted(s for s, o in owner.items() if o == us)
print('our switches', mine)
print('== links touching our switches')
for lid in sorted(links):
    l = links[lid]
    if any(l[s].get('Switch') in mine for s in 'ab'): print(' ', desc(lid))
print('== failures/restores (all in replay)')
for t, k, lid in fails: print(f'  {t:.3f}s {k} {desc(lid)}')
print('== egress from our switches to other ASes, real Mb by link/class/origin')
for (lid, c, o), b in sorted(egress.items()): print(f'  link{lid} {c:8} {o:8} {mb(b)}')
print('== ingress into our switches from other ASes, real Mb by link/class')
for (lid, c), b in sorted(ingress.items()): print(f'  link{lid} {c:8} {mb(b)}')
print('== drops at our switches: switch, reason, class, flow -> real Mb')
for k, b in sorted(drops.items(), key=lambda x: -x[1]): print('  ', k, mb(b))
print('== drops by 0.5 s bucket and reason (real Mb)')
for k, b in sorted(drop_t.items()): print('  ', k, mb(b))
print('== drops by switch, reason, destination AS (real Mb)')
for k, b in sorted(drop_dst.items(), key=lambda x: -x[1]): print('  ', k, mb(b))
