# Usage (from the folder holding wN.jsonl, see cache_trace.py): python3 cache_exits.py <world> <our AS> <partner ASes comma-separated>
# At hub x1: exit link per (source kind, partner AS, destination subnet), and QueueFull drops by source kind.
import json,sys,collections
# For packets entering hub x1 from inside our AS: (src kind, dst AS, dst subnet) -> exit link counts; plus QueueFull by kind at x1.
w,us,partners=int(sys.argv[1]),int(sys.argv[2]),[int(a) for a in sys.argv[3].split(',')]
x1=10*us+1
def kind(src):
    a,s=(src>>16)&255,(src>>8)&255
    if a!=us: return 'other'
    if 64<=s<128: return 'cache'
    if s in (17,18,19,32): return 'company'
    return 'home'
links={};pk={};exits=collections.Counter();qf=collections.Counter()
for l in open(f'w{w}.jsonl'):
    d=json.loads(l)
    if 'event' not in d: continue
    k,v=next(iter(d['event'].items()))
    if k=='LinkAdded': links[v['id']]=tuple(x.get('Switch',x.get('App')) for x in (v['a'],v['b']))
    elif k=='PacketIngress':
        p=v['packet']; pk.setdefault(p['id'],(p['ip_src'],p['ip_dst']))
    elif k=='PacketEgress' and v['switch']==x1 and v['packet_id'] in pk:
        s,dd=pk[v['packet_id']]; da,ds=(dd>>16)&255,(dd>>8)&255
        if da in partners: exits[(kind(s),da,ds,links.get(v['link']))]+=1
    elif k=='PacketDropped' and v['reason']=='QueueFull' and v['packet_id'] in pk:
        qf[(str(v['at']),kind(pk[v['packet_id']][0]))]+=1
for k,c in sorted(exits.items()): print(k,c)
print('QueueFull',sorted(qf.items()))
