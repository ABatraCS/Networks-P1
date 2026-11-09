#!/usr/bin/env python3
"""Same-author hypothesis controls; labels describe observable underuse, not a hidden egg."""
import argparse,concurrent.futures,hashlib,importlib.util,json,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/steam-headroom-simple-validation'
CRATE=ROOT/'examples/steam_headroom'
SIM=ROOT/'target/release/competitive_net_sim'
SW=CRATE/'target/switch/wasm32-unknown-unknown/release/steam_headroom.wasm'
DE=CRATE/'target/detect/wasm32-unknown-unknown/release/steam_headroom.wasm'
spec=importlib.util.spec_from_file_location('traffic',ROOT/'scripts/make-traffic-worlds.py');t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
CASES=[('underuse',True,{}),('addresses',True,{'prefix':'10.232.11.0/24','host':31}),
 ('small-active-rate',True,{'low':.02}),('moderate-underuse',True,{'low':2}),
 ('phase',True,{'phase':1700}),('rate',True,{'low':.8}),('capacity20',True,{'capacity':20,'low':.8,'high':12}),
 ('steady-high',False,{'low':6,'high':6}),('steady-low',False,{'low':.4,'high':.4}),
 ('on-off',False,{'off':True}),('brief-peak',False,{'width':500}),
 ('high-average',False,{'low':4}),('wrong-path',False,{'dest_switch':13}),
 ('udp',False,{'proto':'udp'}),('link-loaded',False,{'busy':'link'}),
 ('reverse-loaded',False,{'busy':'reverse'}),('receiver-loaded',False,{'busy':'receiver'}),
 ('host-loaded',False,{'busy':'host'}),('drop-path',False,{'busy':'drop'}),
 ('delayed-controller',False,{'delay':50000}),('report-loss',False,{'export':1}),
 ('four-sources',True,{'sources':4}),('five-sources',False,{'sources':5}),
 ('normal-steam',False,{'normal':True}),
 ('selection-below90',False,{'low':8.99,'high':8.99,'selection_at_load1':False}),
 ('selection-at90',False,{'low':9,'high':9,'selection_at_load1':True}),
 ('selection-above90',False,{'low':9.01,'high':9.01,'selection_at_load1':True})]
