#!/usr/bin/env python3
"""Inventory competing dropping links in all three original truth logs."""
import argparse
import hashlib
import importlib.util
import json
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
def module(name, path):
    spec=importlib.util.spec_from_file_location(name,path)
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--decoder-root',type=Path,required=True)
    args=p.parse_args()
    old=module('old',ROOT/'scripts/stress-check.py')
    sys.path.insert(0,str(args.decoder_root/'scripts'))
    new=module('new',args.decoder_root/'scripts/run3-validation.py')
    result=[]
    for run,path in [(1,ROOT/'submissions/run1/team.log'),(2,ROOT/'runs/submit/run2/team.log'),(3,ROOT/'runs/submit/run3/team.log')]:
        raw=path.read_bytes()
        records,used,_=(old.decode(raw) if run<3 else new.decode_records(raw))
        assert used==len(raw)
        faces={(h[0],c[0]):c[1]for t,h,cs in records if t in (5,12)for c in cs}
        caps={(h[0],p):k*1000 for t,h,cs in records if t==7 for p,k in cs}
        links={(h[0],p,h[1]):b for t,h,cs in records if t==9 for p,b in cs}
        drops=defaultdict(dict);coverage=defaultdict(set)
        for t,h,cs in records:
            if t==8:
                coverage[h[0]].add(h[1])
                for port,customer,report in cs:
                    if customer:drops[h[0],port][h[1]]=customer
        directions=[]
        for (sw,port),ds in sorted(drops.items()):
            peer=faces.get((sw,port))
            rp=next((p for (s,p),v in faces.items()if s==peer and v==sw),None)
            rates=[links[peer,rp,sec]*8/caps[sw,port]*100 for sec in ds if (peer,rp,sec)in links]
            directions.append(dict(switch=sw,port=port,peer=peer,drops=sum(ds.values()),drop_seconds=len(ds),
                drops_2_to_32=sum(n for s,n in ds.items()if 2<=s<32),
                seconds_ge_10_drops_2_to_32=sum(n>=10 for s,n in ds.items()if 2<=s<32),
                received_load_pct_in_drop_seconds=[min(rates),max(rates)]if rates else None,
                received_proxy_qualifying_2_to_32=(sum(n>=10 and 0<links.get((peer,rp,s),10**20)*8/caps[sw,port]<=.7 for s,n in ds.items()if 2<=s<32) if rates else None)))
        item=dict(run=run,path=str(path.relative_to(ROOT)),sha256=hashlib.sha256(raw).hexdigest(),bytes=len(raw),decoded_bytes=used,
                  seconds_without_drop_record={str(sw):sorted(set(range(39))-secs)for sw,secs in coverage.items()},directions=directions)
        if run==3:
            rows=new.normalize_records(records)
            # All S6 host ingress, not just the two cameras. This excludes
            # transit entering S6 and is explicitly not a complete link counter.
            basics=[r for r in rows if r['kind']=='basic'and r['switch']==6 and r['direction']=='ingress']
            item['S6_host_bytes_at_36']={str(r['port']):r['bytes'] for r in basics if r['cutoff_tick']==360}
        result.append(item)
    out=ROOT/'runs/camera-drops-validation';out.mkdir(parents=True,exist_ok=True)
    data=dict(runs=result,notes=['Received-load proxy is historical evidence, not execution of the new offered-load detector.','Run1/2 drop records are sparse; absence alone does not establish a telemetry outage or a measured zero.','Run3 has no complete inter-switch load series. S5 drop reports miss seconds 30-33.'],
              decoder_hashes={str(p):hashlib.sha256(p.read_bytes()).hexdigest()for p in [ROOT/'scripts/stress-check.py',args.decoder_root/'scripts/run3-validation.py']})
    (out/'TRUTH.json').write_text(json.dumps(data,indent=2)+'\n')
    print(json.dumps(result,indent=2))
if __name__=='__main__':main()
