# First neighbour AS each of our own packets leaves to, for one destination AS.
# Usage: python3 -I exit_for_dst.py W.jsonl OUR_AS DST_AS
import json, sys, collections
path, us, dst = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
owner, links, mine, size, first = {}, {}, set(), {}, {}
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded': links[e['id']] = e
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id'] and (p['ip_src'] >> 16) & 255 == us and (p['ip_dst'] >> 16) & 255 == dst and e['port'] >= 100:
            mine.add(p['id']); size[p['id']] = (p['size_bytes'], (p['ip_src'] >> 8) & 255)
    elif k == 'PacketEgress' and e['packet_id'] in mine and e['packet_id'] not in first:
        l = links[e['link']]; o = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        if 'Switch' in o and owner.get(o['Switch']) != us: first[e['packet_id']] = owner.get(o['Switch'])
    elif k == 'PacketDropped' and e['packet_id'] in mine and e['packet_id'] not in first:
        first[e['packet_id']] = 'drop:' + e['reason']
c = collections.Counter()
for i in mine: c[(size[i][1], first.get(i, 'local/unknown'))] += size[i][0]
for (sub, f), b in sorted(c.items(), key=str): print(f'  subnet {sub:3} -> {f}: {b*10*8/1e6:.2f} Mb')
