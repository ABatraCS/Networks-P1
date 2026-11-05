#!/usr/bin/env python3
"""Audit original truth evidence without fabricating missing exact-size counters."""
import importlib.util
import json
import subprocess
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
spec=importlib.util.spec_from_file_location('decode',ROOT/'scripts/stress-check.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
OUT=ROOT/'runs/netflix-side-validation'
reports=[]
for run in ['run1','run2']:
 path=ROOT/f'runs/submit/{run}/team.log';data=path.read_bytes()
 decoded,used,_=m.decode(data);assert used==len(data)
 ranges=next(c for t,h,c in decoded if t==3)
 customer=ranges.index((0x0a114800,24))+1
 series=defaultdict(lambda:[0,0,0]);seen=set()
 for tag,head,cells in m.filled(decoded):
  if tag not in (4,18) or head[0]!=3:continue
  sec=head[1];seen.add(sec)
  for c,k,p,b in cells:
   if c!=customer:continue
   if k&0x7f==1:series[sec][0]+=p;series[sec][1]+=b
   if k&0x7f==0x43:series[sec][2]+=p
 assert seen==set(range(39)),(run,seen)
 details=[]
 for sec in range(39):
  n,b,a=series[sec];small=(1000*n-b)/800;main=n-small
  details.append(dict(second=sec,tcp_packets=n,tcp_bytes=b,acks=a,inferred_small=small,inferred_main=main,
                      rate_predicate=main>=100 and small>=2 and small*10<=main,
                      valid_two_size_mixture=small.is_integer() and 0<=small<=n))
 eligible=details[1:];main=sum(r['inferred_main'] for r in eligible);small=sum(r['inferred_small'] for r in eligible);acks=sum(r['acks'] for r in eligible)
 good=sum(r['rate_predicate'] for r in eligible)
 conditional=all(r['valid_two_size_mixture'] for r in eligible) and good>=35 and small>=76 and abs(main-acks)<=max(5,small/5)
 result=subprocess.run([str(ROOT/'target/release/competitive_net_sim'),'detect',str(ROOT/'runs/submit/claim-netflix-side/detect.wasm'),str(path)],capture_output=True,text=True,check=True)
 reports.append(dict(run=run,decoded_bytes=used,wasm_result=result.stdout.strip(),wasm_interpretation='incompatible log format; not an egg absence result',
  full_run_packets=sum(r['tcp_packets'] for r in details),full_run_bytes=sum(r['tcp_bytes'] for r in details),full_run_acks=sum(r['acks'] for r in details),
  conditional_rate_and_ack_pass=conditional,qualifying_seconds=good,tested_seconds=38,
  inferred_small_excluding_startup=small,inferred_main_excluding_startup=main,acks_excluding_startup=acks,
  ack_difference=abs(main-acks),ack_tolerance=max(5,small/5),
  unavailable=['exact 200-byte packet count','exact 1000-byte packet count','other TCP size count','small/main destination agreement'],seconds=details))
OUT.mkdir(exist_ok=True,parents=True)
(OUT/'TRUTH-CHECK.json').write_text(json.dumps(reports,indent=2)+'\n')
lines=['Original truth-log checks. No conversion to the new claim format.','The 1000/200-byte mixture is an assumption; run2 counts are held estimates.']
for r in reports:
 lines += [f"{r['run']}: fully decoded {r['decoded_bytes']} bytes; packaged WASM={r['wasm_result']} (format rejection)",
 f"  conditional rate/ACK predicates={'PASS' if r['conditional_rate_and_ack_pass'] else 'FAIL'}; qualifying seconds {r['qualifying_seconds']}/38",
 f"  excluding startup: inferred main={r['inferred_main_excluding_startup']}, small={r['inferred_small_excluding_startup']}, ACKs={r['acks_excluding_startup']}",
 f"  |main-ACK|={r['ack_difference']} <= tolerance {r['ack_tolerance']}"]
lines+=['Exact size bins, absence of other sizes, and destination-conditioned counts are unavailable.','Conclusion: conditional evidence check only, NOT an end-to-end truth-log detector pass.']
text='\n'.join(lines)+'\n';print(text,end='');(OUT/'TRUTH-CHECK.txt').write_text(text)
