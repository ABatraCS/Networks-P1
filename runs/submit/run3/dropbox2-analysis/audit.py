"""Recompute Dropbox-2 evidence from all three truth logs; no claim execution."""
import argparse, collections, csv, hashlib, importlib.util, ipaddress, json, sys, subprocess
from pathlib import Path
OUT=Path(__file__).resolve().parent
ROOT=OUT.parents[3]
def mod(name,path):
 s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def csvout(name,rows):
 if not rows:return
 with (OUT/name).open('w') as f:
  w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
def main():
 p=argparse.ArgumentParser();p.add_argument('--decoder-root',type=Path,required=True);a=p.parse_args()
 dp=a.decoder_root/'scripts/run3-validation.py';sys.path.insert(0,str(dp.parent));new=mod('new',dp);old=mod('old',ROOT/'scripts/stress-check.py')
 nets=[(ipaddress.ip_network(l.split()[0]),l.split(None,1)[1]) for l in (OUT.parent/'customers.txt').read_text().splitlines()];nets.sort(key=lambda v:-v[0].prefixlen)
 def owner(ip):return next((name for net,name in nets if ipaddress.ip_address(ip) in net),'?')
 inputs=[];oldrows=[];links=[];routes=[];pairs=[];allrecords={}
 for run,path in [(1,ROOT/'submissions/run1/team.log'),(2,ROOT/'runs/submit/run2/team.log'),(3,OUT.parent/'team.log')]:
  raw=path.read_bytes();rs,used,_=(old.decode(raw) if run<3 else new.decode_records(raw));assert used==len(raw)
  allrecords[run]=rs;inputs.append(dict(run=run,path=str(path.relative_to(ROOT)),sha256=sha(path),bytes=used,records=len(rs)))
  ranges=next(cs for t,h,cs in rs if t==3)
  if run<3:
   explicit={(h[0],h[1],c,k):(n,b)for t,h,cs in rs if t in (4,18)for c,k,n,b in cs}
   for t,h,cs in old.filled(rs):
    if t in (4,18):
     for c,k,n,b in cs:
      name=owner(ranges[c-1][0]) if c else '?'
      if name in ('Dropbox-2',"Dropbox-2's peer",'Backup',"Backup's peer"):
       oldrows.append(dict(run=run,switch=h[0],second=h[1],owner=name,prefix=str(ipaddress.ip_network(ranges[c-1])),packet_class=k&63,direction='egress'if k&64 else'ingress',packets=n,bytes=b,explicit=(h[0],h[1],c,k)in explicit))
    if t==10:
     for c,direction,ports in cs:
      if c and owner(ranges[c-1][0])in('Dropbox-2',"Dropbox-2's peer",'Backup',"Backup's peer"):
       routes.append(dict(run=run,switch=h[0],second=h[1],owner=owner(ranges[c-1][0]),direction=direction,ports_bitmap=ports))
    if t==6:
     for src,dst in cs:
      if owner(src)=='Dropbox-2'or owner(dst)=='Dropbox-2':pairs.append(dict(run=run,switch=h[0],first_logged_second=h[1],src=str(ipaddress.ip_address(src)),dst=str(ipaddress.ip_address(dst))))
  for t,h,cs in rs:
   if t==8 and h[0]in(12,13):
    for port,drop,report in cs:links.append(dict(run=run,kind='drops',switch=h[0],second=h[1],port=port,v1=drop,v2=report,v3='',v4=''))
   if t==9 and h[0]in(12,13):
    for port,b in cs:links.append(dict(run=run,kind='received_bytes',switch=h[0],second=h[1],port=port,v1=b,v2='',v3='',v4=''))
   if t in(5,12)and h[0]in(12,13):
    for port,peer,n,lo,mid,hi in cs:
     if peer in(12,13):links.append(dict(run=run,kind='keepalive',switch=h[0],second=h[1],port=port,v1=n,v2=lo,v3=mid,v4=hi))
 csvout('older-traffic.csv',oldrows);csvout('link-seconds.csv',links);csvout('older-routes.csv',routes);csvout('older-pairs.csv',pairs)
 rows=new.normalize_records(allrecords[3]);selected=[r for r in rows if r['switch']in(12,13)and (r.get('port')in(103,106)if r['switch']==12 else r.get('port')in(101,102))]
 (OUT/'raw-endpoints.json').write_text(json.dumps(selected,indent=2)+'\n')
 def get(kind,sw,port,t,direction=''):
  hits=[r for r in rows if r['kind']==kind and r['switch']==sw and r.get('port')==port and r.get('cutoff_tick')==t and r.get('direction','')==direction]
  assert hits and all(r==hits[0]for r in hits),(kind,sw,port,t,direction,hits);return hits[0]
 def diff(kind,sw,port,t,field,direction=''):
  b=get(kind,sw,port,t,direction);a=get(kind,sw,port,t-40,direction);assert b[field]>=a[field];return b[field]-a[field]
 windows=[]
 for t in range(40,361,40):
  w=dict(start_s=t/10-4,end_s=t/10)
  for label,sw,port,direction,size in [('sent',12,106,'ingress',1000),('peer_offered',13,102,'egress',1000),('acks_back',12,106,'egress',40),('acks_sent',13,102,'ingress',40),('backup_sent',12,103,'ingress',1000),('backup_peer_offered',13,101,'egress',1000)]:
   b=diff('basic',sw,port,t,'bytes',direction);assert b%size==0;w[label]=b//size
  if t==40:
   # Repeat snapshots only emit after a nonzero count. Initial registers are zero;
   # mark this inference rather than inventing an explicit baseline record.
   v=get('repeat_cumulative',12,106,t);w['equal']=v['equal'];w['below']=v['below'];w['repeat_baseline']='zero initialization; no t=0 repeat record'
  else:
   w['equal']=diff('repeat_cumulative',12,106,t,'equal');w['below']=diff('repeat_cumulative',12,106,t,'below');w['repeat_baseline']='two explicit snapshots'
  w['repeat_pct']=100*(w['equal']+w['below'])/w['sent']if w['sent']else''
  w['not_equal_or_below']=w['sent']-w['equal']-w['below'];w['endpoint_shortfall']=w['sent']-w['peer_offered']
  w['port_drops']=sum(a for tag,h,cs in allrecords[3]if tag==8 and h[0]==12 and t/10-4<=h[1]<t/10 for p,a,b in cs if p==2)
  w['source_cutoff_ns']=get('basic',12,106,t,'ingress')['cutoff_ns'];w['peer_cutoff_ns']=get('basic',13,102,t,'egress')['cutoff_ns']
  assert get('repeat_cumulative',12,106,t)['cutoff_ns']==w['source_cutoff_ns']
  windows.append(w)
 csvout('run3-windows.csv',windows)
 repeat_seconds=[]
 rr=sorted([r for r in rows if r['kind']=='repeat_cumulative'and r['switch']==12 and r['port']==106],key=lambda r:r['cutoff_ns'])
 for a,b in zip(rr,rr[1:]):
  assert b['cutoff_tick']-a['cutoff_tick']==10
  repeat_seconds.append(dict(start_s=a['cutoff_tick']/10,end_s=b['cutoff_tick']/10,equal=b['equal']-a['equal'],below=b['below']-a['below']))
 csvout('run3-repeat-seconds.csv',repeat_seconds)
 status=[r for r in rows if r['kind']in('status','summary_end','pair_coverage','counter_reset')and r['switch']in(12,13)]
 ips={r['src']for r in selected if r['kind']=='source_port'and ((r['switch'],r['port'])in((12,106),(13,102)))}
 run3pairs=[dict(r,src=str(ipaddress.ip_address(r['src'])),dst=str(ipaddress.ip_address(r['dst']))) for r in rows if r['kind']=='pair'and(r['src']in ips or r['dst']in ips)]
 historical_sources={path:hashlib.sha256(subprocess.check_output(['git','show',f'bc1c79a:{path}'],cwd=ROOT)).hexdigest() for path in ['src/flow.rs','src/app.rs','examples/our_logger/src/run3_discovery.rs','examples/our_logger/src/run3.rs']}
 summary=dict(logger_build_commit='bc1c79a',historical_source_sha256=historical_sources,inputs=inputs,provenance={str(p):sha(p)for p in[Path(__file__),dp,ROOT/'scripts/stress-check.py',OUT.parent/'customers.txt',ROOT/'src/flow.rs',ROOT/'src/app.rs',ROOT/'examples/our_logger/src/run3_discovery.rs']},run3_pairs=run3pairs,status=status,
 final_ack_counters=[r for r in selected if r['kind']=='acks'],run3_totals={k:sum(w[k]for w in windows)for k in('sent','peer_offered','acks_back','acks_sent','equal','below','endpoint_shortfall','port_drops')},
 caveats=['Older traffic is held reconstruction; explicit field preserves update versus carried values.','Run3 windows are shifted by approximately 2 ms; port drops use nominal whole seconds.','Run3 per-port repeats mix streams and skip sequence zero; not a retransmission or unique-delivery ledger.','Old routes and names are supporting cross-run evidence, not a route measurement in run3.'])
 (OUT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps(dict(inputs=inputs,totals=summary['run3_totals'],windows=windows),indent=2))
if __name__=='__main__':main()
