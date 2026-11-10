"""Compare all named host attachments, keeping ACKs separate from traffic totals."""
import argparse, collections, csv, hashlib, importlib.util, ipaddress, json, sys
from pathlib import Path
OUT=Path(__file__).resolve().parent
ROOT=OUT.parents[3]
def module(name,p):
 s=importlib.util.spec_from_file_location(name,p);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def write_csv(name,rows):
 with(OUT/name).open('w')as f:
  w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
def main():
 p=argparse.ArgumentParser();p.add_argument('--decoder-root',type=Path,required=True);a=p.parse_args()
 decoder=a.decoder_root/'scripts/run3-validation.py';sys.path.insert(0,str(decoder.parent));new=module('new',decoder);old=module('old',ROOT/'scripts/stress-check.py')
 namespath=OUT.parent/'customers.txt';nets=[(ipaddress.ip_network(l.split()[0]),l.split(None,1)[1])for l in namespath.read_text().splitlines()];nets.sort(key=lambda v:-v[0].prefixlen)
 def owner(ip):return next((n for net,n in nets if ipaddress.ip_address(ip)in net),'?')
 inputs=[];legacy=[];pairs=[]
 for run,path in[(1,ROOT/'submissions/run1/team.log'),(2,ROOT/'runs/submit/run2/team.log'),(3,OUT.parent/'team.log')]:
  raw=path.read_bytes();rs,n,_=old.decode(raw)if run<3 else new.decode_records(raw);assert n==len(raw)
  inputs.append(dict(run=run,path=str(path.relative_to(ROOT)),bytes=n,sha256=sha(path)))
  if run==3:break
  ranges=next(cs for tag,h,cs in rs if tag==3)
  explicit={(h[0],h[1],c,k)for tag,h,cs in rs if tag in(4,18)for c,k,pk,b in cs}
  for tag,h,cs in old.filled(rs):
   if tag in(4,18):
    for c,k,pk,b in cs:
     if not c:continue
     prefix=str(ipaddress.ip_network(ranges[c-1]))
     legacy.append(dict(run=run,switch=h[0],second=h[1],prefix=prefix,owner=owner(ranges[c-1][0]),direction='egress'if k&64 else'ingress',packet_class=k&63,seq_zero_class=bool(k&128),packets=pk,bytes=b,explicit=(h[0],h[1],c,k)in explicit))
   if tag==6:
    for src,dst in cs:
     if src!=dst:pairs.append(dict(run=run,switch=h[0],src=str(ipaddress.ip_address(src)),src_owner=owner(src),dst=str(ipaddress.ip_address(dst)),dst_owner=owner(dst),packet_class='unknown',first_logged_second=h[1]))
 write_csv('older-traffic.csv',legacy)
 rows=new.normalize_records(rs);mapping=collections.defaultdict(set);points={};ack={};repeat=collections.defaultdict(list)
 for r in rows:
  kind=r['kind']
  if kind=='source_port':mapping[r['switch'],r['port']].add(r['src'])
  if kind=='pair'and r['src']!=r['dst']:pairs.append(dict(run=3,switch=r['switch'],src=str(ipaddress.ip_address(r['src'])),src_owner=owner(r['src']),dst=str(ipaddress.ip_address(r['dst'])),dst_owner=owner(r['dst']),packet_class=r['class'],first_logged_second='not recorded'))
  if kind=='basic':
   k=(r['switch'],r['port'],r['direction'],r['cutoff_tick']);assert k not in points or points[k]==r;points[k]=r
  if kind=='acks':
   k=(r['switch'],r['port'],r['direction'],r['cutoff_tick']);assert k not in ack or ack[k]==r;ack[k]=r
  if kind=='repeat_cumulative':repeat[r['switch'],r['port']].append(r)
 write_csv('observed-pairs.csv',pairs)
 windows=[];endpoints=[]
 ports=sorted({(sw,port)for sw,port,di,t in points if port>=100})
 for sw,port in ports:
  ips=mapping[sw,port];names='; '.join(sorted({owner(ip)for ip in ips}))or'?'
  ep=dict(switch=sw,port=port,owner=names,learned_ips='; '.join(str(ipaddress.ip_address(ip))for ip in sorted(ips)))
  for di in('ingress','egress'):
   series=sorted((t,r)for (s,p,d,t),r in points.items()if(s,p,d)==(sw,port,di))
   for(ta,ra),(tb,rb)in zip(series,series[1:]):
    assert tb-ta==40
    windows.append(dict(switch=sw,port=port,owner=names,direction=di,start_tick=ta,end_tick=tb,start_ns=ra['cutoff_ns'],end_ns=rb['cutoff_ns'],packets=rb['packets']-ra['packets'],bytes=rb['bytes']-ra['bytes']))
   t,r=series[-1];ep[di+'_cutoff_ns']=r['cutoff_ns'];ep[di+'_packets']=r['packets'];ep[di+'_bytes']=r['bytes'];ar=ack.get((sw,port,di,t));ep[di+'_acks']=ar['packets']if ar else'unknown'
  reps=sorted(repeat[sw,port],key=lambda r:r['cutoff_ns']);at36=[r for r in reps if r['cutoff_ns']<=36_100_000_000]
  ep['repeat_equal_at_latest_le36']=at36[-1]['equal']if at36 else'not recorded';ep['repeat_below_at_latest_le36']=at36[-1]['below']if at36 else'not recorded';ep['repeat_cutoff_ns']=at36[-1]['cutoff_ns']if at36 else''
  endpoints.append(ep)
 write_csv('run3-host-windows.csv',windows);write_csv('run3-endpoints.csv',endpoints)
 sync=[]
 for port in(101,102):
  bins={r['tick']:new.count_range(r['code'])for r in rows if r['kind']=='sync'and r['switch']==1 and r['port']==port and r['direction']=='ingress'and r['class']==1 and r['valid']}
  assert set(bins)==set(range(180,280))
  for t,(lo,hi)in sorted(bins.items()):sync.append(dict(port=port,tick=t,packets_lo=lo,packets_hi=hi))
 write_csv('sync-fine.csv',sync)
 source_names=collections.defaultdict(list)
 for net,name in nets:
  if "peer"not in name:source_names[name].append(str(net))
 meta=dict(inputs=inputs,host_ports=len(ports),run3_windows=len(windows),repeated_source_labels={n:v for n,v in source_names.items()if len(v)>1},
 source_hashes={str(p):sha(p)for p in[Path(__file__),decoder,ROOT/'scripts/stress-check.py',namespath]},
 limitations=['All labels use the supplied run3 names file and longest-prefix matching.','Port totals include ACKs and startup announcements. ACK totals are separately retained; do not treat raw port traffic as data.','Pair inventories and learned source identities can be incomplete. Old pair timestamps are first logged observations, not flow starts.','Old counters can be held estimates; explicit-update flags retained. Unknown ranges in old logs cannot be identified retroactively.','No per-packet trace or complete fine history exists for all hosts; equal four-second totals do not establish equal subsecond behavior.'])
 (OUT/'summary.json').write_text(json.dumps(meta,indent=2)+'\n');print(json.dumps(meta,indent=2))
if __name__=='__main__':main()
