#!/usr/bin/env python3
"""Small same-author behavior suite, including raw packet measurement audits."""
import collections, hashlib, importlib.util, ipaddress, json, re, struct, subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/akamai-hotspot-validation'
CRATE=ROOT/'examples/akamai_hotspot'
SIM=ROOT/'target/release/competitive_net_sim'
DUMP=ROOT/'target/release/simlog_dump'
SW=CRATE/'target/switch/wasm32-unknown-unknown/release/akamai_hotspot.wasm'
DE=CRATE/'target/detect/wasm32-unknown-unknown/release/akamai_hotspot.wasm'
CASES=[
 ('hot-tail',True,{}),('balanced',False,{'hot':0}),('fixed',False,{'destinations':1}),
 ('addresses',True,{'shuffle':True}),('packet-size',True,{'size':700}),
 ('higher-load',True,{'load':1.5}),('half-hot',False,{'hot':.5}),
 ('almost-fixed',False,{'hot':.97}),('fifteen-addresses',False,{'destinations':15}),
 ('udp',False,{'proto':'udp'}),('wrong-switch',False,{'switch':3}),
 ('split-ports',False,{'split':True}),('collision-overflow',False,{'collide':True}),
 ('small-sample',False,{'pps':2}),('delayed-timer',True,{'delay':250000}),
]
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def world(o):
 base=(ROOT/'runs/submit/run3/akamai-analysis/balanced-control.toml').read_text()
 base=base.replace('log_cap_bytes = 65536','log_cap_bytes = 24576')
 hot=o.get('hot',.7);pps=o.get('pps',6.25);size=o.get('size',299);proto=o.get('proto','tcp')
 base=base.replace('rate_mbps = 0.01495',f'rate_mbps = {pps*(1-hot)*size*8/1e6}')
 base=base.replace('size_bytes = 299',f'size_bytes = {size}').replace('proto = "tcp"',f'proto = "{proto}"')
 base=base.replace('control_delay_us = 2000',f'control_delay_us = {o.get("delay",2000)}')
 hosts=([1,33,65,97,129,161,193,225]+list(range(2,30))) if o.get('collide') else list(range(1,o.get('destinations',36)+1))
 base=re.sub(r'hosts = \[224[^\n]*',f'hosts = {hosts}',base)
 source=101
 if o.get('split'):
  base+='\n[[app]]\nid = 103\nswitch = 2\nprefix = "10.45.1.0/24"\nhosts = [3]\nname = "Separate fixed sender"\n';source=103
 if hot:
  base+=f'\n[[plant]]\nkind = "side_flow"\napp = {source}\nto = 102\nrate_pps = {pps*hot}\nsize_bytes = {size}\nproto = "{proto}"\n'
 if o.get('shuffle'):base=base.replace('10.44.205','10.93.17').replace('10.41.47','10.18.93').replace('hosts = [1, 2,','hosts = [219, 2,')
 if o.get('switch'):base=base.replace('id = 2\n','id = 3\n').replace('a = 2\n','a = 3\n').replace('switch = 2\n','switch = 3\n');base+='\n[[switch]]\nid = 2\n[[link]]\na = 2\nb = 3\n'
 return base

def parse(raw):
 assert raw[:4]==b'AKH1'
 cutoff,n,reserved=struct.unpack_from('<QHH',raw,4);assert reserved==0 and len(raw)==272+n*14
 totals=struct.unpack_from('<16Q',raw,16);unknown=struct.unpack_from('<16Q',raw,144)
 rows=[dict(zip(['port','dst','packets'],struct.unpack_from('<HIQ',raw,272+i*14))) for i in range(n)]
 return dict(cutoff_ns=cutoff,totals=totals,unknown=unknown,rows=rows)

def audit(trace,c):
 lower=collections.Counter();upper=collections.Counter();diagnostics=collections.Counter();t=c['cutoff_ns']
 p=subprocess.Popen([str(DUMP),str(trace),'--run3-oracle'],stdout=subprocess.PIPE,text=True)
 for line in p.stdout:
  f=json.loads(line);k,obj=next(iter(f['event'].items()))
  if k in ['ObservationDropped','TeamLogRefused']:diagnostics[k]+=1
  if k!='PacketIngress' or obj['switch']!=2 or not 100<=obj['port']<116:continue
  pkt=obj['packet']
  if pkt['kind']!=0 or pkt['ip_proto']!=6 or pkt['size_bytes']==0 or pkt['ip_ttl']==0:continue
  key=(obj['port'],pkt['ip_dst'])
  if f['at_ns']<t:upper[key]+=1
  if f['at_ns']<t-100_000:lower[key]+=1
 assert p.wait()==0 and not diagnostics,dict(diagnostics)
 for r in c['rows']:
  key=(r['port'],r['dst']);assert lower[key]<=r['packets']<=upper[key],(r,lower[key],upper[key])
 for i in range(16):
  lo=sum(v for (port,d),v in lower.items() if port==100+i);hi=sum(v for (port,d),v in upper.items() if port==100+i)
  assert lo<=c['totals'][i]<=hi,(i,lo,c['totals'][i],hi)
  recorded=sum(r['packets'] for r in c['rows'] if r['port']==100+i)
  assert recorded+c['unknown'][i]==c['totals'][i]
 return dict(passed=True,destination_checks=len(c['rows']),port_total_checks=16,unknown_conservation_checks=16,ordering_tolerance_us=100)

def main():
 OUT.mkdir(parents=True,exist_ok=True)
 (OUT/'manifest.json').write_text(json.dumps(CASES,indent=2)+'\n')
 results=[]
 for name,want,o in CASES:
  path=OUT/(name+'.toml');path.write_text(world(o));team=OUT/(name+'.team');trace=OUT/(name+'.simlog')
  do_audit=name in ['hot-tail','balanced','collision-overflow','split-ports']
  cmd=[str(SIM),'run-world',str(path),'--program',str(SW),'--team-log',str(team),'--load-scale',str(o.get('load',1))]
  if do_audit:cmd+=['--log',str(trace)]
  p=subprocess.run(cmd,capture_output=True,text=True,timeout=60);out=p.stdout+p.stderr;(OUT/(name+'.txt')).write_text(out)
  assert p.returncode==0 and not re.search('program failed|trap|out.of.fuel|output.too.large',out,re.I),(name,out)
  d=subprocess.run([str(SIM),'detect',str(DE),str(team)],capture_output=True,text=True,timeout=20);assert d.returncode==0 and d.stdout.strip() in ['true','false'],(name,d.stdout,d.stderr)
  got=d.stdout.strip()=='true';c=parse(team.read_bytes());r=dict(name=name,expected=want,actual=got,passed=got==want,bytes=team.stat().st_size,world_sha256=sha(path),team_sha256=sha(team),measurement=c)
  if do_audit:r['audit']=audit(trace,c)
  results.append(r);print(name,got,'PASS' if r['passed'] else 'FAIL',flush=True)
 report=dict(cases=results,hashes={str(p.relative_to(ROOT)):sha(p) for p in [SW,DE,SIM,DUMP,Path(__file__)]})
 (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
 assert all(r['passed'] for r in results),'Expectations retained in RESULTS.json'
 print(f'{len(results)}/{len(results)} simulator cases passed; 4 raw-trace audits passed')
if __name__=='__main__':main()
