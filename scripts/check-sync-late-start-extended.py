#!/usr/bin/env python3
"""Expanded, pre-labeled Sync hypothesis controls. Does not tune the detector.

Keeps the original validation and prepared artifacts intact. Expected answers
test the documented observational rule, not the unknown hidden egg definition.
"""
import argparse
import concurrent.futures as cf
import hashlib
import importlib.util
import json
import re
from pathlib import Path
import struct

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location('sync_base', ROOT/'scripts/check-sync-late-start.py')
b = importlib.util.module_from_spec(spec)
spec.loader.exec_module(b)
b.OUT = ROOT/'runs/sync-late-start-v4-extended'
t = b.t

# Timing inputs deliberately avoid snapshot edges by 50 ms. Exact inequalities
# are tested separately using encoded integer-bin profiles.
CASES = [
    ('start-9.95', False, {'start':9950}),
    ('start-10.05', True, {'start':10050}),
    ('start-26.05', True, {'start':26050}),
    ('start-26.15', False, {'start':26150}),
    ('short-bursts', False, {'width':200}),
    ('width700', True, {'width':700}),
    ('width1300', True, {'width':1300}),
    ('long-bursts', False, {'width':1700}),
    ('period3500', False, {'period':3500}),
    ('period3600', True, {'period':3600}),
    ('period3700', True, {'period':3700}),
    ('period4500', True, {'period':4500}),
    ('period3400', False, {'period':3400}),
    ('period4600', False, {'period':4600}),
    ('jitter-within-band', True, {'starts':[20050,24050,27950,32150,36050]}),
    ('missed-cycle', False, {'starts':[20050,24050,32050,36050]}),
    ('volume-changes-20pct', True, {'factors':[1,.8,1.2,1,1]}),
    ('volume-changes-2x', False, {'factors':[1,1,2,1,1]}),
    ('packet-size200', True, {'size':200}),
    ('packet-size900', True, {'size':900}),
    ('different-seed', True, {'seed':18529}),
    ('different-peer-each-burst', True, {'peer_alternation':True}),
    ('alternating-sources', False, {'source_alternation':True}),
    ('late-source-with-early-udp', True, {'early_udp':True}),
    ('same-source-background-tcp', False, {'background_tcp':True}),
    ('late-source-downstream-wire-loss', True, {'loss':50}),
    ('late-source-downstream-outage', True, {'outage':True}),
    ('late-source-congested-path', True, {'congestion':True}),
    ('early-source-congested-path', False, {'congestion':True,'start':50}),
    ('early-source-downstream-outage', False, {'outage':True,'start':50}),
]
AUDITS = ['start-10.05','start-26.05','jitter-within-band',
          'late-source-downstream-wire-loss','late-source-congested-path']

def world(o):
    text=b.world({'start':40000}) # retain baseline apps, distractors and unrelated plants
    text=text.replace('seed = 9041',f'seed = {o.get("seed",9041)}')
    if o.get('source_alternation'):
        text+=t.app(904,1,'10.179.20.0/24','Alternating source','[43]')
    if o.get('peer_alternation'):
        text+=t.app(905,7,'10.179.21.0/24','Second peer','[44]')
    if o.get('early_udp'):text+=t.flow(900,901,50,200,'udp',1000,2000)
    if o.get('background_tcp'):text+=t.flow(900,901,10,1000,'tcp',0,40000)
    if o.get('loss'):text+=t.plant('wire_loss',a=1,b=6,loss_pct=float(o['loss']))
    if o.get('outage'):text+=t.plant('fail',a=1,b=6,at_ms=0,for_ms=30000)
    if o.get('congestion'):
        text+=t.app(906,1,'10.179.22.0/24','Contending sender A','[45]')
        text+=t.app(907,1,'10.179.23.0/24','Contending sender B','[46]')
        text+=t.flow(906,901,2000,1000,'tcp',0,40000)
        text+=t.flow(907,901,2000,1000,'tcp',0,40000)
        text+='\n[[harness.queue]]\nswitch = 1\ntoward = 6\npackets = 1\n'
    starts=o.get('starts',list(range(o.get('start',20050),40000,o.get('period',4000))))
    for j,at in enumerate(starts):
        src=904 if o.get('source_alternation') and j%2 else 900
        dst=905 if o.get('peer_alternation') and j%2 else 901
        factors=o.get('factors',[1]);rate=50*factors[j%len(factors)]
        text+=t.flow(src,dst,rate,o.get('size',1000),'tcp',at,min(at+o.get('width',1000),40000))
    return text

