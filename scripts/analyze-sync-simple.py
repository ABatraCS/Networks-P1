#!/usr/bin/env python3
"""Retrospective evidence for both Syncs, not execution of the new detector."""
import argparse,hashlib,importlib.util,ipaddress,json,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def mod(name,p):
 s=importlib.util.spec_from_file_location(name,p);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m

def main():
 a=argparse.ArgumentParser();a.add_argument('--decoder-root',type=Path,required=True);a=a.parse_args()
 oldpath=ROOT/'scripts/stress-check.py';old=mod('old',oldpath);out=[]
 for run,path in [(1,ROOT/'submissions/run1/team.log'),(2,ROOT/'runs/submit/run2/team.log')]:
  raw=path.read_bytes();records,n,_=old.decode(raw);assert n==len(raw);ranges=next(c for t,h,c in records if t==3)
  wanted={i+1:str(ipaddress.ip_network(v)) for i,v in enumerate(ranges) if str(ipaddress.ip_network(v)) in ['10.23.92.0/24','10.45.163.0/24']}
  counts={c:[0]*39 for c in wanted};coverage=set()
  for t,h,cs in old.filled(records):
   if t in [4,18] and h[0]==1:
    coverage.add(h[1])
    for cust,k,p,b in cs:
     # TCP ingress, including the separate unnumbered first data packet.
     if cust in counts and (k & 0x7f)==1 and b:counts[cust][h[1]]+=p
  assert set(range(39))<=coverage
  out.append(dict(run=run,path=str(path.relative_to(ROOT)),sha256=hashlib.sha256(raw).hexdigest(),decoded_bytes=n,sources=[dict(prefix=wanted[c],early_0_to_15=sum(v[:15]),later_15_to_35=sum(v[15:35]),seconds=v) for c,v in counts.items()],note='Legacy per-range counters; run2 includes held estimates. Run1 identifies only one Sync separately.'))
 decoder=a.decoder_root/'scripts/run3-validation.py';sys.path.insert(0,str(decoder.parent));new=mod('new',decoder)
 path=ROOT/'runs/submit/run3/team.log';raw=path.read_bytes();records,n,_=new.decode_records(raw);assert n==len(raw)
 basics=[r for r in new.normalize_records(records) if r['kind']=='basic' and r['switch']==1 and r['port'] in [101,102] and r['direction']=='ingress' and r['cutoff_tick'] in [160,320,360]]
 out.append(dict(run=3,path=str(path.relative_to(ROOT)),sha256=hashlib.sha256(raw).hexdigest(),decoded_bytes=n,basic_snapshots=basics,note='Zero bytes through ~16 s establishes initial positive-size-data silence. By ~32 s, 193/211 data packets inferred from bytes/1000 exceed 150. Port aggregates, not complete exact-IP capture.'))
 data=dict(status='Retrospective evidence, not a compatible new-detector truth test',runs=out,decoder_hashes={str(p):hashlib.sha256(p.read_bytes()).hexdigest() for p in [oldpath,decoder]})
 (ROOT/'runs/sync-simple-validation/TRUTH.json').write_text(json.dumps(data,indent=2)+'\n')
 print(json.dumps(out[:2],indent=2))
if __name__=='__main__':main()
