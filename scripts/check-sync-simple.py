#!/usr/bin/env python3
"""Short same-author tests for initial silence then activity; tests both Syncs."""
import collections,hashlib,json,re,struct,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1];OUT=ROOT/'runs/sync-simple-validation';CRATE=ROOT/'examples/sync_simple'
SIM=ROOT/'target/release/competitive_net_sim';DUMP=ROOT/'target/release/simlog_dump'
SW=CRATE/'target/switch/wasm32-unknown-unknown/release/sync_simple.wasm';DE=CRATE/'target/detect/wasm32-unknown-unknown/release/sync_simple.wasm'
CASES=[('both-syncs',True,{}),('steady-after-delay',True,{'steady':True}),('single-burst',True,{'single':True}),('three-early',True,{'early':3}),('four-early',False,{'early':4}),('one-sync-early',True,{'early':4,'first_only':True}),('same-host-suffix',True,{'same':True}),('pooled-small',False,{'rate':20}),('always-active',False,{'start':0,'steady':True}),('never-active',False,{'start':40000}),('udp',False,{'proto':'udp'}),('ordinary-preset',True,{'preset':True}),('collision-overflow',False,{'count':5,'same':True}),('delayed-callback',True,{'delay':250000}),('one-sync-only',True,{'count':1})]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def world(o):
 s=f'''[world]
name = "sync-simple-control"
seed = 9041
version = 1
family = "harness"
[params]
link_capacity_mbps = 10
link_latency_us = 500
queue_capacity_bytes = 40000
warmup_ms = 0
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = {o.get('delay',2000)}
[[switch]]
id = 1
[[switch]]
id = 6
[[link]]
a = 1
b = 6
'''
 n=o.get('count',2);rate=o.get('rate',50);proto=o.get('proto','tcp')
 for i in range(n):
  host=42 if o.get('same') else [42,30,11,12,13][i]
  s+=f'[[app]]\nid = {100+i}\nswitch = 1\nprefix = "10.170.{i}.0/24"\nhosts = [{host}]\nname = "Sync {i}"\n'
  if o.get('preset'):s+='preset = "amazon"\nrate_mbps = 0.4\npeer = 200\non_ms = 1000\noff_ms = 3000\nstart_ms = 20000\n'
 s+='[[app]]\nid = 200\nswitch = 6\nprefix = "10.171.0.0/24"\nhosts = [77]\nname = "Peer"\n'
 # An early sender must not disqualify either separate late source.
 s+='[[app]]\nid = 201\nswitch = 1\nprefix = "10.172.0.0/24"\nhosts = [9]\nname = "Early distractor"\npreset = "netflix"\nrate_mbps = 0.008\npeer = 200\n'
 s+='[workload]\nkind = "mixed"\nsize_bytes = 1000\n[observe]\npunt_events_per_s = 80\npunt_backlog = 64\nexport_bytes_per_s = 16000\nexport_burst_bytes = 8000\n[harness]\nkeepalive_ms = 100\nlog_cap_bytes = 24576\n'
 def flow(app,pps,start,stop):return f'[[plant]]\nkind = "side_flow"\napp = {app}\nto = 200\nrate_pps = {pps}\nsize_bytes = 1000\nproto = "{proto}"\nstart_ms = {start}\nstop_ms = {stop}\n'
 for i in range(n):
  if o.get('early') and (not o.get('first_only') or i==0):s+=flow(100+i,1,1000,1000+1000*o['early'])
  if o.get('preset'):continue
  if o.get('single'):s+=flow(100+i,200,20000,21000)
  elif o.get('steady'):s+=flow(100+i,rate,o.get('start',20000),40000)
  else:
   for start in range(o.get('start',20000),40000,4000):s+=flow(100+i,rate,start,start+1000)
 return s

def parse(b):
 assert b[:4]==b'SYS1' and len(b)>=24
 split,end,n,res=struct.unpack_from('<QQHH',b,4);assert res==0 and len(b)==24+20*n
 rows=[dict(zip(['ip','early','late'],struct.unpack_from('<IQQ',b,24+i*20))) for i in range(n)]
 return dict(split_ns=split,end_ns=end,sources=rows)

