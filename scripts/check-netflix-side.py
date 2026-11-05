#!/usr/bin/env python3
"""Local egg hypothesis checks; generated worlds are controls, not grader replicas."""
import concurrent.futures as cf
import importlib.util
import struct
import subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
OUT=ROOT/'runs/netflix-side-validation'
SIM=ROOT/'target/release/competitive_net_sim'
BASE=ROOT/'examples/netflix_side/target'
SWITCH=BASE/'switch/wasm32-unknown-unknown/release/netflix_side.wasm'
DETECT=BASE/'detect/wasm32-unknown-unknown/release/netflix_side.wasm'
spec=importlib.util.spec_from_file_location('traffic',ROOT/'scripts/make-traffic-worlds.py')
t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
CASES=[
 ('on',True,{}),('off',False,{'side':False}),
 ('shuffled',True,{'prefix':'10.222.45.0/24','peerprefix':'10.199.38.0/24','host':203}),
 ('slower',True,{'rate':1.6,'pps':3}),('faster',True,{'rate':4.0,'pps':8}),
 ('wrong-destination',False,{'to':902}),('wrong-switch',False,{'switch':2}),
 ('short',False,{'start':15000,'stop':25000}),('late',False,{'start':20000}),
 ('early-stop',False,{'stop':20000}),('udp-side',False,{'proto':'udp'}),
 ('other-size',False,{'size':500}),('no-main',False,{'rate':0.0}),
 ('live-onoff',False,{'onoff':True}),('only-main-loss',False,{'side':False,'loss':True}),
 ('reordered',True,{'reorder':True}),
 ('seed-2',True,{'seed':81231}),('seed-3',True,{'seed':72291}),
 ('multi-source',True,{'hosts':'[11, 45, 203]'}),
 ('side-at-vault',False,{'sideapp':218}),
 ('two-second-pause',True,{'pause':(18000,2000)}),
 ('long-pause',False,{'pause':(15000,10000)}),
 ('side-199b',True,{'size':199}),('side-201b',True,{'size':201}),
 ('main-900b',True,{'main_size':900}),('main-800b',True,{'main_size':800}),
 ('one-pps',False,{'pps':1}),('huge-side',False,{'pps':50}),
 ('many-unrelated-ports',True,{'extra_ports':5}),
 ('port-overflow',False,{'extra_ports':8,'invalid':True}),
 ('acknowledged-small-only',False,{'side':False,'main_size':200}),
 ('echo-without-side',False,{'side':False,'echo':True}),
 ('slow-controller',True,{'control_delay':20000}),
 ('side-499b',True,{'size':499}),('side-501b',False,{'size':501}),
 ('mixed-200-600',True,{'mixed':(200,600)}),
 ('mixed-499-501',False,{'mixed':(499,501)}),


]
def world(name,opt):
 sender=t.app(900,opt.get('switch',3),opt.get('prefix','10.70.10.0/24'),'Netflix model',opt.get('hosts',f'[{opt.get("host",115)}]'),preset='amazon' if opt.get('onoff') else 'netflix',rate_mbps=opt.get('rate',2.61),size_bytes=opt.get("main_size",1000),peer=901,**({'on_ms':2000,'off_ms':2000} if opt.get('onoff') else {}))
 if opt.get('rate')==0.0:
  sender=t.app(900,opt.get('switch',3),opt.get('prefix','10.70.10.0/24'),'Side only','[115]',peer=901)
 peer=t.app(901,8,opt.get('peerprefix','10.70.11.0/24'),'Netflix peer model','[185]')
 other=t.app(902,8,'10.70.12.0/24','Other receiver','[5]')
 if opt.get('echo'):sender+='echo = true\n'
 extra=peer+other+sender if opt.get('reorder') else sender+peer+other
 if opt.get('reorder'):
  extra=t.app(903,3,'10.170.1.0/24','Earlier local app','[17]',preset='netflix',rate_mbps=0.1,size_bytes=500,peer=901)+extra
 for i in range(opt.get('extra_ports',0)):
  extra+=t.app(910+i,3,f'10.180.{i}.0/24','Distractor','[9]',preset='netflix',rate_mbps=0.1,size_bytes=500,peer=901)
 text=t.base(opt.get('seed',9035),'netflix-'+name,name,extra,t.LOGIN_PEER_PREFIX)+t.BACKGROUND
 if opt.get('mixed'):
  for size in opt['mixed']:text+=t.flow(900,901,2.5,size,'tcp',0,40000)
 elif opt.get('side',True):
  text+=t.flow(opt.get('sideapp',900),opt.get('to',901),opt.get('pps',5),opt.get('size',200),opt.get('proto','tcp'),opt.get('start',0),opt.get('stop',40000))
 if opt.get('pause'):text+=t.plant('pause',app=900,at_ms=opt['pause'][0],for_ms=opt['pause'][1])
 if opt.get('control_delay'):
  import re
  text=re.sub(r'control_delay_us = \d+',f"control_delay_us = {opt['control_delay']}",text)
 if opt.get('loss'):text+=t.plant('wire_loss',a=3,b=8,loss_pct=10.0)
 return text

