#!/usr/bin/env python3
"""Same-author controls for the Sync late-start hypothesis, never a submission."""
import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT/'examples/sync_late_start'
OUT = ROOT/'runs/sync-late-start-v4-validation'
SIM = ROOT/'target/release/competitive_net_sim'
SW = CRATE/'target/switch/wasm32-unknown-unknown/release/sync_late_start.wasm'
DE = CRATE/'target/detect/wasm32-unknown-unknown/release/sync_late_start.wasm'
AUDIT = CRATE/'target/release/audit'
spec = importlib.util.spec_from_file_location('worlds',ROOT/'scripts/make-traffic-worlds.py')
t = importlib.util.module_from_spec(spec)
spec.loader.exec_module(t)

# Expectations describe the behavioral hypothesis, not unknown grader labels.
CASES = [
    ('late20', True, {}), ('late12', True, {'start':12000}),
    ('late24', True, {'start':24000}), ('phase250', True, {'start':20250}),
    ('phase975', True, {'start':19975}), ('rate20', False, {'rate':20,'expected_by_load':{'1.5':True}}),
    ('rate30', False, {'rate':30,'width':990,'expected_by_load':{'1.5':True}}),
    ('rate31', True, {'rate':31}),
    ('rate100', True, {'rate':100}), ('shuffled', True, {'prefix':'10.211.77.0/24','host':99}),
    ('early', False, {'start':0}), ('short-delay', False, {'start':5000}),
    ('never-starts', False, {'start':40000}), ('too-late', False, {'start':30000}),
    ('late-steady', False, {'steady':True}), ('midrun-pause', False, {'early':True}),
    ('single-burst', False, {'stop':22000}), ('two-bursts', False, {'stop':26000}),
    ('three-bursts', True, {'stop':32000}),
    ('three-early-bursts', True, {'start':10050,'stop':19050}),
    ('four-bursts', True, {'stop':36000}),
    ('period2', False, {'period':2000}), ('period6', False, {'period':6000}),
    ('udp', False, {'proto':'udp'}), ('wrong-switch', False, {'switch':2}),
    ('two-sync-sources', True, {'sources':2}),
    ('same-source-early', False, {'early':True,'early_rate':1}),
    ('sixteen', True, {'sources':16,'rate':50}),
    ('seventeen', False, {'sources':17,'rate':50,'invalid':True}),
    ('five-collisions', True, {'collisions':5}),
    ('six-collisions', False, {'collisions':6}),
    ('320-steady', False, {'fill':True}),
    ('ordinary-configured-late-start', True, {'preset':True}),
]

def world(o):
    count=o.get('sources',1)
    hosts=[o.get('host',42)] if count==1 else list(range(1,count+1))
    kw={}
    if o.get('preset'):
        kw=dict(preset='amazon',rate_mbps=.4,peer=901,on_ms=1000,off_ms=3000,start_ms=20000)
    apps=t.app(900,o.get('switch',1),o.get('prefix','10.170.10.0/24'),'Candidate',str(hosts),**kw)
    apps+=t.app(901,6,'10.170.11.0/24','Peer','[185]')
    # A second periodic source active from startup must not contaminate identity.
    apps+=t.app(902,1,'10.171.12.0/24','Early periodic distractor','[9]',preset='amazon',
                rate_mbps=.3,peer=901,on_ms=1000,off_ms=3000,start_ms=0)
    apps+=t.app(903,2,'10.171.13.0/24','UDP distractor','[19]',preset='fortnite',
                rate_mbps=.4,size_bytes=200,peer=901)
    text=t.base(9041,'sync-late-start','Same-author hypothesis controls',apps,t.LOGIN_PEER_PREFIX)
    text=text[:text.index('[[app]]')]+apps+text[text.index('[workload]'):]
    text+=t.BACKGROUND
    if o.get('fill'):
        for j in range(5):
            text+=t.app(910+j,1,f'10.180.{j}.0/24','Fill',str(list(range(1,65))))
            text+=t.flow(910+j,901,1280,1000,'tcp',0,40000)
        return text
    for j in range(o.get('collisions',1)-1):
        text+=t.app(920+j,1,f'10.181.{j}.0/24','Hash collision',str(hosts))
        text+=t.flow(920+j,901,20,1000,'tcp',0,40000)
    if o.get('preset'):return text
    rate=o.get('rate',50)*count; proto=o.get('proto','tcp')
    if o.get('early'):text+=t.flow(900,901,o.get('early_rate',rate),1000,proto,1000,2000)
    start=o.get('start',20000)
    if o.get('steady'):return text+t.flow(900,901,rate,1000,proto,start,40000)
    for at in range(start,o.get('stop',40000),o.get('period',4000)):
        text+=t.flow(900,901,rate,1000,proto,at,min(at+o.get('width',1000),40000))
    return text

def detect(path):
    p=subprocess.run([str(SIM),'detect',str(DE),str(path)],capture_output=True,text=True,timeout=30)
    assert p.returncode==0,(p.stdout,p.stderr)
    assert p.stdout.strip() in ('true','false'),p.stdout
    return p.stdout.strip()=='true'

