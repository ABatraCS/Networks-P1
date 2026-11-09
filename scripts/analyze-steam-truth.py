#!/usr/bin/env python3
"""Retrospective run3 evidence. Does not pretend old telemetry is a new logger log."""
import argparse,hashlib,importlib.util,ipaddress,json,sys
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--decoder-root',type=Path,required=True);p.add_argument('--output',type=Path,default=Path('runs/steam-headroom-validation/truth-evidence.json'));a=p.parse_args()
sys.path.insert(0,str(a.decoder_root/'scripts'));path=a.decoder_root/'scripts/run3-validation.py'
s=importlib.util.spec_from_file_location('decoder',path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
raw=Path('runs/submit/run3/team.log').read_bytes();records,used,_=m.decode_records(raw);assert used==len(raw);rows=m.normalize_records(records)
nets=[(ipaddress.ip_network(line.split()[0]),line.split(None,1)[1])for line in Path('runs/submit/run3/customers.txt').read_text().splitlines()]
def name(ip):return next(n for net,n in sorted(nets,key=lambda x:-x[0].prefixlen) if ipaddress.ip_address(ip) in net)
maps={(r['switch'],r['port']):name(r['src'])for r in rows if r['kind']=='source_port'}
source=next(k for k,v in maps.items()if v=='Steam');peer=next(k for k,v in maps.items()if v=="Steam's peer")
result={}
for label,(sw,port),direction in [('source',source,'ingress'),('peer_offered',peer,'egress')]:
 samples={r['cutoff_tick']:r for r in rows if r['kind']=='basic' and r['switch']==sw and r['port']==port and r['direction']==direction};samples=sorted(samples.values(),key=lambda r:r['cutoff_tick']);bins=[]
 for x,y in zip(samples,samples[1:]):
  dt=(y['cutoff_ns']-x['cutoff_ns'])/1e9
  if dt>0:bins.append(dict(start=x['cutoff_ns']/1e9,end=y['cutoff_ns']/1e9,bytes=y['bytes']-x['bytes'],bps=(y['bytes']-x['bytes'])*8/dt))
 peak=max(b['bps']for b in bins);low=[b for b in bins if b['bps']<peak/4];duration=sum(b['end']-b['start']for b in low);avg=sum(b['bytes']*8 for b in low)/duration
 result[label]=dict(switch=sw,port=port,windows=bins,peak_bps=peak,low_phase_average_bps=avg,gap_bps=peak-avg)
ports=[source,peer,(7,3),(12,0)]
result['drop_evidence']=[dict(switch=sw,port=port,covered_seconds=sorted({h[1]for tag,h,c in records if tag==8 and h[0]==sw}),nonzero=[dict(second=h[1],customer=v[1],report=v[2])for tag,h,c in records if tag==8 and h[0]==sw for v in c if v[0]==port and(v[1]or v[2])])for sw,port in ports]
result.update(log_bytes=len(raw),decoded_bytes=used,log_sha256=hashlib.sha256(raw).hexdigest(),decoder_sha256=hashlib.sha256(path.read_bytes()).hexdigest(),limitations=['Four-second cumulative host counters include all protocols/controls; offered host egress is not delivery.','Low phases selected by relative rate, not certified clean by this old log.','Run3 has no complete inter-switch byte history for the new path-load checks; no end-to-end detector pass asserted.','Source-port mapping is best effort; does not establish exclusive IP-pair ownership.'])
a.output.parent.mkdir(exist_ok=True,parents=True);a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:{f:v for f,v in result[k].items()if f!='windows'}for k in ['source','peer_offered']},indent=2))
