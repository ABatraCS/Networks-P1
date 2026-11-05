#!/usr/bin/env python3
"""Run the focused logger and detector on controlled worlds and saved truth logs."""
import argparse, concurrent.futures, hashlib, json, re, subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('--sim',type=Path,default=ROOT/'target/release/competitive_net_sim');p.add_argument('--truth-root',type=Path,default=ROOT);p.add_argument('--cases',nargs='*');args=p.parse_args()
OUT=ROOT/'runs/wireloss-packets-validation';OUT.mkdir(parents=True,exist_ok=True)
LOGGER=ROOT/'examples/wireloss/target/switch/wasm32-unknown-unknown/release/wireloss.wasm'
DETECT=ROOT/'examples/wireloss/target/detect/wasm32-unknown-unknown/release/wireloss.wasm'
base=(ROOT/'worlds/truth-like/run1.toml').read_text().replace('log_cap_bytes = 65536','log_cap_bytes = 24576')
def wire(a=11,b=12,pct=5,extra=''):
 return f'\n[[plant]]\nkind = "wire_loss"\na = {a}\nb = {b}\nloss_pct = {pct}.0\n{extra}\n'
cases={'clean':(base,False),'loss5':(base+wire(),True),'loss5-seed2':(base.replace('seed = 1','seed = 2')+wire(),True),'loss7':(base+wire(pct=7),True),'wrong-link':(base+wire(6,7),False),'loss1':(base+wire(pct=1),False),'loss30':(base+wire(pct=30),False),'short-loss':(base+wire(extra='start_ms = 12000\nstop_ms = 14000'),False),'queue-loss':(base.replace('rate_mbps = 1.76\n','rate_mbps = 17.6\n').replace('rate_mbps = 1.408\n','rate_mbps = 14.08\n')+'\n[[harness.queue]]\nswitch = 11\ntoward = 12\npackets = 1\n',False),'long-delay':(base+'\n[[plant]]\nkind = "link_delay"\na = 11\nb = 12\na_to_b_us = 2000000\nb_to_a_us = 2000000\n',False)}
# Packet sizes and traffic timing must not be detector assumptions.
for size in [200,800]:
 blocks=re.split(r'(?=^\[\[)',base,flags=re.M)
 for i,b in enumerate(blocks):
  if b.startswith('[[app]]') and re.search(r'^id = (140|146)$',b,re.M):
   blocks[i]=b.rstrip()+f'\nsize_bytes = {size}\n\n'
 cases[f'loss5-size{size}']=(''.join(blocks)+wire(),True)
steady=base.replace('on_ms = 2000\noff_ms = 4000','on_ms = 40000\noff_ms = 0')
cases['steady-loss5']=(steady+wire(),True)
cases['steady-clean']=(steady,False)
cases['middle-outage']=(base+'\n[[plant]]\nkind = "fail"\na = 11\nb = 12\nat_ms = 14000\nfor_ms = 2000\n',False)
cases['late-onset-loss']=(base+wire(extra='start_ms = 12000'),False)

# Two independent UDP directions: no generated ACKs and unequal packet sizes.
udp = """[world]
name = "wireloss-udp"
seed = 19
version = 1
family = "harness"
[params]
link_capacity_mbps = 10
link_latency_us = 500
queue_capacity_bytes = 40000
warmup_ms = 1000
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = 2000
[[switch]]
id = 11
[[switch]]
id = 12
[[link]]
a = 11
b = 12
[[app]]
id = 100
switch = 11
prefix = "10.1.1.0/24"
hosts = [1]
name = "left"
preset = "ping"
rate_mbps = 0.01
size_bytes = 64
peer = 200
[[app]]
id = 200
switch = 12
prefix = "10.2.1.0/24"
hosts = [1]
name = "right"
[workload]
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
[[plant]]
kind = "side_flow"
app = 100
to = 200
rate_pps = 100
size_bytes = 600
proto = "udp"
[[plant]]
kind = "side_flow"
app = 200
to = 100
rate_pps = 70
size_bytes = 200
proto = "udp"
"""
cases['udp-clean']=(udp,False)
cases['udp-loss5']=(udp+wire(),True)

def run(name,text,expected,load):
 stem=f'{name}-{load}';world=OUT/f'{stem}.toml';world.write_text(text);log=OUT/f'{stem}.team'
 r=subprocess.run([str(args.sim),'run-world',str(world),'--load-scale',str(load),'--program',str(LOGGER),'--team-log',str(log)],capture_output=True,text=True,timeout=180)
 (OUT/f'{stem}.txt').write_text(r.stdout+r.stderr)
 assert r.returncode==0 and not re.search(r'program failed|OutOfFuel|overflow',r.stdout+r.stderr,re.I),(stem,r.stdout[-1000:],r.stderr[-1000:])
 assert 0<log.stat().st_size<24576
 d=subprocess.run([str(args.sim),'detect',str(DETECT),str(log)],capture_output=True,text=True,check=True,timeout=30).stdout.strip()
 assert d in ['true','false'],d
 audit=subprocess.run([str(ROOT/'examples/wireloss/target/release/check'),'--focused',str(log)],capture_output=True,text=True,check=True,timeout=30)
 (OUT/f'{stem}.counts.txt').write_text(audit.stderr+audit.stdout)
 native=audit.stdout.strip().split()[-1]
 assert native==d,(stem,native,d)
 return dict(case=stem,expected=expected,detected=d=='true',bytes=log.stat().st_size,passed=(d=='true')==expected)
results=[]
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
 jobs=[pool.submit(run,name,text,expect,load) for name,(text,expect) in cases.items() if not args.cases or name in args.cases for load in [1.0,1.25,1.5]]
 for job in concurrent.futures.as_completed(jobs):
  result=job.result();results.append(result);print(json.dumps(result),flush=True)
for n in [1,2]:
 log=args.truth_root/f'runs/submit/run{n}/team.log'
 # Deliberately separate: old logs have no cumulative link-packet records.
 native=subprocess.run([str(ROOT/'examples/wireloss/target/release/check'),'--legacy',str(log)],capture_output=True,text=True,check=True,timeout=30).stdout.strip().split()[-1]
 result=dict(case=f'legacy-truth{n}',mode='legacy-byte-detector',expected=True,detected=native=='true',passed=native=='true',path=str(log.relative_to(args.truth_root)),sha256=hashlib.sha256(log.read_bytes()).hexdigest());results.append(result);print(json.dumps(result),flush=True)
(OUT/'results.json').write_text(json.dumps(sorted(results,key=lambda r:r['case']),indent=2)+'\n')
raise SystemExit(0 if all(r['passed'] for r in results) else 1)
