# Transit through our AS (packets neither from nor to us): entry AS -> exit AS or drop, from a decoded replay.
# Usage: python3 -I transit.py W.jsonl OUR_AS [fail_start fail_end]
# Also prints the replay time span. Mb are real Mb (bytes x 10 x 8 / 1e6).
import json, sys, collections
path, us = sys.argv[1], int(sys.argv[2])
window = (float(sys.argv[3]), float(sys.argv[4])) if len(sys.argv) > 4 else None
owner, links, port_link, entry, size, out, t_in = {}, {}, {}, {}, {}, {}, {}
t_last = 0
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]; t_last = max(t_last, d['at_ns'])
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'LinkAdded':
        links[e['id']] = e
        for side, port in (('a', 'a_port'), ('b', 'b_port')):
            if 'Switch' in e[side]: port_link[(e[side]['Switch'], e[port])] = e['id']
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id'] == 0 or p['id'] in entry: continue
        if (p['ip_src'] >> 16) & 255 == us or (p['ip_dst'] >> 16) & 255 == us: continue
        if owner.get(e['switch']) != us: continue
        l = links[port_link[(e['switch'], e['port'])]]
        other = l['a'] if l['b'].get('Switch') == e['switch'] else l['b']
        entry[p['id']] = owner.get(other.get('Switch')); size[p['id']] = (p['size_bytes'], (p['ip_src'] >> 16) & 255, (p['ip_dst'] >> 16) & 255, p.get('dscp'))
        t_in[p['id']] = d['at_ns'] / 1e9
    elif k == 'PacketEgress':
        i = e['packet_id']
        if i not in entry or i in out: continue
        l = links[e['link']]
        other = l['b'] if l['a'].get('Switch') == e['switch'] else l['a']
        o = owner.get(other.get('Switch'))
        if o != us: out[i] = f'AS{o}'
    elif k == 'PacketDropped':
        i = e['packet_id']
        if i in entry and i not in out: out[i] = f"drop:{e['reason']}@{e['at'].get('Switch')}"
print('replay span s', t_last / 1e9)
def mb(b): return round(b * 10 * 8 / 1e6, 2)
c = collections.Counter(); c2 = collections.Counter()
for i, a in entry.items():
    b, s_as, d_as, dscp = size[i]
    tag = ''
    if window: tag = ' [fail]' if window[0] <= t_in[i] < window[1] else ''
    c[(f'AS{a}', out.get(i, '?'), tag)] += b
    c2[(f'AS{a}', f'src AS{s_as}', f'dst AS{d_as}', out.get(i, '?') , tag)] += b
for k, b in sorted(c.items(), key=lambda x: -x[1]): print(' ', k, mb(b))
print('== by src/dst (top 25)')
for k, b in sorted(c2.items(), key=lambda x: -x[1])[:25]: print(' ', k, mb(b))