def run(job):
    name,want,o,load=job; stem=f'{name}-{load:g}'; log=OUT/f'{stem}.team'
    p=subprocess.run([str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale',str(load),
                      '--program',str(SW),'--team-log',str(log)],capture_output=True,text=True,timeout=120)
    output=p.stdout+p.stderr;(OUT/f'{stem}.txt').write_text(output)
    assert p.returncode==0 and 'program failed:' not in output,(stem,output[-3000:])
    b=log.read_bytes()
    assert len(b)%789==0 and len(b)<=12624,(stem,len(b))
    records=[b[i:i+789] for i in range(0,len(b),789)]
    assert any(r[2]==2 for r in records)==o.get('invalid',False),(stem,'invalid flag')
    actual=detect(log)
    result=dict(case=stem,expected=want,actual=actual,ok=want==actual,log_bytes=len(b))
    print(json.dumps(result),flush=True)
    return result

def audit(name):
    with tempfile.TemporaryDirectory(prefix='sync-audit-') as tmp:
        trace=Path(tmp)/'trace.simlog'; log=OUT/f'audit-{name}.team'
        p=subprocess.run([str(SIM),'run-world',str(OUT/f'{name}.toml'),'--load-scale','1',
                          '--program',str(SW),'--team-log',str(log),'--log',str(trace)],
                         capture_output=True,text=True,timeout=120)
        assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr,p.stdout+p.stderr
        a=subprocess.run([str(AUDIT),str(trace)],capture_output=True,text=True,timeout=120)
        (OUT/f'audit-{name}.txt').write_text(a.stdout+a.stderr)
        return dict(case=name,ok=a.returncode==0,output=a.stdout+a.stderr)

def log_tests():
    def shape(start=200):return [6 if i>=start and (i-start)%40<10 else 0 for i in range(390)]
    def rec(n,ip=123,kind=1):return struct.pack('<3BHI390H',0x53,4,kind,390,ip,*n)
    good=rec(shape()); cases=[('good',good,True),('empty',b'',False),('truncated',good[:-1],False),
        ('duplicate',good+good,True),('conflict',good+rec([0]*390),False),
        ('invalid',good+rec([0]*390,kind=2),False),('early',rec(shape(0)),False),
        ('sixteen',b''.join(rec(shape(),ip) for ip in range(16)),True),
        ('seventeen',b''.join(rec(shape(),ip) for ip in range(17)),False)]
    for tick in [0,50,199,200,250,389]:
        n=shape();n[tick]=65535;cases.append((f'unknown-{tick}',rec(n),False))
    bad=bytearray(good);bad[0]=0xc5;cases.append(('wrong-magic',bad,False))
    results=[]
    for name,b,want in cases:
        path=OUT/f'log-{name}.team';path.write_bytes(b);actual=detect(path)
        results.append(dict(case=name,expected=want,actual=actual,ok=actual==want))
    return results

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--cases',nargs='*')
    ap.add_argument('--loads',nargs='+',type=float,default=[1,1.5]);ap.add_argument('--audit',action='store_true')
    ap.add_argument('--audit-only',action='store_true',help='Rerun trace audits, retaining results only for identical WASMs.')
    args=ap.parse_args();OUT.mkdir(parents=True,exist_ok=True)
    hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [SW,DE]}
    if args.audit_only:
        report=json.loads((OUT/'RESULTS.json').read_text())
        assert report['hashes']==hashes,'WASMs changed: rerun full validation'
        report['audits']=[audit(n) for n in ['late20','phase975','sixteen','ordinary-configured-late-start','three-early-bursts']]
        (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
        print(json.dumps(report['audits'],indent=2))
        assert all(r['ok'] for r in report['audits'])
        return
    chosen=[c for c in CASES if not args.cases or c[0] in args.cases]
    manifest=[dict(case=n,expected=w,options=o) for n,w,o in chosen]
    (OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    for n,_,o in chosen:(OUT/f'{n}.toml').write_text(world(o))
    with cf.ThreadPoolExecutor(4) as pool:
        sims=list(pool.map(run,[(n,o.get("expected_by_load",{}).get(str(l),w),o,l) for n,w,o in chosen for l in args.loads]))
    logs=log_tests()
    audits=[audit(n) for n in ['late20','phase975','sixteen','ordinary-configured-late-start','three-early-bursts']
            if args.audit and any(c[0]==n for c in chosen)]
    report=dict(hashes=hashes,
                simulations=sims,log_tests=logs,audits=audits)
    (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
    for key,rows in [('simulations',sims),('WASM log tests',logs),('raw trace audits',audits)]:
        print(f'{sum(r["ok"] for r in rows)}/{len(rows)} {key} passed')
    assert all(r['ok'] for r in sims+logs+audits),[r for r in sims+logs+audits if not r['ok']]
if __name__=='__main__':main()
