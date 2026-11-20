# Unique packets we egressed to NB (first egress only), by destination AS; and Tier-1 ingress by source AS.
# Usage: python3 -I by_dst.py W.jsonl OUR_AS NB_AS
import json, sys, collections
path, us, nb = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
owner, links, port_link, pkt, seen, seen_t1 = {}, {}, {}, {}, set(), set()
c = collections.Counter(); t1 = collections.Counter()
def far(sw, l): return l['b'] if l['a'].get('Switch') == sw else l['a']
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded':
        links[e['id']] = e
        for side, port in (('a', 'a_port'), ('b', 'b_port')):
            if 'Switch' in e[side]: port_link[(e[side]['Switch'], e[port])] = e['id']
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id'] == 0: continue
        pkt.setdefault(p['id'], p)
        if owner.get(e['switch']) == us and p['id'] not in seen_t1:
            lid = port_link.get((e['switch'], e['port']))
            if lid is not None and owner.get(far(e['switch'], links[lid]).get('Switch')) == 100:
                seen_t1.add(p['id']); t1[(p['ip_src'] >> 16) & 255] += p['size_bytes']
    elif k == 'PacketEgress':
        i = e['packet_id']; p = pkt.get(i)
        if i == 0 or not p or i in seen or owner.get(e['switch']) != us: continue
        if owner.get(far(e['switch'], links[e['link']]).get('Switch')) == nb:
            seen.add(i); c[('ours' if (p['ip_src'] >> 16) & 255 == us else 'not ours', (p['ip_dst'] >> 16) & 255)] += p['size_bytes']
mb = lambda b: round(b * 10 * 8 / 1e6, 2)
print(f'to AS{nb} by destination AS:', sorted(((k, mb(b)) for k, b in c.items()), key=lambda x: -x[1]))
print('Tier-1 ingress by source AS:', sorted(((k, mb(b)) for k, b in t1.items()), key=lambda x: -x[1]))
