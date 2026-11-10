#!/usr/bin/env python3
"""Same-author hypothesis tests; expectations fixed before detector execution."""
import concurrent.futures, hashlib, importlib.util, json, struct, subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/camera-alignment-v2-validation'
CRATE=ROOT/'examples/camera_alignment'
SIM=ROOT/'target/release/competitive_net_sim'
SW=CRATE/'target/switch/wasm32-unknown-unknown/release/camera_alignment.wasm'
DE=CRATE/'target/detect/wasm32-unknown-unknown/release/camera_alignment.wasm'
spec=importlib.util.spec_from_file_location('traffic',ROOT/'scripts/make-traffic-worlds.py'); t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
CASES=[
 ('aligned',True,{}),('addresses',True,{'shuffle':True}),
 ('phase',True,{'phase':137}),('small-offset',True,{'offset':45}),
 ('period700',True,{'period':700}),('period1300',True,{'period':1300}),
 ('small-packets',True,{'size':200}),('udp',True,{'proto':'udp'}),
 ('normal-queue',True,{'queue':40}),('deep-queue',True,{'queue':400}),
 ('preset-tcp',True,{'preset':True}),('low-load',True,{'rate':6}),
 ('staggered',False,{'offset':475}),('overlap-late-start',False,{'offset':250,'width':400}),
 ('below-capacity',False,{'rate':3}),('one-sender',False,{'sources':1}),
 ('smooth',False,{'steady':True}),('only-one-burst',False,{'bursts':1}),
 ('seven-bursts',False,{'bursts':7}),('eight-bursts',True,{'bursts':8}),
 ('wrong-link',False,{'source_switch':11,'dest_switch':12}),
 ('different-egress',False,{'split':True}),('same-source',False,{'same':True}),
 ('one-steady',False,{'one_steady':True}),('eight-sources',True,{'sources':8}),
 ('nine-sources',False,{'sources':9}),('late-controller',True,{'delay':50000}),
]
def world(o):
 s=f'''[world]
name = "camera-alignment-control"
seed = {7919 if o.get('shuffle') else 8443}
version = 1
family = "harness"
[params]
link_capacity_mbps = 10
link_latency_us = 500
queue_capacity_bytes = 40000
warmup_ms = 3000
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = {o.get('delay',2000)}
'''
 s+=''.join(f'[[switch]]\nid = {i}\n' for i in range(15))
 s+=''.join(f'[[link]]\na = {a}\nb = {b}\n' for a,b in t.LINKS)
 n=o.get('sources',2);period=o.get('period',950);width=o.get('width',180);size=o.get('size',1000);rate=o.get('rate',8);proto=o.get('proto','tcp')
 for j in range(n):
  a=900+j*2;b=a+1
  kw={}
  phase=(2050 if o.get('bursts') in (7,8) else 1050)+o.get('phase',0)+(o.get('offset',0) if j==1 else 0)
  if o.get('preset'):kw=dict(preset='amazon',rate_mbps=10,on_ms=131,off_ms=819,start_ms=0,peer=b)
  s+=t.app(a,o.get('source_switch',6),f'10.{230 if o.get("shuffle") else 210}.{j}.0/24',f'Source {j}',str([31 if o.get('shuffle') else 247]),**kw)
  s+=t.app(b,11 if o.get('split') and j==1 else o.get('dest_switch',7),f'10.211.{j}.0/24',f'Peer {j}','[187]')
  if not o.get('preset'):
   steady=o.get('steady') or (j==1 and o.get('one_steady'))
   starts=[0] if steady else [phase+k*period for k in range(o.get('bursts',22))]
   for start in starts:
    s+=t.flow(900 if o.get('same') else a,b,rate*125000/size,size,proto,start,39000 if steady else start+width)
 # Ordinary and bursty distractors, on the same switch but a different next hop.
 s+=t.app(980,6,'10.220.0.0/24','Distractor','[3]',preset='amazon',rate_mbps=1,peer=981,on_ms=800,off_ms=1400)
 s+=t.app(981,1,'10.221.0.0/24','Distractor peer','[4]')
 s+='[workload]\nkind = "mixed"\nsize_bytes = 1000\n'
 s+='[observe]\npunt_events_per_s = 80\npunt_backlog = 64\nexport_bytes_per_s = 16000\nexport_burst_bytes = 8000\n'
 s+='[harness]\nkeepalive_ms = 100\nlog_cap_bytes = 24576\n'
 s+=f'[[harness.queue]]\nswitch = 6\ntoward = 7\npackets = {o.get("queue",18)}\n'
 return s

