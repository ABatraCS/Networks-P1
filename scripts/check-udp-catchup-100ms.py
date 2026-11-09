#!/usr/bin/env python3
"""Measured-WASM controls, malformed logs, and independent raw-ingress audits.

These worlds model quiet/catch-up demand; they are not recovered hidden worlds.
Run after building the switch, detector, simulator and native audit executable.
"""
import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parent.parent
OUT=ROOT/'runs/udp-catchup-100ms-spec-pairs-validation'
CRATE=ROOT/'examples/udp_catchup_100ms'
SIM=ROOT/'target/release/competitive_net_sim'
SW=CRATE/'target/switch/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm'
DE=CRATE/'target/detect/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm'
AUDIT=CRATE/'target/release/audit'
spec=importlib.util.spec_from_file_location('worlds',ROOT/'scripts/make-traffic-worlds.py')
t=importlib.util.module_from_spec(spec);spec.loader.exec_module(t)
CASES=[
 ('burst10ms',True,{}),('burst100ms',True,{'burst':100}),('burst200ms',True,{'burst':200}),
 # Aligned seconds: a hold starting 0.25 s or more into a second leaves > N/5 in it.
 ('phase50ms',True,{'phase':50}),('phase250ms',False,{'phase':250}),
 ('phase500ms',False,{'phase':500}),('phase975ms',True,{'phase':975}),
 ('rate10',False,{'rate':10}),('rate25',True,{'rate':25}),('rate100',True,{'rate':100}),
 ('shuffled',True,{'prefix':'10.211.77.0/24','host':99}),
 ('steady',False,{'steady':True}),('no-catchup',False,{'catchup':False}),
 ('excess-burst',True,{'extra':3}),('late-burst',True,{'late':500}),
 # The 1 s burst puts about 99 packets (1.76N) in the catch-up second.
 ('whole-second-double',True,{'burst':1000}),
 # A 2 s hold pairs its second silent second with the catch-up.
 ('short-gap',False,{'quiet':500}),('long-gap',True,{'quiet':2000}),
 # 0.8 s leaves about N/5 in the dip second, on the threshold: not asserted.
 ('gap700ms',False,{'quiet':700}),('gap1600ms',True,{'quiet':1600}),
 # Pairs may sit at any spacing.
 ('period4',True,{'period':4000}),('period6',True,{'period':6000}),
 ('three-events',False,{'start':5000,'stop':20000}),
 ('four-events',True,{'start':5000,'stop':25000}),
 ('five-events',True,{'start':5000,'stop':30000}),
 # The hold at 0 s is in skipped second 0, leaving three pairs.
 ('four-events-from-zero',False,{'stop':20000}),
 ('late-start-20s',True,{'start':20000}),('late-start-25s',False,{'start':25000}),
 ('tcp',False,{'proto':'tcp'}),('wrong-switch',False,{'switch':3}),
 ('same-source-background',False,{'same_background':56}),
 ('sixteen-sources',True,{'sources':16,'rate':30,'burst':200,'clean':True}),
 ('seventeen-sources',False,{'sources':17,'rate':30,'burst':200,'clean':True,'invalid':True}),
 ('five-collisions',True,{'collisions':5,'clean':True}),
 # The candidate's first packet is at 1.2 s: sixth into a full bucket, so never logged.
 ('six-collisions',False,{'collisions':6,'clean':True}),
 # Colliders after the candidate: the overflow no longer hides the resident candidate.
 ('six-collisions-late',True,{'collisions':6,'collision_start':2000,'clean':True}),
 ('320-steady-sources',False,{'fill':True,'clean':True}),
]

