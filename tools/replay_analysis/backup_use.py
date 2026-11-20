# Backup use with one neighbour: packets we handed to NB that came back into us, and NB packets that crossed us.
# Usage: python3 -I backup_use.py W.jsonl OUR_AS NB_AS
import json, sys, collections
path, us, nb = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
owner, links, port_link, pkt = {}, {}, {}, {}
to_nb, back, delivered, dropped, nb_in, nb_out = {}, set(), {}, {}, set(), collections.Counter()
cat = collections.Counter()
def far(e_switch, l):
    return l['b'] if l['a'].get('Switch') == e_switch else l['a']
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
        if owner.get(e['switch']) != us: continue
        lid = port_link.get((e['switch'], e['port']))
        if lid is None: continue
        o = owner.get(far(e['switch'], links[lid]).get('Switch'))
        s_as, d_as = (p['ip_src'] >> 16) & 255, (p['ip_dst'] >> 16) & 255
        cat[('ingress from AS%s' % o, 'src us' if s_as == us else 'src other', 'dst us' if d_as == us else 'dst other')] += p['size_bytes']
        if o == nb:
            nb_in.add(p['id'])
            if p['id'] in to_nb: back.add(p['id'])
    elif k == 'PacketEgress':
        i = e['packet_id']
        if i == 0 or owner.get(e['switch']) != us: continue
        o = owner.get(far(e['switch'], links[e['link']]).get('Switch'))
        if o == nb:
            if i in nb_in: nb_out[i] += e['size_bytes']
            to_nb.setdefault(i, (e['size_bytes'], d['at_ns'] / 1e9))
    elif k == 'PacketDelivered':
        delivered[e['packet_id']] = e
    elif k == 'PacketDropped':
        dropped.setdefault(e['packet_id'], (e['reason'], owner.get(e['at'].get('Switch'))))
def mb(b): return round(b * 10 * 8 / 1e6, 2)
print('ingress categories (real Mb):')
for kk, b in sorted(cat.items()): print(' ', kk, mb(b))
print('packets that entered from AS%d and left to AS%d (carried across us):' % (nb, nb), len(nb_out), mb(sum(nb_out.values())))
own = {i: v for i, v in to_nb.items() if (pkt[i]['ip_dst'] >> 16) & 255 == us or (pkt[i]['ip_src'] >> 16) & 255 == us}
loop = {i: v for i, v in own.items() if (pkt[i]['ip_dst'] >> 16) & 255 == us}
print('handed to AS%d with dst us:' % nb, mb(sum(v[0] for v in loop.values())))
print('  of which came back into us:', mb(sum(loop[i][0] for i in loop if i in back)))
fate = collections.Counter()
for i, (b, t) in loop.items():
    if i in delivered: f = 'delivered'
    elif i in dropped: f = 'drop %s at AS%s' % dropped[i]
    else: f = 'no record'
    fate[(f, 'came back' if i in back else 'not back')] += b
for kk, b in sorted(fate.items(), key=lambda x: -x[1]): print('   ', kk, mb(b))
if delivered: print('PacketDelivered fields:', list(next(iter(delivered.values())).keys()))
