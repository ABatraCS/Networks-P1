# For packets that entered our AS from NB and left back to NB: (in switch, out switch), time span, src/dst AS.
# Usage: python3 -I carry_path.py W.jsonl OUR_AS NB_AS
import json, sys, collections
path, us, nb = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
owner, links, port_link, first_in, size = {}, {}, {}, {}, {}
c = collections.Counter(); ts = []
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
        if p['id'] == 0 or owner.get(e['switch']) != us or p['id'] in first_in: continue
        lid = port_link.get((e['switch'], e['port']))
        if lid is not None and owner.get(far(e['switch'], links[lid]).get('Switch')) == nb:
            first_in[p['id']] = (e['switch'], (p['ip_src'] >> 16) & 255, (p['ip_dst'] >> 16) & 255); size[p['id']] = p['size_bytes']
    elif k == 'PacketEgress':
        i = e['packet_id']
        if i in first_in and owner.get(e['switch']) == us and owner.get(far(e['switch'], links[e['link']]).get('Switch')) == nb:
            sw_in, s_as, d_as = first_in.pop(i)
            c[(f'in sw{sw_in}', f'out sw{e["switch"]}', f'src AS{s_as}', f'dst AS{d_as}')] += size[i]; ts.append(d['at_ns'] / 1e9)
for kk, b in sorted(c.items(), key=lambda x: -x[1]): print(' ', kk, round(b * 10 * 8 / 1e6, 2))
if ts: print('  time span', round(min(ts), 3), '-', round(max(ts), 3), 's')
