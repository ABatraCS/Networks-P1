# Tier-1 link traffic for our AS: inbound by source AS (201 = external content), outbound by destination AS.
# Usage: python3 -I tier1_sources.py W.jsonl OUR_AS
# Mb are real Mb (replay bytes x 10 x 8 / 1e6). Control packets (id 0) excluded. The Tier-1's switches are owner 100.
import json, sys, collections
path, us = sys.argv[1], int(sys.argv[2])
TIER1 = 100
owner, links, port_link, pkt = {}, {}, {}, {}
inbound = collections.Counter(); outbound = collections.Counter()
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
        link = port_link.get((e['switch'], e['port']))
        if link is None or owner.get(e['switch']) != us: continue
        L = links[link]; other = L['a'] if L['b'].get('Switch') == e['switch'] else L['b']
        if owner.get(other.get('Switch')) == TIER1:
            inbound[(p['ip_src'] >> 16) & 255] += p['size_bytes']
    elif k == 'PacketEgress':
        if e['packet_id'] == 0 or owner.get(e['switch']) != us: continue
        L = links[e['link']]; other = L['b'] if L['a'].get('Switch') == e['switch'] else L['a']
        p = pkt.get(e['packet_id'])
        if p and owner.get(other.get('Switch')) == TIER1:
            outbound[(p['ip_dst'] >> 16) & 255] += p['size_bytes']
def mb(b): return b * 10 * 8 / 1e6
for label, counts in (('inbound from Tier-1, by source AS', inbound), ('outbound to Tier-1, by destination AS', outbound)):
    print(f'{label}: total {mb(sum(counts.values())):.1f} Mb')
    print('   ' + ', '.join(f'AS{a} {mb(b):.1f}' for a, b in counts.most_common()))
