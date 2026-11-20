# Egress from our switches to one neighbour AS for packets not sent by us: src AS, dst AS.subnet, entry, time.
# Usage: python3 -I egress_detail.py W.jsonl OUR_AS NEIGHBOUR_AS
import json, sys, collections
path, us, nb = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
owner, links, port_link, pkt, first_in = {}, {}, {}, {}, {}
c = collections.Counter(); tb = collections.Counter()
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
        if owner.get(e['switch']) == us and p['id'] not in first_in:
            lid = port_link.get((e['switch'], e['port']))
            if lid is None: first_in[p['id']] = 'app'
            else:
                l = links[lid]; other = l['a'] if l['b'].get('Switch') == e['switch'] else l['b']
                first_in[p['id']] = f"AS{owner.get(other.get('Switch'))}" if 'Switch' in other else 'app'
    elif k == 'PacketEgress':
        i = e['packet_id']; p = pkt.get(i)
        if i == 0 or not p or owner.get(e['switch']) != us: continue
        l = links[e['link']]; other = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        if owner.get(other.get('Switch')) != nb: continue
        s_as = (p['ip_src'] >> 16) & 255
        if s_as == us: continue
        d_as, d_sub = (p['ip_dst'] >> 16) & 255, (p['ip_dst'] >> 8) & 255
        c[(f'src AS{s_as}', f'dst {d_as}.{d_sub}', f'in from {first_in.get(i)}', f'out sw{e["switch"]}')] += e['size_bytes']
        tb[round(d['at_ns'] / 1e9)] += e['size_bytes']
def mb(b): return round(b * 10 * 8 / 1e6, 2)
for k, b in sorted(c.items(), key=lambda x: -x[1])[:30]: print(' ', k, mb(b))
print('by 1 s bucket', {t: mb(b) for t, b in sorted(tb.items())})