def world(o):
    count=o.get('sources',1);host=o.get('host',200)
    hosts=[host] if count==1 else list(range(1,count+1))
    extra=t.app(900,o.get('switch',2),o.get('prefix','10.70.10.0/24'),'Candidate',str(hosts))
    extra+=t.app(901,4,'10.70.11.0/24','Peer','[185]')
    text=t.base(9035,'udp-100ms','100ms quiet and catch-up controls',extra,t.LOGIN_PEER_PREFIX)
    if o.get('clean'):
        text=text[:text.index('[[app]]')]+extra+t.app(990,0,'10.188.0.0/24','Background','[1]',preset='netflix',rate_mbps=.001,size_bytes=100,peer=901)+text[text.index('[workload]'):]
    else:text+=t.BACKGROUND
    if o.get('fill'):
        for j in range(5):
            text+=t.app(910+j,2,f'10.170.{j}.0/24','Fill',str(list(range(1,65))))
            text+=t.flow(910+j,901,640,200,'udp',0,40000)
        return text
    for j in range(o.get('collisions',1)-1):
        text+=t.app(920+j,2,f'10.180.{j}.0/24','Collision',f'[{host}]')
        text+=t.flow(920+j,901,20,200,'udp',o.get('collision_start',0),40000)
    rate=o.get('rate',56)*count;proto=o.get('proto','udp')
    def flow(start,end,pps):
        return t.flow(900,901,pps,200,proto,max(0,start),min(40000,end)) if start<end and start<40000 else ''
    if o.get('steady'):return text+flow(0,40000,rate)
    if o.get('same_background'):text+=flow(0,40000,o['same_background'])
    phase=o.get('phase',0);q=o.get('quiet',1200);b=o.get('burst',10);period=o.get('period',5000)
    text+=flow(0,phase,rate)
    for at in range(phase,40000,period):
        if not o.get('start',0)<=at<o.get('stop',40000):
            text+=flow(at,at+period,rate);continue
        late=o.get('late',0)
        text+=flow(at+q,at+q+late,rate)
        rebound=rate*(q+b)/b*o.get('extra',1) if o.get('catchup',True) else rate
        text+=flow(at+q+late,at+q+late+b,rebound)
        text+=flow(at+q+late+b,at+period,rate)
    return text

def detect(path):
    p=subprocess.run([str(SIM),'detect',str(DE),str(path)],capture_output=True,text=True)
    assert p.returncode==0,(p.stdout,p.stderr)
    assert p.stdout.strip() in ('true','false'),p.stdout
    return p.stdout.strip()=='true'

def run(job):
    name,want,o,load=job;stem=f'{name}-{load:g}';log=OUT/f'{stem}.team'
    p=subprocess.run([str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale',str(load),
        '--program',str(SW),'--team-log',str(log)],capture_output=True,text=True)
    output=p.stdout+p.stderr;(OUT/f'{stem}.txt').write_text(output)
    assert p.returncode==0 and 'program failed:' not in output,(stem,output[-2000:])
    data=log.read_bytes()
    assert len(data)%789==0 and len(data)<=12624,(stem,len(data))
    records=[data[i:i+789] for i in range(0,len(data),789)]
    assert all(b[:2]==bytes([197,3]) and struct.unpack_from('<H',b,3)[0]==390 for b in records)
    assert any(b[2]==2 for b in records)==o.get('invalid',False),(stem,'invalid marker')
    actual=detect(log)
    result=dict(case=stem,expected=want,actual=actual,ok=want==actual,log_bytes=len(data))
    print(json.dumps(result),flush=True)
    return result

def audit(name):
    with tempfile.TemporaryDirectory(prefix='udp-100ms-audit-') as tmp:
        trace=Path(tmp)/'trace.simlog';log=OUT/f'audit-{name}.team'
        p=subprocess.run([str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale','1',
            '--program',str(SW),'--team-log',str(log),'--log',str(trace)],capture_output=True,text=True)
        assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr,p.stdout+p.stderr
        a=subprocess.run([str(AUDIT),str(trace)],capture_output=True,text=True)
        (OUT/f'audit-{name}.txt').write_text(a.stdout+a.stderr)
        return dict(case=name,ok=a.returncode==0,output=a.stdout+a.stderr)

