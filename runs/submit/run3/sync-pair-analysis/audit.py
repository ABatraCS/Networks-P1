"""Audit both Syncs, including all fine classes, ACK alignment and link events.
The ordinary schedule below is a fitted explanation, not the hidden world.
"""
import argparse,csv,hashlib,importlib.util,ipaddress,json,sys
from pathlib import Path
OUT=Path(__file__).resolve().parent
ROOT=OUT.parents[3]
def module(name,p):
 s=importlib.util.spec_from_file_location(name,p);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def csvout(name,rows):
 with(OUT/name).open('w')as f:
  w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
def main():
 ap=argparse.ArgumentParser();ap.add_argument('--decoder-root',type=Path,required=True);a=ap.parse_args();dp=a.decoder_root/'scripts/run3-validation.py';sys.path.insert(0,str(dp.parent));d=module('decoder',dp);old=module('old',ROOT/'scripts/stress-check.py')
 raw=OUT.parent/'team.log';rs,n,_=d.decode_records(raw.read_bytes());assert n==raw.stat().st_size;rows=d.normalize_records(rs)
 fine=[];actual={}
 for r in rows:
  if r['kind']=='sync':
   assert r['valid'];lo,hi=d.count_range(r['code']);assert lo==hi
   k=(r['port'],r['direction'],r['class'],r['tick']);assert k not in actual;actual[k]=lo
   fine.append(dict(port=r['port'],direction=r['direction'],packet_class=r['class'],tick=r['tick'],packets=lo))
 assert len(fine)==1600
 csvout('fine-all-classes.csv',fine)
 # A 1 s on / 3 s off sender starting at 20 s; known public demand shape.
 # Fitted rate choices and constant delays are illustrative, not measurements.
 model={k:0 for k in actual};parameters={101:63.75,102:69.375}
 for port,rate in parameters.items():
  for start in(20,24,28):
   seq=0
   while seq/rate<1:
    source_at=start+seq/rate+.0013
    for direction,cls,at in [('ingress',1,source_at),('egress',3,source_at+.003)]:
     tick=int((at-.002001984)*10)
     if(port,direction,cls,tick)in model:model[port,direction,cls,tick]+=1
    seq+=1
 assert model==actual
 bins=[]
 for t in range(180,280):bins.append(dict(start_s=t/10,end_s=(t+1)/10,data101=actual[101,'ingress',1,t],ack101=actual[101,'egress',3,t],data102=actual[102,'ingress',1,t],ack102=actual[102,'egress',3,t]))
 csvout('data-and-acks.csv',bins)
 assert [r['start_s']for r in bins if r['data101']]==[r['start_s']for r in bins if r['data102']]
 def get(kind,sw,port,t,direction=''):
  hits=[r for r in rows if r['kind']==kind and r['switch']==sw and r.get('port')==port and r.get('cutoff_tick')==t and r.get('direction','')==direction];assert hits and all(r==hits[0]for r in hits);return hits[0]
 endpoints=[]
 for port,peer in[(101,102),(102,100)]:
  for tick in range(0,361,40):
   ss=get('basic',1,port,tick,'ingress');sa=get('basic',1,port,tick,'egress');pd=get('basic',6,peer,tick,'egress');pa=get('basic',6,peer,tick,'ingress')
   assert ss['cutoff_ns']==sa['cutoff_ns']==pd['cutoff_ns']==pa['cutoff_ns']
   assert ss['bytes']%1000==pd['bytes']%1000==sa['bytes']%40==pa['bytes']%40==0
   endpoints.append(dict(port=port,peer_port=peer,tick=tick,cutoff_ns=ss['cutoff_ns'],data_emitted=ss['bytes']//1000,peer_offered=pd['bytes']//1000,peer_acks=pa['bytes']//40,acks_back=sa['bytes']//40))
  assert get('repeat_cumulative',1,port,390)['equal']==get('repeat_cumulative',1,port,390)['below']==0
 csvout('endpoint-cutoffs.csv',endpoints)
 selected=[r for r in rows if ((r['switch']==1 and r.get('port')in(101,102))or(r['switch']==6 and r.get('port')in(100,102)))and r['kind']in('source_port','acks','repeat_cumulative')]
 events=[];latencies=[];drop_coverage={1:set(),6:set()};nonzero=[]
 for tag,h,cells in rs:
  if tag in(19,20)and(h[0],h[1])in((1,6),(6,1)):events.append(dict(event='silent'if tag==19 else'heard',switch=h[0],peer=h[1],port=h[2],reported_ms=h[3]))
  if tag in(5,12)and h[0]in(1,6):
   for port,peer,count,lo,med,hi in cells:
    if peer in(1,6)and peer!=h[0]:latencies.append(dict(switch=h[0],peer=peer,port=port,end_second=h[1],count=count,p1_units=lo,p50_units=med,p99_units=hi,unit_us=10 if tag==12 else 1))
  if tag==8 and h[0]in(1,6):
   drop_coverage[h[0]].add(h[1])
   for p,customer,report in cells:
    if customer or report:nonzero.append(dict(switch=h[0],second=h[1],port=p,customer=customer,report=report))
 csvout('link-events.csv',events);csvout('link-latency.csv',latencies)
 old_details=[];inputs=[dict(run=3,bytes=n,sha256=sha(raw))]
 for run,path in[(1,ROOT/'submissions/run1/team.log'),(2,ROOT/'runs/submit/run2/team.log')]:
  rec,used,_=old.decode(path.read_bytes());assert used==path.stat().st_size;inputs.append(dict(run=run,bytes=used,sha256=sha(path)));ranges=next(c for t,h,c in rec if t==3)
  nets=[ipaddress.ip_network('10.45.163.0/24'),ipaddress.ip_network('10.23.92.0/24'),ipaddress.ip_network('10.53.116.0/24'),ipaddress.ip_network('10.42.31.0/24')]
  explicit={(h[0],h[1],c,k)for t,h,cells in rec if t in(4,18)for c,k,pk,b in cells}
  for tag,h,cells in old.filled(rec):
   if tag in(4,18)and h[0]in(1,6):
    for c,k,pk,b in cells:
     if c and ipaddress.ip_network(ranges[c-1])in nets:old_details.append(dict(run=run,switch=h[0],second=h[1],prefix=str(ipaddress.ip_network(ranges[c-1])),direction='egress'if k&64 else'ingress',packet_class=k&63,seq_zero=bool(k&128),packets=pk,bytes=b,explicit=(h[0],h[1],c,k)in explicit))
 csvout('older-traffic.csv',old_details)
 summary=dict(inputs=inputs,parameters=dict(fitted_rates_pps=parameters,demand_start_s=20,on_s=1,off_s=3,source_arrival_delay_ms=1.3,post_source_ack_delay_ms=3,snapshot_offset_ns=2001984),ordinary_model_matches=dict(exact_fine_cells=1600,total_fine_cells=len(fine),note='Fitted explanatory model, not independent prediction, hidden-world recovery, or full-network simulation.'),source_mappings_acks_repeats=selected,drop_coverage={s:sorted(v)for s,v in drop_coverage.items()},nonzero_S1_S6_drops=nonzero,status=[r for r in rows if r['kind']in('status','timing_bounds')and r['switch']in(1,6)],provenance={str(p):sha(p)for p in[Path(__file__),dp,ROOT/'scripts/stress-check.py']})
 (OUT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print('All logs decode. 1,600 fine cells match the fitted ordinary schedule. Both repeat counters are explicitly zero at 39 s.')
if __name__=='__main__':main()
