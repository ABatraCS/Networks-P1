#!/usr/bin/env python3
"""Pre-submission audit of the exact Downloads pair, including independent packet traces."""
import concurrent.futures as cf
import hashlib,json,re,runpy,struct,subprocess,tempfile,os
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
BASE=runpy.run_path(str(ROOT/'scripts/check-udp-catchup.py'));t=BASE['t']
OUT=Path(os.environ.get('UDP_AUDIT_OUT',str(ROOT/'runs/udp-catchup-preflight')));OUT.mkdir(parents=True,exist_ok=True)
SW=Path(os.environ.get('UDP_SWITCH',str(Path.home()/'Downloads/switch-udp-catchup.wasm')))
DE=Path(os.environ.get('UDP_DETECT',str(Path.home()/'Downloads/detect-udp-catchup.wasm')))
SIM=BASE['SIM'];AUDIT=ROOT/'examples/udp_catchup/target/release/audit'
# Known limitations are intentionally expected negatives, not hidden-grader assertions.
CASES=[
 ('five-cycles',True,{'start':5000,'stop':30000,'steady_outside':True}),
 ('four-cycles',False,{'start':5000,'stop':25000,'steady_outside':True}),
 ('latest-five',True,{'start':14000,'stop':39000,'origin':14000,'steady_outside':True}),
 ('shift-50ms',True,{'offset':50}),('shift-100ms',True,{'offset':100}),
 ('shift-300ms-limit',False,{'offset':300}),('shift-500ms-limit',False,{'offset':500}),
 ('period4',False,{'pattern':[0,2,1,1]}),('period6',False,{'pattern':[0,2,1,1,1,1]}),
 ('rebound-before-gap',False,{'pattern':[2,0,1,1,1]}),
 ('partial-pause',False,{'pattern':[.3,2,1,1,1]}),
 ('weak-rebound',False,{'pattern':[0,1.5,1,1,1]}),
 ('strong-rebound',False,{'pattern':[0,2.5,1,1,1]}),
 ('loose-inside',True,{'pattern':[.1,1.8,.8,1,1.2],'rate':100}),
 ('rate37',True,{'rate':37}),('rate10',True,{'rate':10}),
 ('rate8',False,{'rate':8,'load_fixed':True}),
 ('rate9-rounded-median10',True,{'rate':9,'load_fixed':True}),
 ('one-interruption',False,{'start':10000,'stop':15000,'steady_outside':True}),
 ('split-identity',False,{'split':True}),
 ('same-ip-other-flow',False,{'extra_same_source':47}),
 ('other-ip-background',True,{'extra_other_source':500}),
 ('slow-controller',True,{'control_delay':20000}),
 ('seed-81231',True,{'seed':81231}),('seed-72291',True,{'seed':72291}),
 ('host1',True,{'host':1}),('host63',True,{'host':63}),('host254',True,{'host':254}),
 ('wireloss-downstream',True,{'loss':True}),
 ('five-keys-same-bucket',True,{'clean':True,'collision_keys':5}),
 ('six-keys-collision-limit',False,{'clean':True,'collision_keys':6}),
 ('sixteen-candidates',True,{'clean':True,'sources':16}),
 ('seventeen-candidates-limit',False,{'clean':True,'sources':17,'invalid':True}),
 ('three-hundred-twenty-keys',True,{'clean':True,'fill_keys':True}),
]
def world(opt):
 host=opt.get('host',200)
 extra=t.app(900,2,'10.70.10.0/24','Candidate',f'[{host}]')+t.app(901,4,'10.70.11.0/24','Receiver','[185]')+t.app(902,2,'10.70.12.0/24','Other source','[201]')
 text=t.base(opt.get('seed',9035),'udp-preflight','Preflight observational control',extra,t.LOGIN_PEER_PREFIX)
 if opt.get('clean'):
  text=text[:text.index('[[app]]')]+extra+t.app(990,0,'10.188.0.0/24','Required mixed-workload preset','[1]',preset='netflix',rate_mbps=.001,size_bytes=100,peer=901)+text[text.index('[workload]'):]
 else:text+=t.BACKGROUND
 if 'control_delay' in opt:text=re.sub(r'control_delay_us = \d+',f'control_delay_us = {opt["control_delay"]}',text)
 if opt.get('loss'):text+=t.plant('wire_loss',a=2,b=3,loss_pct=10.0)
 if opt.get('fill_keys'):
  # Five disjoint /24s, each covering all 64 buckets exactly once. Total 320 keys.
  for j in range(5):
   app=910+j;text+=t.app(app,2,f'10.170.{j}.0/24','Table fill',str(list(range(1,65))))
   text+=t.flow(app,901,640,200,'udp',0,40000)
  # Candidate replaces one of those five keys rather than being a sixth.
  text=text.replace('prefix = "10.70.10.0/24"','prefix = "10.170.0.0/24"')
  # Avoid overlapping app prefixes by removing the separate candidate and using fill app 910.
  text=re.sub(r'\[\[app\]\]\nid = 900\n.*?(?=\[\[app\]\])','',text,flags=re.S)
  # Pure resource stress: all sources steady -> expected false, below.
  return text
 if opt.get('collision_keys'):
  for j in range(opt['collision_keys']-1):
   app=920+j;text+=t.app(app,2,f'10.180.{j}.0/24','Colliding source',f'[{host}]')
   text+=t.flow(app,901,20,200,'udp',0,40000)
 sources=opt.get('sources',1)
 if sources>1:
  text=text.replace(f'hosts = [{host}]',f'hosts = {list(range(1,sources+1))}',1)
 rate=opt.get('rate',47)*sources
 pattern=opt.get('pattern',[0,2,1,1,1]);origin=opt.get('origin',0);offset=opt.get('offset',0)
 start=opt.get('start',0);stop=opt.get('stop',40000)
 for sec in range(40):
  ms=sec*1000
  inside=start<=ms<stop
  mult=pattern[((ms-origin)//1000)%len(pattern)] if inside else (1 if opt.get('steady_outside') else 0)
  app=902 if opt.get('split') and (sec//5)%2 else 900
  if mult and ms+offset<40000:text+=t.flow(app,901,rate*mult,200,'udp',ms+offset,min(ms+1000+offset,40000))
 if opt.get('extra_same_source'):text+=t.flow(900,901,opt['extra_same_source'],200,'udp',0,40000)
 if opt.get('extra_other_source'):text+=t.flow(902,901,opt['extra_other_source'],200,'udp',0,40000)
 return text
# Saturation test checks safe execution, not positive detection.
CASES=[(n,False if o.get('fill_keys') else e,o) for n,e,o in CASES]
def run(job):
 name,path,load,expected,invalid=job;stem=f'{name}-{load}';log=OUT/f'{stem}.team'
 p=subprocess.run([str(SIM),'run-world',str(path),'--load-scale',str(load),'--program',str(SW),'--team-log',str(log)],capture_output=True,text=True)
 (OUT/f'{stem}.txt').write_text(p.stdout+p.stderr)
 if p.returncode or 'program failed:' in p.stdout+p.stderr:return {'case':stem,'ok':False,'reason':(p.stdout+p.stderr)[-1800:]}
 b=log.read_bytes();rows=[struct.unpack('<4BI39I',b[i:i+164]) for i in range(0,len(b),164)] if len(b)%164==0 else []
 valid=len(b)%164==0 and len(b)<=2624 and all(r[:2]==(197,2) and r[3]==39 and r[2] in (1,2) for r in rows) and any(r[2]==2 for r in rows)==invalid
 d=subprocess.run([str(SIM),'detect',str(DE),str(log)],capture_output=True,text=True)
 got=d.stdout.strip();ok=valid and d.returncode==0 and got==str(expected).lower()
 return {'case':stem,'ok':ok,'expected':expected,'actual':got,'valid_capture':valid,'bytes':len(b)}
def audit(name):
 with tempfile.TemporaryDirectory(prefix='udp-trace-') as tmp:
  trace=Path(tmp)/'full.simlog';log=OUT/f'audit-{name}.team'
  load='1' if name=='rate9-rounded-median10' else '1.25'
  p=subprocess.run([str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale',load,'--program',str(SW),'--team-log',str(log),'--log',str(trace)],capture_output=True,text=True)
  assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr
  a=subprocess.run([str(AUDIT),str(trace),'10.70.10.200'],capture_output=True,text=True)
  result={'case':name,'ok':a.returncode==0,'output':a.stdout+a.stderr};print(json.dumps(result),flush=True)
  return result
def main():
 hashes={}
 for kind,path in [('switch',SW),('detect',DE)]:
  rebuilt=ROOT/f'examples/udp_catchup/target/{kind}/wasm32-unknown-unknown/release/udp_catchup.wasm'
  assert path.read_bytes()==rebuilt.read_bytes(),f'{kind}: Downloads is not the rebuilt binary'
  hashes[kind+'.wasm']=hashlib.sha256(path.read_bytes()).hexdigest()
 (OUT/'HASHES.json').write_text(json.dumps(hashes,indent=2)+'\n')
 jobs=[]
 for name,expected,opt in BASE['CASES']:
  path=OUT/f'baseline-{name}.toml';path.write_text(BASE['world'](opt))
  jobs.extend(('baseline-'+name,path,load,expected,False) for load in [1,1.25,1.5])
 for letter in 'abc':
  path=OUT/f'practice-{letter}.toml'
  subprocess.run(['python3',str(ROOT/'scripts/make-grid-world.py'),str(ROOT/f'worlds/practice/truth/run-{letter}.toml'),str(path)],check=True,capture_output=True)
  jobs.extend(('practice-'+letter,path,load,False,False) for load in [1,1.25,1.5])
 # These worlds plant other eggs; all are negative controls for UDP catch-up,
 # irrespective of their own egg's on/off label.
 answers=runpy.run_path(str(ROOT/'scripts/practice-check.py'))['read_toml']((ROOT/'worlds/practice/answers.toml').read_text())
 for row in answers['run']:
  jobs.append((f"official-e{row['egg']}-r{row['run']}",ROOT/'worlds/practice'/row['world'],row['load'],False,False))
 for name,expected,opt in CASES:
  path=OUT/f'{name}.toml';path.write_text(world(opt))
  jobs.extend((name,path,load,expected,opt.get('invalid',False)) for load in ([1] if opt.get('load_fixed') else [1,1.25,1.5]))
 with cf.ThreadPoolExecutor(4) as pool:
  results=[]
  for result in pool.map(run,jobs):
   results.append(result);print(json.dumps(result),flush=True)
   (OUT/'SIMULATIONS.json').write_text(json.dumps(results,indent=2)+'\n')
 print(f'{sum(r["ok"] for r in results)}/{len(results)} simulations passed',flush=True)
 audits=[audit(name) for name in ['baseline-on','loose-inside','latest-five','split-identity','six-keys-collision-limit','rate9-rounded-median10']]
 (OUT/'AUDIT.json').write_text(json.dumps(audits,indent=2)+'\n')
 if not all(r['ok'] for r in results+audits):raise SystemExit(1)
if __name__=='__main__':main()
