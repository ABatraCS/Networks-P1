#!/usr/bin/env python3
"""Re-read truth logs and focused replay outputs for design decisions.

No hidden configuration or packet oracle is used to infer truth-run behavior.
Held old traffic counts remain reconstructions; raw LINKS/DROPS are separate.
"""
import argparse
from collections import Counter, defaultdict
import hashlib
import importlib.util
import ipaddress
import json
from pathlib import Path
import statistics

ROOT=Path(__file__).resolve().parents[1]
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path)
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
old=module('old',ROOT/'scripts/stress-check.py')
new=module('new',ROOT/'scripts/run3-validation.py')
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()

def truth_run(root,run):
    path=root/f'runs/submit/run{run}/team.log'
    raw,used,_=old.decode(path.read_bytes());assert used==path.stat().st_size
    ranges=next(c for t,h,c in raw if t==3)
    labels=[]
    for line in (root/f'runs/submit/run{run}/customers.txt').read_text().splitlines():
        network,name=line.split(maxsplit=1);labels.append((ipaddress.ip_network(network),name))
    labels.sort(key=lambda x:-x[0].prefixlen)
    def name(ip):return next((s for n,s in labels if ipaddress.ip_address(ip) in n),'unknown')
    totals=defaultdict(Counter);series=defaultdict(Counter);explicit=[]
    for tag,h,cells in old.filled(raw):
        if tag not in (4,18):continue
        for customer,cls,packets,bytes_ in cells:
            if not customer or (cls&63)>3:continue
            ip,prefix=ranges[customer-1]
            who=name(ip);key=(who,h[0],bool(cls&64),cls&3)
            totals[key]['packets']+=packets;totals[key]['bytes']+=bytes_
            series[who,str(ipaddress.ip_address(ip))+'/'+str(prefix),h[0],cls&3,bool(cls&64)][h[1]]+=packets
    wanted={'Vault',"Vault's peer",'Fastly','Cloudflare','Cloudflare users','Home users','Fortnite player','Cam-A','Cam-B','Sync','Steam'}
    for tag,h,cells in raw:
        if tag not in (4,18):continue
        for customer,cls,packets,bytes_ in cells:
            if customer and cls&128 and h[1]==0:
                ip,prefix=ranges[customer-1]
                if name(ip) in {'Vault',"Vault's peer",'Cam-B','Steam'}:
                    explicit.append(dict(name=name(ip),switch=h[0],class_code=cls,packets=packets,bytes=bytes_))
    drop={h[1]:next((p for port,p,reports in c if port==2),0) for t,h,c in raw if t==8 and h[0]==6}
    links={h[1]:next((b for port,b in c if port==1),0) for t,h,c in raw if t==9 and h[0]==7}
    def lag(data,k):
        pairs=[(data[t],data[t+k]) for t in sorted(data) if t+k in data]
        return dict(compared=len(pairs),equal=sum(a==b for a,b in pairs))
    pairs=[(h[0],h[1],a,b) for t,h,c in raw if t==6 for a,b in c]
    fort=[]
    for (who,cidr,sw,cls,received),values in series.items():
        if who=='Fortnite player' and cls==2 and not received:
            bins=[values[t] for t in range(39)]
            cycles=[sum(bins[t:t+5]) for t in range(0,35,5)]
            fort.append(dict(cidr=cidr,switch=sw,bins=bins,cycles=cycles,
                first_20=sum(bins[:20]),first_35=sum(bins[:35])))
    return dict(bytes=used,sha256=sha(path),fortnite=fort,zero_sequence_explicit=explicit,
        held_totals=[dict(name=k[0],switch=k[1],received=k[2],class_code=k[3],**v) for k,v in sorted(totals.items()) if k[0] in wanted],
        camera_drop_series=drop,camera_link_series=links,
        camera_lag19=dict(drops=lag(drop,19),link_bytes=lag(links,19)),
        pair_rows=len(pairs),pairs_first_2s=sum(t<2 for sw,t,a,b in pairs),
        home_to_fastly_pairs=sum(name(a)=='Home users' and name(b)=='Fastly' for sw,t,a,b in pairs))

def vault_results():
    results={}
    for path in sorted((ROOT/'runs/local-run3').glob('decision-vault*/*.audit.json')):
        stem=Path(str(path).removesuffix('.audit.json'))
        audit=json.loads(path.read_text());team=Path(str(stem)+'.team')
        assert sha(team)==audit['team_sha256']
        records,used,_=new.decode_records(team.read_bytes());assert used==team.stat().st_size
        rows=new.normalize_records(records)
        basic={r['cutoff_tick']:r for r in rows if r['kind']=='basic' and r['switch']==3 and r['port']==102 and r['direction']=='ingress'}
        repeats={r['cutoff_tick']:r for r in rows if r['kind']=='repeat_cumulative' and r['switch']==3 and r['port']==102}
        end=repeats[390];windows=[]
        for t in range(80,361,40):
            p=basic[t]['packets']-basic[t-40]['packets']
            a=repeats.get(t,{'equal':0,'below':0});b=repeats.get(t-40,{'equal':0,'below':0})
            windows.append(dict(start=(t-40)/10,end=t/10,packets=p,equal=a['equal']-b['equal'],below=a['below']-b['below']))
        results[path.name.removesuffix('-load1.0.audit.json')]=dict(audit=audit,
            collector=dict(packets=basic[390]['packets'],equal=end['equal'],below=end['below'],windows=windows))
    return results

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--truth-root',type=Path,required=True);args=parser.parse_args()
    result=dict(truth={str(run):truth_run(args.truth_root,run) for run in (1,2)},vault=vault_results(),
        provenance={str(p.relative_to(ROOT)):sha(p) for p in [Path(__file__),ROOT/'scripts/stress-check.py',ROOT/'scripts/run3-validation.py',ROOT/'scripts/run3-decision-replays.py',ROOT/'src/flow.rs',ROOT/'src/app.rs',ROOT/'src/sim/plant.rs']})
    print(json.dumps(result,indent=2))
