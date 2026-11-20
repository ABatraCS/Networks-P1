# Hop-by-hop trace of sample packets that we handed to NB with dst = us during a window.
# Usage: python3 -I trace.py W.jsonl OUR_AS NB_AS t0 t1 [n]
import json, sys, collections
path, us, nb, t0, t1 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5])
n = int(sys.argv[6]) if len(sys.argv) > 6 else 3
owner, links, pkt, hops, picked = {}, {}, {}, collections.defaultdict(list), []
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]; t = d['at_ns'] / 1e9
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded': links[e['id']] = e
    elif k == 'PacketIngress':
        p = e['packet']; pkt.setdefault(p['id'], p)
        hops[p['id']].append((round(t, 4), 'in', e['switch'], e['port'], p.get('ttl')))
    elif k == 'PacketEgress':
        i = e['packet_id']; hops[i].append((round(t, 4), 'out', e['switch'], e['link']))
        l = links[e['link']]; far = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        p = pkt.get(i)
        if (p and len(picked) < n and i not in picked and t0 <= t < t1 and owner.get(e['switch']) == us
                and owner.get(far.get('Switch')) == nb and (p['ip_dst'] >> 16) & 255 == us):
            picked.append(i)
    elif k == 'PacketDropped': hops[e['packet_id']].append((round(t, 4), 'DROP', e['reason'], e['at']))
    elif k == 'PacketDelivered': hops[e['packet_id']].append((round(t, 4), 'DELIVERED', e['app']))
for i in picked:
    p = pkt[i]
    print('packet', i, 'src', f"{(p['ip_src']>>16)&255}.{(p['ip_src']>>8)&255}", 'dst', f"{(p['ip_dst']>>16)&255}.{(p['ip_dst']>>8)&255}", 'dscp', p.get('dscp'), 'keys', list(p.keys()))
    for h in hops[i][:40]:
        sw = h[2] if h[1] in ('in', 'out') else None
        print('   ', h, f'(AS{owner.get(sw)})' if sw else '')