def inspect(data, invalid=False):
 assert data and len(data)%29==0 and len(data)<24576
 rows=[struct.unpack('<BBB H 6I',data[i:i+29]) for i in range(0,len(data),29)]
 assert all(r[:2]==(0x4e,2) for r in rows),'invalid capture'
 assert {r[3] for r in rows if r[2]==254}==set(range(1,40)),'missing heartbeat'
 assert any(r[2]==255 for r in rows)==invalid,'unexpected validity status'
 return rows

def run(job):
 name,load,expected,path=job;stem=f'{name}-{load}';log=OUT/f'{stem}.team'
 p=subprocess.run([str(SIM),'run-world',str(path),'--load-scale',str(load),'--program',str(SWITCH),'--team-log',str(log)],capture_output=True,text=True)
 (OUT/f'{stem}.txt').write_text(p.stdout+p.stderr)
 if p.returncode:return f'FAIL {stem}: simulator exit {p.returncode}',False,0
 try:inspect(log.read_bytes(),name=='port-overflow')
 except (AssertionError,struct.error) as e:return f'FAIL {stem}: {e}',False,len(log.read_bytes())
 d=subprocess.run([str(SIM),'detect',str(DETECT),str(log)],capture_output=True,text=True)
 ok=d.returncode==0 and d.stdout.strip()==str(expected).lower()
 return f'{"PASS" if ok else "FAIL"} {stem}: expected={expected} got={d.stdout.strip()} bytes={log.stat().st_size}',ok,log.stat().st_size
if __name__=='__main__':
 OUT.mkdir(exist_ok=True,parents=True);jobs=[]
 for name,on,opt in CASES:
  path=OUT/f'{name}.toml';path.write_text(world(name,opt))
  jobs.extend((name,load,on,path) for load in [1,1.25,1.5])
 for letter in 'abc':
  path=OUT/f'practice-{letter}.toml'
  subprocess.run(['python3',str(ROOT/'scripts/make-grid-world.py'),str(ROOT/f'worlds/practice/truth/run-{letter}.toml'),str(path)],check=True)
  jobs.extend((f'practice-{letter}',load,False,path) for load in [1,1.25,1.5])
 results=[]
 with cf.ThreadPoolExecutor(4) as pool:
  for r in pool.map(run,jobs):results.append(r);print(r[0],flush=True)
 summary=f'{sum(r[1] for r in results)}/{len(results)} passed; max log {max(r[2] for r in results)} bytes'
 print(summary);(OUT/'RESULTS.txt').write_text('\n'.join(r[0] for r in results)+'\n'+summary+'\n')
 raise SystemExit(not all(r[1] for r in results))
