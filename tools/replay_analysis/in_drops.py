# Drops at our switches of packets addressed to us, inside vs outside a window, by switch and reason.
# Usage: python3 -I in_drops.py W.jsonl OUR_AS t0 t1
import json, sys, collections
path, us, t0, t1 = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
owner, pkt, c = {}, {}, collections.Counter()
for line in open(path):
    d = json.loads(line); ev = d.get('event')
    if not isinstance(ev, dict): continue
    k = next(iter(ev)); e = ev[k]
    if k == 'SwitchAdded': owner[e['id']] = e['owner']
    elif k == 'PacketIngress':
        p = e['packet']
        if p['id']: pkt.setdefault(p['id'], p)
    elif k == 'PacketDropped':
        p = pkt.get(e['packet_id']); sw = e['at'].get('Switch')
        if p and owner.get(sw) == us and (p['ip_dst'] >> 16) & 255 == us and (p['ip_src'] >> 16) & 255 != us:
            t = d['at_ns'] / 1e9
            c[('in-window' if t0 <= t < t1 else 'outside', sw, e['reason'])] += p['size_bytes']
for key, b in sorted(c.items()): print(' ', key, f'{b*10*8/1e6:.2f} Mb')
