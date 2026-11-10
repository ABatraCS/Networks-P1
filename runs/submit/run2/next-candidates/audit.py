#!/usr/bin/env python3
"""Read-only truth-log audit; write derived evidence beside this script."""
import collections, csv, hashlib, ipaddress as ip, json, runpy
from pathlib import Path
ROOT=Path(__file__).resolve().parents[4]
OUT=Path(__file__).resolve().parent
D=runpy.run_path(str(ROOT/'scripts/stress-check.py'))
labels=[]
for line in (ROOT/'runs/submit/run2/customers.txt').read_text().splitlines():
    net,name=line.split(maxsplit=1);labels.append((ip.ip_network(net),name))
labels.sort(key=lambda x:-x[0].prefixlen)
def name(addr):
    return next((n for net,n in labels if ip.ip_address(addr) in net),'unresolved')
def csvfile(file,rows):
    if not rows:return
    with (OUT/file).open('w') as f:
        w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
summary={}; allrows=[]; pairrows=[]; explicit=[]
for run in (1,2):
    path=ROOT/f'runs/submit/run{run}/team.log';data=path.read_bytes()
    raw,used,tags=D['decode'](data);assert used==len(data)
    names={k+1:(p,l) for t,h,cs in raw if t==3 for k,(p,l) in enumerate(cs)}
    coverage=collections.defaultdict(set); exp=set()
    def row(h,c,ev):
        cust,cl,p,b=c;a,l=names.get(cust,(0,0))
        return dict(run=run,switch=h[0],second=h[1],customer=cust,cidr=f'{ip.ip_address(a)}/{l}' if cust else 'unresolved',name=name(a),class_code=cl,protocol={0:'other',1:'TCP',2:'UDP',3:'ACK',4:'new_pair'}[cl&63],direction='receive' if cl&64 else 'send',zero_or_missing=bool(cl&128),packets=p,bytes=b,evidence=ev)
    for t,h,cs in raw:
        if t in (4,18):
            coverage[h[0]].add(h[1])
            for c in cs:exp.add((h[0],h[1],c[0],c[1]));explicit.append(row(h,c,'explicit'))
        if t==6:
            for a,b in cs:pairrows.append(dict(run=run,switch=h[0],second=h[1],source=str(ip.ip_address(a)),source_name=name(a),destination=str(ip.ip_address(b)),destination_name=name(b),self_pair=a==b))
    for t,h,cs in D['filled'](raw):
        if t in (4,18):
            for c in cs:allrows.append(row(h,c,'explicit' if (h[0],h[1],c[0],c[1]) in exp else 'held'))
    summary[run]=dict(bytes=len(data),decoded=used,sha256=hashlib.sha256(data).hexdigest(),coverage={k:sorted(v) for k,v in coverage.items()})
csvfile('traffic-explicit.csv',explicit);csvfile('traffic-held.csv',allrows);csvfile('pairs.csv',pairrows)
acc=collections.defaultdict(lambda:[0,0])
for r in allrows:
    key=tuple(r[k] for k in ['run','switch','customer','cidr','name','protocol','direction','zero_or_missing'])
    acc[key][0]+=r['packets'];acc[key][1]+=r['bytes']
totals=[dict(zip(['run','switch','customer','cidr','name','protocol','direction','zero_or_missing','packets','bytes'],(*k,*v))) for k,v in sorted(acc.items())]
csvfile('totals.csv',totals)
(OUT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
for r in totals:
    if r['run']==2 and r['protocol'] in ('TCP','ACK','UDP') and (r['name'] in ['Cloudflare','Cloudflare users','Fastly','Home users','Login','Fortnite player','Vault',"Vault's peer"] or r['customer']==0):print(r)
