#!/usr/bin/env python3
"""Three short same-author mechanism controls, not hidden egg validation."""
import importlib.util,json,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('traffic',ROOT/'scripts/make-traffic-worlds.py');t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
OUT=ROOT/'runs/dropbox-no-backoff-validation';OUT.mkdir(parents=True,exist_ok=True)
C=ROOT/'examples/dropbox_no_backoff';SIM=ROOT/'target/release/competitive_net_sim'
results=[]
for name,loss,continuous,want in [('loss',True,False,True),('clean',False,False,False),('continuous',True,True,False)]:
 s='''[world]
name = "dropbox-budget-control"
seed = 8443
version = 1
family = "harness"
[params]
link_capacity_mbps = 10
link_latency_us = 500
queue_capacity_bytes = 10000
warmup_ms = 3000
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = 2000
'''
 s+=''.join(f'[[switch]]\nid = {i}\n' for i in range(15))
 s+=''.join(f'[[link]]\na = {a}\nb = {b}\n' for a,b in t.LINKS)
 s+=t.app(950,12,'10.210.0.0/24','Candidate','[11]',preset='amazon',rate_mbps=.84,proto='tcp',peer=951,size_bytes=1000,on_ms=2000 if not continuous else 40000,off_ms=4000,start_ms=2000)
 s+=t.app(951,13,'10.211.0.0/24','Peer','[15]')
 if loss:
  s+=t.app(960,12,'10.212.0.0/24','Contender','[21]',preset='netflix',rate_mbps=14,proto='udp',peer=961,size_bytes=1000)
  s+=t.app(961,13,'10.213.0.0/24','Contender peer','[25]')
 s+='''[workload]
kind = "mixed"
size_bytes = 1000
[observe]
punt_events_per_s = 80
punt_backlog = 64
export_bytes_per_s = 16000
export_burst_bytes = 8000
[harness]
keepalive_ms = 100
log_cap_bytes = 24576
'''
 world=OUT/f'{name}.toml';world.write_text(s);log=OUT/f'{name}.team'
 p=subprocess.run([str(SIM),'run-world',str(world),'--program',str(C/'target/switch/wasm32-unknown-unknown/release/dropbox_no_backoff.wasm'),'--team-log',str(log)],capture_output=True,text=True,timeout=90)
 (OUT/f'{name}.txt').write_text(p.stdout+p.stderr)
 assert p.returncode==0 and not any(x in (p.stdout+p.stderr).lower() for x in ['program failed:','output-too-large','fuel exhaustion']),p.stdout+p.stderr
 d=subprocess.run([str(SIM),'detect',str(C/'target/detect/wasm32-unknown-unknown/release/dropbox_no_backoff.wasm'),str(log)],capture_output=True,text=True,timeout=30)
 assert d.returncode==0 and d.stdout.strip() in ['true','false'],d.stdout+d.stderr
 result=dict(case=name,expected=want,actual=d.stdout.strip()=='true',bytes=log.stat().st_size)
 results.append(result);print(json.dumps(result),flush=True)
(OUT/'RESULTS.json').write_text(json.dumps(results,indent=2)+'\n')
assert all(r['expected']==r['actual'] for r in results),results
