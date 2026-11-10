#!/usr/bin/env python3
"""Short same-author mechanism controls for Backup adaptation."""
import concurrent.futures,hashlib,json,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'runs/backup-adaptation-validation';OUT.mkdir(exist_ok=True)
SIM=ROOT/'target/release/competitive_net_sim';SW=ROOT/'target/switch/wasm32-unknown-unknown/release/backup_adaptation.wasm';DE=ROOT/'target/detect/wasm32-unknown-unknown/release/backup_adaptation.wasm'
CASES=[('rate-match',True,'rate_match',True),('aimd',True,'aimd',True),('fixed',False,None,True),('steady',False,None,False)]
def world(name,law,breathing):
 s='''[world]
name = "backup-adaptation-control"
seed = 333
version = 1
family = "harness"
[params]
link_capacity_mbps = 10
link_latency_us = 500
queue_capacity_bytes = 8000
warmup_ms = 3000
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = 2000
[[switch]]
id = 12
[[switch]]
id = 13
[[link]]
a = 12
b = 13
[[app]]
id = 100
switch = 12
prefix = "10.201.0.0/24"
hosts = [17]
preset = "netflix"
rate_mbps = 9
peer = 101
size_bytes = 1000
'''
 if law:s+=f'law = "{law}"\nlaw_initial_mbps = 9\n'
 s+='''[[app]]
id = 101
switch = 13
prefix = "10.202.0.0/24"
hosts = [23]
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
'''
 if breathing:s+='[[plant]]\nkind = "link_capacity"\na = 12\nb = 13\nsteps = '+str([[i*4000,10 if i%2==0 else 4]for i in range(10)])+'\n'
 return s

def run(c):
 name,want,law,breathing=c;p=OUT/(name+'.toml');p.write_text(world(name,law,breathing));log=OUT/(name+'.team')
 cmd=[str(SIM),'run-world',str(p),'--program',str(SW),'--team-log',str(log)]
 if name=='rate-match':cmd+=['--log',str(OUT/(name+'.simlog'))]
 x=subprocess.run(cmd,capture_output=True,text=True,timeout=90);(OUT/(name+'.txt')).write_text(x.stdout+x.stderr)
 assert x.returncode==0,(name,x.stderr,x.stdout[-1500:])
 assert not any(t in (x.stdout+x.stderr).lower() for t in ['program failed:','output-too-large','fuel exhaustion'])
 d=subprocess.run([str(SIM),'detect',str(DE),str(log)],capture_output=True,text=True,timeout=20);assert d.returncode==0
 got=d.stdout.strip()=='true';r=dict(case=name,expected=want,actual=got,ok=got==want,bytes=log.stat().st_size);print(r,flush=True);return r
if __name__=='__main__':
 with concurrent.futures.ThreadPoolExecutor(4)as pool:results=list(pool.map(run,CASES))
 (OUT/'RESULTS.json').write_text(json.dumps(dict(cases=results,hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest()for p in [SW,DE]}),indent=2)+'\n')
 assert all(r['ok']for r in results)