def world(o):
 cap=o.get('capacity',10);low=o.get('low',.4);high=o.get('high',6);proto=o.get('proto','tcp');count=o.get('sources',1)
 s=f'''[world]
name = "steam-headroom-control"
seed = 8443
version = 1
family = "harness"
[params]
link_capacity_mbps = {cap}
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
 for j in range(count):
  # Four/five profiles have separate high windows to avoid aggregate overload.
  l=.1 if count>1 else low
  fields=dict(preset='netflix',rate_mbps=l,proto=proto,peer=951+2*j,size_bytes=1000)
  if o.get('normal'):fields=dict(preset='steam',peer=951+2*j)
  if o.get('off'):fields={}
  s+=t.app(950+2*j,7,o.get('prefix',f'10.210.{j}.0/24'),'Candidate',str([o.get('host',247)]),**fields)
  s+=t.app(951+2*j,o.get('dest_switch',12),f'10.211.{j}.0/24','Peer','[187]')
  if not o.get('normal') and high>(0 if o.get('off') else l):
   starts=[(2+5*j)*1000] if count>1 else [12000+o.get('phase',0),28000+o.get('phase',0)]
   for start in starts:s+=t.flow(950+2*j,951+2*j,(high-(0 if o.get('off') else l))*125,1000,proto,start,start+o.get('width',4000 if count==1 else 2200))
 # Ordinary traffic and distracting on/off flow on another route.
 s+=t.app(970,0,'10.220.1.0/24','Background','[1]',preset='fortnite',rate_mbps=.05,peer=971,size_bytes=200)
 s+=t.app(971,1,'10.220.2.0/24','Background peer','[2]')
 s+=t.app(972,3,'10.220.3.0/24','On-off distractor','[3]',preset='amazon',rate_mbps=1,peer=973,on_ms=4000,off_ms=12000)
 s+=t.app(973,4,'10.220.4.0/24','On-off peer','[4]')
 busy=o.get('busy')
 if busy:
  source=7 if busy in ('link','drop') else 12 if busy in ('reverse','host') else 13
  s+=t.app(980,source,'10.222.0.0/24','Contender','[3]')
  s+=t.app(981,12 if busy in ('link','drop') else 7,'10.223.0.0/24','Other peer','[4]')
  target=951 if busy=='receiver' else 950 if busy=='host' else 981
  s+=t.flow(980,target,1500 if busy=='drop' else 1000,1000,'udp',0,40000)
 s+='[workload]\nkind = "mixed"\nsize_bytes = 1000\n'
 s+=f'[observe]\npunt_events_per_s = 80\npunt_backlog = 64\nexport_bytes_per_s = {o.get("export",16000)}\nexport_burst_bytes = {1 if o.get("export")==1 else 8000}\n'
 s+='[harness]\nkeepalive_ms = 100\nlog_cap_bytes = 24576\n'
 return s

def run(job):
 name,want,o,load,audit=job
 # Existing 60%-capacity YES models are now OFF at load 1, eligible at load 1.5.
 # Preserve their traffic; only expectations change with the requested 90% selection rule.
 want=want and o.get('high',6)*load>=.9*o.get('capacity',10)
 stem=f'{name}-{load:g}';log=OUT/f'{stem}.team';trace=OUT/f'{stem}.simlog'
 cmd=[str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale',str(load),'--program',str(SW),'--team-log',str(log)]
 audit=audit and want
 if audit:cmd+=['--log',str(trace)]
 p=subprocess.run(cmd,capture_output=True,text=True,timeout=120);out=p.stdout+p.stderr;(OUT/f'{stem}.txt').write_text(out)
 assert p.returncode==0 and not any(x in out.lower() for x in ['program failed:','output-too-large','fuel exhaustion']),(stem,out[-2000:])
 d=subprocess.run([str(SIM),'detect',str(DE),str(log)],capture_output=True,text=True,timeout=30)
 assert d.returncode==0 and d.stdout.strip() in ('true','false'),(stem,d.stdout,d.stderr)
 actual=d.stdout.strip()=='true';r=dict(case=stem,expected=want,actual=actual,ok=want==actual,bytes=log.stat().st_size,world_sha256=hashlib.sha256((OUT/f'{name}.toml').read_bytes()).hexdigest())
 if load==1 and 'selection_at_load1' in o:
  assert log.stat().st_size==(2400 if o['selection_at_load1'] else 0),(stem,'local selection boundary',log.stat().st_size)
 if audit:
  a=subprocess.run([str(CRATE/'target/release/audit'),str(trace),str(log)],capture_output=True,text=True,timeout=120)
  (OUT/f'{stem}.audit.txt').write_text(a.stdout+a.stderr);r['audit_ok']=a.returncode==0;r['ok'] &=r['audit_ok']
  trace.unlink()
 p=subprocess.run([str(CRATE/'target/release/inspect'),str(log)],capture_output=True,text=True)
 (OUT/f'{stem}.evidence.txt').write_text(p.stdout+p.stderr)
 print(json.dumps(r),flush=True);return r

def main():
 ap=argparse.ArgumentParser();ap.add_argument('--cases',nargs='*');ap.add_argument('--loads',nargs='+',type=float,default=[1,1.5]);ap.add_argument('--audit',action='store_true');args=ap.parse_args();OUT.mkdir(exist_ok=True,parents=True)
 cases=[c for c in CASES if not args.cases or c[0] in args.cases]
 for n,w,o in cases:(OUT/f'{n}.toml').write_text(world(o))
 with concurrent.futures.ThreadPoolExecutor(3) as pool:results=list(pool.map(run,[(n,w,o,l,args.audit and n in ['underuse','phase','four-sources'] and l==1.5)for n,w,o in cases for l in args.loads]))
 report=dict(hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [SW,DE]},cases=results)
 (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n');assert all(r['ok'] for r in results)
 print(f'{len(results)}/{len(results)} passed')
if __name__=='__main__':main()
