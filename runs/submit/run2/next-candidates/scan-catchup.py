#!/usr/bin/env python3
"""Exploratory shape scan, not a claim detector or hidden-grader validation."""
import csv,json,statistics,collections
from pathlib import Path
P=Path(__file__).resolve().parent
rows=list(csv.DictReader((P/'traffic-held.csv').open()))
coverage=json.loads((P/'summary.json').read_text())['2']['coverage']
a=collections.defaultdict(lambda:collections.Counter())
for r in rows:
    if r['run']=='2' and r['direction']=='send' and r['protocol'] in ('TCP','UDP'):
        a[int(r['switch']),r['cidr'],r['name'],r['protocol']][int(r['second'])]+=int(r['packets'])
found=[]
for (sw,net,name,proto),counts in a.items():
    observed=set(coverage[str(sw)])
    pos=[n for n in counts.values() if n>0]
    if len(pos)<10:continue
    base=statistics.median(pos)
    times=[t for t in range(38) if t in observed and t+1 in observed and counts[t]<=base*.1 and counts[t+1]>=base*1.5]
    if len(times)<4:continue
    cycles=[{'start':t,'counts':[counts[i] for i in range(t,t+5)],'total_over_5_baselines':sum(counts[i] for i in range(t,t+5))/(5*base)} for t in times if set(range(t,t+5))<=observed]
    found.append(dict(switch=sw,cidr=net,name=name,protocol=proto,positive_median=base,quiet_then_surge=times,cycle_examples=cycles))
(P/'catchup-scan.json').write_text(json.dumps(found,indent=2)+'\n')
print(json.dumps(found,indent=2))