def audit(path,c):
 packets=collections.defaultdict(list);bad=collections.Counter()
 p=subprocess.Popen([str(DUMP),str(path),'--run3-oracle'],stdout=subprocess.PIPE,text=True)
 for line in p.stdout:
  f=json.loads(line);kind,obj=next(iter(f['event'].items()))
  if kind in ['ObservationDropped','TeamLogRefused']:bad[kind]+=1
  if kind=='PacketIngress' and obj['switch']==1 and obj['port']>=100:
   x=obj['packet']
   if x['kind']==0 and x['ip_proto']==6 and x['size_bytes']>0 and x['ip_ttl']>0:packets[x['ip_src']].append(f['at_ns'])
 assert p.wait()==0 and not bad,dict(bad)
 for row in c['sources']:
  ts=packets[row['ip']];split,end=c['split_ns'],c['end_ns'];tol=100_000
  assert sum(t<split-tol for t in ts)<=row['early']<=sum(t<split for t in ts)
  assert sum(split<=t<end-tol for t in ts)<=row['late']<=sum(split-tol<=t<end for t in ts)
 return dict(passed=True,source_checks=len(c['sources']),counter_checks=2*len(c['sources']),tolerance_us=100)

def detect(team):
 p=subprocess.run([str(SIM),'detect',str(DE),str(team)],capture_output=True,text=True,timeout=20);assert p.returncode==0 and p.stdout.strip() in ['true','false'],p.stderr
 return p.stdout.strip()=='true'

def main():
 OUT.mkdir(parents=True,exist_ok=True);(OUT/'manifest.json').write_text(json.dumps(CASES,indent=2)+'\n');rs=[]
 for name,want,o in CASES:
  path=OUT/(name+'.toml');path.write_text(world(o));team=OUT/(name+'.team');trace=OUT/(name+'.simlog');do_audit=name in ['both-syncs','three-early','one-sync-early','same-host-suffix']
  cmd=[str(SIM),'run-world',str(path),'--program',str(SW),'--team-log',str(team)]
  if do_audit:cmd+=['--log',str(trace)]
  p=subprocess.run(cmd,capture_output=True,text=True,timeout=60);text=p.stdout+p.stderr;(OUT/(name+'.txt')).write_text(text)
  assert p.returncode==0 and not re.search('program failed|trap|out.of.fuel|output.too.large',text,re.I),(name,text)
  got=detect(team);c=parse(team.read_bytes());qualified=[r for r in c['sources'] if r['early']<=3 and r['late']>=150]
  if name in ['both-syncs','three-early','same-host-suffix']:assert len(qualified)==2,(name,qualified)
  if name in ['one-sync-early','one-sync-only']:assert len(qualified)==1,(name,qualified)
  r=dict(name=name,expected=want,actual=got,passed=got==want,measurement=c,qualifying_sources=qualified,world_sha256=sha(path),team_sha256=sha(team))
  if do_audit:r['audit']=audit(trace,c)
  rs.append(r);print(name,got,'PASS' if r['passed'] else 'FAIL',flush=True)
 log_tests=[]
 for name,early,late,want in [('zero',0,150,True),('early3',3,150,True),('early4',4,150,False),('late149',0,149,False)]:
  raw=b'SYS1'+struct.pack('<QQHHIQQ',15_002_000_000,35_002_000_000,1,0,42,early,late);p=OUT/(name+'-encoded.team');p.write_bytes(raw);got=detect(p);log_tests.append(dict(name=name,passed=got==want))
 report=dict(cases=rs,log_tests=log_tests,hashes={str(p.relative_to(ROOT)):sha(p) for p in [SW,DE,SIM,DUMP,Path(__file__)]});(OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
 assert all(r['passed'] for r in rs+log_tests)
 print('15/15 simulations; 4/4 raw-trace audits; 4/4 detector-WASM boundary cases passed')
if __name__=='__main__':main()