def log_tests():
    def shape(split=2,phase=0,quiet=11):
        result=[]
        for i in range(390):
            p=(i-phase)%50
            result.append(0 if p<quiet else ((quiet+split)*6//split+int(p-quiet<(quiet+split)*6%split)) if p<quiet+split else 6)
        return result
    def rec(n,ip=123,kind=1):return struct.pack('<3BHI390H',197,3,kind,390,ip,*n)
    cases=[]
    # A hold r bins into a second leaves r 6s in the dip second (m/5 = 12); at 9 it silences the next.
    want_by_phase=[True,True,True,False,False,False,False,False,False,True]
    for split in [1,2,3]:
        for phase in range(10):cases.append((f'split{split}-phase{phase}',rec(shape(split,phase)),want_by_phase[phase]))
    for quiet,want in [(7,False),(9,False),(10,True),(16,True),(20,True)]:
        cases.append((f'quiet-{quiet}-deciseconds',rec(shape(3,0,quiet)),want))
    a=shape();good=rec(a)
    bad=bytearray(good);bad[1]=2
    cases += [('old-version',bad,False),('truncated',good[:-1],False),('duplicate',good+good,True),
        ('conflict',good+rec([6]*390),False),('invalid',good+rec([0]*390,kind=2),False),('empty',b'',False),
        ('sixteen',b''.join(rec(a,ip) for ip in range(16)),True),
        ('seventeen',b''.join(rec(a,ip) for ip in range(17)),False)]
    for at,want in [(2,True),(200,True),(389,True)]:
        n=shape();n[at]=65535;cases.append((f'unknown-{at}',rec(n),want))
    n=shape()
    for i in range(13,390,50):n[i]=100
    cases.append(('oversized-third-bin',rec(n),True))
    n=shape()
    for i in range(13,390,50):n[i]=0
    cases.append(('zero-third-bin',rec(n),True))
    def seconds(normal,dips,catchup=None):
        s=[normal]*39
        for at in dips:s[at]=0;s[at+1]=2*normal if catchup is None else catchup
        return [v//10+int(j<v%10) for v in s for j in range(10)]
    cases += [('three-pairs',rec(seconds(50,[5,10,15])),False),('four-pairs',rec(seconds(50,[5,10,15,20])),True),
        # Second 0 is skipped.
        ('four-pairs-from-second-zero',rec(seconds(50,[0,5,10,15])),False),
        ('four-irregular-pairs',rec(seconds(50,[3,11,20,33])),True),
        ('median-19',rec(seconds(19,range(0,39,5))),False),('median-20',rec(seconds(20,range(0,39,5))),True),
        # m = 50: a catch-up needs >= 1.6m = 80.
        ('catchup-80-of-50',rec(seconds(50,range(0,39,5),80)),True),
        ('catchup-79-of-50',rec(seconds(50,range(0,39,5),79)),False)]
    results=[]
    for name,data,want in cases:
        path=OUT/f'log-{name}.team';path.write_bytes(data);actual=detect(path)
        results.append(dict(case=name,expected=want,actual=actual,ok=actual==want))
    return results

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--cases',nargs='*');ap.add_argument('--loads',nargs='+',type=float,default=[1,1.5]);ap.add_argument('--audit',action='store_true');args=ap.parse_args()
    OUT.mkdir(parents=True,exist_ok=True)
    chosen=[c for c in CASES if not args.cases or c[0] in args.cases]
    for name,_,o in chosen:(OUT/f'{name}.toml').write_text(world(o))
    with cf.ThreadPoolExecutor(4) as pool:
        results=list(pool.map(run,[(n,w,o,l) for n,w,o in chosen for l in args.loads]))
    logs=log_tests()
    audits=[audit(n) for n in ['burst10ms','burst200ms','phase975ms','sixteen-sources'] if any(c[0]==n for c in chosen)] if args.audit else []
    report=dict(hashes={p.name+str(i):hashlib.sha256(p.read_bytes()).hexdigest() for i,p in enumerate([SW,DE])},simulations=results,log_tests=logs,audits=audits)
    (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
    for key,values in [('simulations',results),('WASM log tests',logs),('raw trace audits',audits)]:
        print(f'{sum(r["ok"] for r in values)}/{len(values)} {key} passed')
    assert all(r['ok'] for r in results+logs+audits),[r for r in results+logs+audits if not r['ok']]
if __name__=='__main__':main()
