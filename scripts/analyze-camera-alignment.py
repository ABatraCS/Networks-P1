#!/usr/bin/env python3
"""Retrospective evidence check, not execution of a new logger on old logs."""
import argparse,hashlib,importlib.util,ipaddress,json,sys
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--decoder-root',type=Path,required=True);a=p.parse_args()
root=Path(__file__).resolve().parents[1];sys.path.insert(0,str(a.decoder_root/'scripts'))
spec=importlib.util.spec_from_file_location('decoder',a.decoder_root/'scripts/run3-validation.py');d=importlib.util.module_from_spec(spec);spec.loader.exec_module(d)
raw=(root/'runs/submit/run3/team.log').read_bytes();records,used,_=d.decode_records(raw);assert used==len(raw)
rows=d.normalize_records(records);cells={}
for ip in ['10.31.27.44','10.19.251.119']:
 key=int(ipaddress.ip_address(ip));values={}
 for r in rows:
  if r['kind']=='camera' and r['switch']==6 and r['src']==key and r['observation']=='source_ip_emission' and r['valid']:
   value=d.count_range(r['code']);assert r['tick'] not in values or values[r['tick']]==value;values[r['tick']]=value
 assert set(values)==set(range(150,250));cells[ip]=values
x,y=cells.values();assert x==y
bursts=[]
for tick in range(150,250):
 if x[tick][1]==0:continue
 if not bursts or tick!=bursts[-1][-1]+1:bursts.append([])
 bursts[-1].append(tick)
results=[]
for b in bursts:
 if b[0]==150 or b[-1]==249:continue
 lower=max((x[i][0]+y[i][0])*1000*80 for i in b)
 upper=max((x[i][1]+y[i][1])*1000*80 for i in b)
 results.append(dict(start_s=b[0]/10,end_s=(b[-1]+1)/10,combined_peak_lower_bps=lower,combined_peak_upper_bps=upper,over10_lower=lower>10_000_000))
report=dict(source_sha256=hashlib.sha256(raw).hexdigest(),decoded_bytes=used,coverage='[15,25) seconds, 100 ms quantized counts; 1000 B data packets',identical_histories=True,aligned_overloaded_bursts=sum(r['over10_lower'] for r in results),bursts=results,note='Retrospective partial-coverage support only. Historical format cannot execute the new complete-capture detector.')
out=root/'runs/camera-alignment-v2-validation';out.mkdir(exist_ok=True,parents=True);(out/'TRUTH.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report,indent=2))
