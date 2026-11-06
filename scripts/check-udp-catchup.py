#!/usr/bin/env python3
"""Actual simulator/WASM controls for the UDP catch-up hypothesis; not hidden grading."""
import importlib.util, subprocess, struct
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
OUT=ROOT/'runs/udp-catchup-validation'
SIM=ROOT/'target/release/competitive_net_sim'
BASE=ROOT/'examples/udp_catchup/target'
SW=BASE/'switch/wasm32-unknown-unknown/release/udp_catchup.wasm'
DE=BASE/'detect/wasm32-unknown-unknown/release/udp_catchup.wasm'
s=importlib.util.spec_from_file_location('t',ROOT/'scripts/make-traffic-worlds.py');t=importlib.util.module_from_spec(s);s.loader.exec_module(t)
CASES=[('on',True,{}),('phase2',True,{'phase':2}),('rate20',True,{'rate':20}),('rate100',True,{'rate':100}),('shuffled',True,{'prefix':'10.211.77.0/24','host':99}),('size900',True,{'size':900}),('steady',False,{'shape':[1,1,1,1,1]}),('no-catchup',False,{'shape':[0,1,1,1,1]}),('triple',False,{'shape':[0,3,1,1,1]}),('wrong-order',False,{'shape':[0,1,2,1,1]}),('no-pause',False,{'shape':[1,2,1,1,1]}),('tcp',False,{'proto':'tcp'}),('short',False,{'stop':20000}),('wrong-switch',False,{'switch':3}),('absent',False,{'rate':0})]
def world(opt):
 extra=t.app(900,opt.get('switch',2),opt.get('prefix','10.70.10.0/24'),'Candidate',f'[{opt.get("host",200)}]')+t.app(901,4,'10.70.11.0/24','Peer','[185]')
 text=t.base(9035,'udp-catchup','UDP periodic catch-up control',extra,t.LOGIN_PEER_PREFIX)+t.BACKGROUND
 pattern=opt.get('shape',[0,2,1,1,1]);rate=opt.get('rate',47)
 for sec in range(40):
  mult=pattern[(sec+opt.get('phase',0))%5]
  if mult and rate and sec*1000<opt.get('stop',40000):text+=t.flow(900,901,rate*mult,opt.get('size',200),opt.get('proto','udp'),sec*1000,(sec+1)*1000)
 return text

def run(name,path,load,expected):
 stem=f'{name}-{load}';log=OUT/f'{stem}.team'
 p=subprocess.run([str(SIM),'run-world',str(path),'--load-scale',str(load),'--program',str(SW),'--team-log',str(log)],capture_output=True,text=True)
 (OUT/f'{stem}.txt').write_text(p.stdout+p.stderr)
 assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr,(stem,(p.stdout+p.stderr)[-1500:])
 data=log.read_bytes();assert len(data)%164==0 and len(data)<=2624,(stem,len(data))
 rows=[struct.unpack('<4BI39I',data[i:i+164]) for i in range(0,len(data),164)]
 assert all(r[:2]==(0xc5,2) and r[2]!=2 for r in rows),(stem,'invalid capture')
 assert all(r[2]==1 and r[3]==39 for r in rows),(stem,'bad profile header')
 d=subprocess.run([str(SIM),'detect',str(DE),str(log)],capture_output=True,text=True)
 assert d.returncode==0 and d.stdout.strip()==str(expected).lower(),(stem,expected,d.stdout,d.stderr)
 return f'PASS {stem}: {expected}; {len(data)} bytes'
if __name__=='__main__':
 OUT.mkdir(parents=True,exist_ok=True);results=[]
 for name,expected,opt in CASES:
  path=OUT/f'{name}.toml';path.write_text(world(opt))
  for load in [1,1.25,1.5]:
   line=run(name,path,load,expected);results.append(line);print(line,flush=True)
 for letter in 'abc':
  path=OUT/f'practice-{letter}.toml'
  subprocess.run(['python3',str(ROOT/'scripts/make-grid-world.py'),str(ROOT/f'worlds/practice/truth/run-{letter}.toml'),str(path)],check=True,capture_output=True)
  for load in [1,1.25,1.5]:
   line=run('practice-'+letter,path,load,False);results.append(line);print(line,flush=True)
 # Exercise malformed telemetry through the actual detector WASM too.
 good=(OUT/'on-1.team').read_bytes()
 records=[good[i:i+164] for i in range(0,len(good),164)]
 profile=next(r for r in records if r[2]==1)
 conflict=bytearray(profile);conflict[8]^=1
 invalid=bytearray(records[0]);invalid[2]=2
 old=bytearray(good);old[1]=0
 cases=[('missing',good[164:],False),('truncated',good[:-1],False),
        ('conflict',good+conflict,False),('invalid',good+invalid,False),
        ('old-format',old,False),('duplicate',good+good,True),
        ('reordered',b''.join(reversed(records)),True),('empty',b'',False)]
 for name,data,want in cases:
  path=OUT/f'mutation-{name}.team';path.write_bytes(data)
  p=subprocess.run([str(SIM),'detect',str(DE),str(path)],capture_output=True,text=True)
  assert p.returncode==0 and p.stdout.strip()==str(want).lower(),(name,p.stdout,p.stderr)
  line=f'PASS mutation-{name}: {want}';results.append(line);print(line,flush=True)
 (OUT/'RESULTS.txt').write_text('\n'.join(results)+f'\n{len(results)}/{len(results)} passed\n')
