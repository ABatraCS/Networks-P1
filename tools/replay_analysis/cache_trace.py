# Usage: decode a replay to w<N>.jsonl with tools/a4_replay/target/release/a4_traffic --replay runs/replay-wN-r4.simlog --out wN.jsonl,
# then run from that folder: python3 cache_trace.py 1 2 3 4
# Traces shared-cache packets (source subnet 64-127 of our AS): first switch, destinations, outcomes, exit links.
import json,sys,collections
def ip(n): return '.'.join(str((n>>s)&255) for s in (24,16,8,0))
for w in sys.argv[1:]:
    links={}; apps={}; first={}; dst={}; path=collections.defaultdict(list); out={}; egress_links=collections.Counter()
    fails=[]
    for l in open(f'w{w}.jsonl'):
        d=json.loads(l)
        if 'event' not in d: continue
        t=d['at_ns']; e=d['event']; k,v=next(iter(e.items()))
        if k=='LinkAdded': links[v['id']]=(v['a'],v['b'],v['config']['latency_ns']//1000)
        elif k=='LinkFailed' or k=='LinkRestored': fails.append((k,v['id'],t/1e9))
        elif k=='AppAdded':
            s=(v['ip']>>8)&255
            if s>=64 and s<128: apps[v['id']]=ip(v['ip'])
        elif k=='PacketIngress':
            p=v['packet']
            if p['flow_id'] in apps:
                pid=p['id']
                if pid not in first: first[pid]=(v['switch'],t,p['flow_id']); dst[pid]=ip(p['ip_dst'])
                path[pid].append(v['switch'])
        elif k=='PacketEgress':
            if v['packet_id'] in first: egress_links[(first[v['packet_id']][0], v['switch'],v['link'])]+=1
        elif k=='PacketDelivered':
            if v['packet_id'] in first: out[v['packet_id']]='Delivered'
        elif k=='PacketDropped':
            if v['packet_id'] in first: out[v['packet_id']]=v['reason']+'@'+str(v['at'])
    print(f'== W{w}: cache apps', apps)
    print('failures', fails)
    src=collections.Counter((first[p][2], first[p][0]) for p in first); print('flow,first switch', src)
    byd=collections.Counter((dst[p].rsplit('.',2)[0]+'.x', out.get(p,'none')) for p in first)
    for k,c in sorted(byd.items()): print('  ', k, c, 'Mb=%.2f'%(c*8/1000))
    paths=collections.Counter((tuple(path[p]),out.get(p,'none')) for p in first)
    for k,c in paths.most_common(12): print('   path',k,c)
    for (fs,sw,lk),c in egress_links.most_common(12): print('   egress sw',sw,'link',lk,links.get(lk),c)