def log_cases():
    """Truth-independent exact edge cases; labels recorded before WASM execution."""
    cases=[]
    def shape(start=200,width=10,period=40,rate=40):
        return [rate if i>=start and (i-start)%period<width else 0 for i in range(390)]
    def rec(n,ip=123):return struct.pack('<3BHI390H',0x53,4,1,390,ip,*n)
    def add(name,n,want):cases.append((name,rec(n),want))
    for start,want in [(99,False),(100,True),(101,True),(259,True),(260,True),(261,False)]:
        add(f'first-{start}',shape(start=start),want)
    for width,want in [(4,False),(5,True),(6,True),(14,True),(15,True),(16,False)]:
        add(f'width-{width}',shape(width=width),want)
    for period,want in [(34,False),(35,True),(36,True),(44,True),(45,True),(46,False)]:
        add(f'period-{period}',shape(period=period),want)
    for gap,want in [(24,False),(25,True),(26,True)]:
        add(f'quiet-gap-{gap}',shape(width=35-gap,period=35),want)
    # Burst volume baseline 400; exercise exact integer bounds, not rounded rates.
    for total,want in [(299,False),(300,True),(301,True),(499,True),(500,True),(501,False)]:
        n=shape();n[240:250]=[total//10+(i<total%10) for i in range(10)]
        add(f'volume-{total}',n,want)
    for total,want in [(29,False),(30,False),(31,True),(32,True)]:
        n=shape(rate=3)
        for start in range(200,380,40):
            n[start:start+10]=[total//10+(i<total%10) for i in range(10)]
        add(f'minimum-volume-{total}',n,want)
    for start,rate in [(311,1),(330,5000),(389,1)]:
        n=shape();n[310:]=[0]*80;n[start:]=[rate]*(390-start)
        add(f'ignored-final-run-{start}',n,True)
    # Exhaust every location of lost coverage and unexpected early traffic.
    for tick in range(390):
        n=shape();n[tick]=65535;add(f'unknown-{tick}',n,False)
    for tick in range(200):
        n=shape();n[tick]=1
        # The immediately preceding bin extends the first burst and still fits.
        add(f'early-single-packet-{tick}',n,tick==199)
    # Every possible starting phase across one second, safely inside delay bounds.
    for start in range(190,210):add(f'phase-{start}',shape(start=start),True)
    n=shape();n[245]=0;add('hole-inside-burst',n,False)
    n=shape();n[240:250]=[0]*10;add('missing-middle-burst',n,False)
    n=shape();n[320:]=[0]*70;add('stops-after-three',n,True)
    for count in [2,3,4]:
        n=shape(start=100);end=100+(count-1)*40+10;n[end:]=[0]*(390-end)
        add(f'early-stop-after-{count}',n,count>=3)
    n=shape(start=260);add('three-complete-plus-cutoff',n,True)
    # A partial fourth burst cannot substitute for a third complete burst.
    n=[0]*390
    for start in [260,305,385]:n[start:min(start+10,390)]=[40]*min(10,390-start)
    add('two-complete-plus-partial',n,False)
    good=rec(shape())
    for offset,value in [(0,0),(1,0),(1,1),(1,2),(1,3),(2,0),(2,2),(3,0),(4,0)]:
        n=bytearray(good);n[offset]=value;cases.append((f'header-{offset}-{value}',n,False))
    for cut in [1,2,4,5,8,9,10,388,788]:cases.append((f'truncated-{cut}',good[:cut],False))
    cases.extend([
        ('trailing-byte',good+b'\0',False),
        ('reordered-records',rec([0]*390,456)+good,True),
        ('conflict-before-good',rec([0]*390)+good,False),
        ('maximum-exact-count',rec(shape(rate=65534)),True),
        ('max-ip',rec(shape(),0xffffffff),True),
        ('zero-ip',rec(shape(),0),True),
        ('duplicate-under-cap',good*31,True),
        ('duplicate-over-cap',good*32,False),
    ])
    return cases

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--loads',nargs='+',type=float,default=[1,1.5])
    ap.add_argument('--cases',nargs='*');ap.add_argument('--audit',action='store_true')
    ap.add_argument('--logs-only',action='store_true');args=ap.parse_args()
    b.OUT.mkdir(parents=True,exist_ok=True)
    chosen=[] if args.logs_only else [c for c in CASES if not args.cases or c[0] in args.cases]
    encoded=log_cases()
    manifest=dict(worlds=[dict(case=n,expected=w,options=o) for n,w,o in chosen],
                  logs=[dict(case=n,expected=w,sha256=hashlib.sha256(data).hexdigest()) for n,data,w in encoded])
    (b.OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    for name,_,o in chosen:(b.OUT/f'{name}.toml').write_text(world(o))
    def run_world(job):
        try:return b.run(job)
        except Exception as exc:
            n,w,_,load=job
            return dict(case=f'{n}-{load:g}',expected=w,actual=None,ok=False,error=str(exc))
    with cf.ThreadPoolExecutor(4) as pool:
        sims=list(pool.map(run_world,[(n,w,o,l) for n,w,o in chosen for l in args.loads]))
    def run_log(case):
        name,data,want=case;path=b.OUT/f'log-{name}.team';path.write_bytes(data)
        actual=b.detect(path);return dict(case=name,expected=want,actual=actual,ok=want==actual)
    with cf.ThreadPoolExecutor(4) as pool:logs=list(pool.map(run_log,encoded))
    audits=[]
    for name in AUDITS:
        if not args.audit or not any(c[0]==name for c in chosen):continue
        result=b.audit(name)
        # Confirm that the intended adversarial mechanism actually occurred.
        reason={'late-source-congested-path':'QueueFull',
                'late-source-downstream-wire-loss':'WireLoss'}.get(name)
        if reason:
            found=re.search(r'drop source=10\.170\.10\.42 reason='+reason+r' count=(\d+)',result['output'])
            result['candidate_drops']=int(found[1]) if found else 0
            result['ok']=result['ok'] and result['candidate_drops']>0
        audits.append(result)
    report=dict(hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [b.SW,b.DE]},
                simulations=sims,log_tests=logs,audits=audits)
    (b.OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
    inputs=[Path(__file__).resolve(),ROOT/'scripts/check-sync-late-start.py',
            ROOT/'scripts/make-traffic-worlds.py',b.CRATE/'src/bin/audit.rs',b.AUDIT,b.SIM]
    provenance={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in inputs}
    (b.OUT/'PROVENANCE.json').write_text(json.dumps(provenance,indent=2)+'\n')
    for key,rows in [('simulations',sims),('WASM log tests',logs),('trace audits',audits)]:
        print(f'{sum(r["ok"] for r in rows)}/{len(rows)} {key} passed')
    failures=[r for r in sims+logs+audits if not r['ok']]
    assert not failures,failures
if __name__=='__main__':main()