def inspect(raw):
 if raw==b'BAD1':return {'invalid':True}
 assert raw[:4]==b'CAB2' and len(raw)>=1540
 port,count,cap=struct.unpack_from('<HHQ',raw,4)
 assert len(raw)==1540+count*1528
 times=struct.unpack_from('<381I',raw,16)
 rows=[]
 for j in range(count):
  at=1540+1528*j;ip,host,reserved=struct.unpack_from('<IHH',raw,at)
  bins=struct.unpack_from('<380I',raw,at+8)
  rows.append(dict(ip=ip,host=host,bytes=sum(b for b in bins if b!=0xffffffff),unknown_bins=sum(b==0xffffffff for b in bins),peak_bps=max((b*8_000_000/(times[i+1]-times[i]) for i,b in enumerate(bins) if b!=0xffffffff),default=0)))
 return dict(port=port,capacity=cap,sources=rows)

def run(job):
 case,load=job
 base,want,o=case;name=f'{base}-{load:g}';worldpath=OUT/f'{base}.toml';team=OUT/f'{name}.team';trace=OUT/f'{name}.simlog'
 audit=(load==1 and base in ['aligned','staggered','phase','preset-tcp','eight-sources']) or (load==1.5 and base=='preset-tcp')
 cmd=[str(SIM),'run-world',str(worldpath),'--load-scale',str(load),'--program',str(SW),'--team-log',str(team)]
 if audit:cmd+=['--log',str(trace)]
 p=subprocess.run(cmd,capture_output=True,text=True,timeout=120);output=p.stdout+p.stderr
 (OUT/f'{name}.txt').write_text(output)
 assert p.returncode==0 and not any(x in output.lower() for x in ['program failed','trapped','fuel exhaustion','output-too-large']), (name,output[-3000:])
 d=subprocess.run([str(SIM),'detect',str(DE),str(team)],capture_output=True,text=True,timeout=30)
 assert d.returncode==0 and d.stdout.strip() in ('true','false'),(name,d.stdout,d.stderr)
 got=d.stdout.strip()=='true'
 r=dict(name=name,expected=want,actual=got,passed=got==want,bytes=team.stat().st_size,evidence=inspect(team.read_bytes()),world_sha256=hashlib.sha256(worldpath.read_bytes()).hexdigest())
 if audit:
  a=subprocess.run([str(CRATE/'target/release/alignment-audit'),str(trace),str(team)],capture_output=True,text=True,timeout=120)
  (OUT/f'{name}.audit.txt').write_text(a.stdout+a.stderr);r['audit_ok']=a.returncode==0;r['passed'] &=r['audit_ok']
 print(json.dumps(r),flush=True);return r

def main():
 OUT.mkdir(exist_ok=True,parents=True)
 # Save definitions and expectations before execution, without changing legacy labels.
 (OUT/'manifest.json').write_text(json.dumps(CASES,indent=2)+'\n')
 for name,want,o in CASES:(OUT/f'{name}.toml').write_text(world(o))
 with concurrent.futures.ThreadPoolExecutor(3) as pool: results=list(pool.map(run,[(c,load) for c in CASES for load in [1,1.25,1.5]]))
 report=dict(hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [SW,DE]},cases=results)
 (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
 assert all(r['passed'] for r in results),'See RESULTS.json; expectations retained.'
 print(f'{len(results)}/{len(results)} simulator cases passed')
if __name__=='__main__':main()
