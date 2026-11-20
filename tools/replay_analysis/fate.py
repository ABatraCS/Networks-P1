# Fate of every packet our own apps sent, from a decoded replay (a4_traffic jsonl).
# Usage: python3 -I fate.py W.jsonl OUR_AS [failure_start_s failure_end_s]
# Outcome: first exit from our AS (T1 = Tier-1, ASn = neighbour), drop:<reason>@switch, or local delivery.
# Mb are real Mb (replay bytes x 10 x 8 / 1e6). Control packets (id 0) excluded.
import json, sys, collections
path, us = sys.argv[1], int(sys.argv[2])
window = (float(sys.argv[3]), float(sys.argv[4])) if len(sys.argv) > 4 else None
ROLE = {1:'homeW-Web',2:'homeW-Video',3:'homeW-Calls',129:'homeE-Web',130:'homeE-Video',131:'homeE-Calls',
        17:'Amazon',18:'Netflix',19:'Zoom',32:'JaneSt',65:'cache',66:'cache'}
owner, links, sent, fate, t_sent, size = {}, {}, set(), {}, {}, {}
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded': links[e['id']] = e
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id'] == 0 or p['id'] in sent: continue
        if (p['ip_src'] >> 16) & 255 == us and e['port'] >= 100:
            sent.add(p['id']); t_sent[p['id']] = d['at_ns'] / 1e9
            size[p['id']] = (p['size_bytes'], (p['ip_src'] >> 8) & 255, (p['ip_dst'] >> 16) & 255, (p['ip_dst'] >> 8) & 255)
    elif k == 'PacketEgress':
        i = e['packet_id']
        if i not in sent or i in fate: continue
        l = links[e['link']]
        other = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        if 'Switch' in other and owner.get(other['Switch']) != us:
            o = owner.get(other['Switch'])
            fate[i] = 'T1' if o == 100 else f'AS{o}'
    elif k == 'PacketDropped':
        i = e['packet_id']
        if i in sent and i not in fate: fate[i] = f"drop:{e['reason']}@{e['at'].get('Switch')}"
    elif k == 'PacketDelivered':
        i = e['packet_id']
        if i in sent and i not in fate: fate[i] = 'local'
def mb(b): return round(b * 10 * 8 / 1e6, 2)
by_role = collections.defaultdict(collections.Counter)
by_dst = collections.defaultdict(collections.Counter)
for i in sent:
    b, sub, das, dsub = size[i]
    f = fate.get(i, 'in-flight/unknown')
    if window:
        f += ' [fail]' if window[0] <= t_sent[i] < window[1] else ''
    by_role[ROLE.get(sub, sub)][f] += b
    by_dst[(ROLE.get(sub, sub), das)][f] += b
print('== sent by our app, outcome -> real Mb (share)')
for r in sorted(by_role, key=str):
    tot = sum(by_role[r].values())
    print(f'  {r}: total {mb(tot)}')
    for f, b in by_role[r].most_common(): print(f'      {f:28} {mb(b):8} {b/tot:.1%}')
print('== dropped or Tier-1 by (app, destination AS) -> real Mb')
for (r, das), c in sorted(by_dst.items(), key=lambda x: str(x[0])):
    bad = {f: b for f, b in c.items() if f.startswith('drop') or f.startswith('T1')}
    if bad: print(f'  {r} -> AS{das}: total {mb(sum(c.values()))}; ' + ', '.join(f'{f} {mb(b)}' for f, b in sorted(bad.items())))
