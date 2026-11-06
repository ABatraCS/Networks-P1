#!/usr/bin/env python3
"""Validate actual Amazon claim WASMs against independently generated controls."""
import argparse, concurrent.futures, json, os, subprocess, struct, tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
BASE=ROOT/'examples/amazon_bot/target'
SIM=Path(os.environ.get('SIM',ROOT/'target/release/competitive_net_sim'))
SW=BASE/'switch/wasm32-unknown-unknown/release/amazon_bot.wasm'
DE=BASE/'detect/wasm32-unknown-unknown/release/amazon_bot.wasm'
OUT=ROOT/'runs/amazon-bot-validation'
def detect(data,name):
    log=OUT/f'{name}.team';log.write_bytes(data)
    p=subprocess.run([str(SIM),'detect',str(DE),str(log)],capture_output=True,text=True,timeout=30)
    assert p.returncode==0 and p.stdout.strip() in ('true','false'),(name,p.stdout,p.stderr)
    return p.stdout.strip()=='true'
def run(job):
    world,load,want,scope=job;stem=f'{scope}-{world.stem}-{load}'
    log=OUT/f'{stem}.team'
    p=subprocess.run([str(SIM),'run-world',str(world),'--load-scale',str(load),'--program',str(SW),'--team-log',str(log)],capture_output=True,text=True,timeout=180)
    (OUT/f'{stem}.txt').write_text(p.stdout+p.stderr)
    assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr,(stem,p.stdout[-1500:],p.stderr[-1500:])
    data=log.read_bytes();assert len(data)%180==0 and len(data)<=2880,(stem,len(data))
    assert all(data[i:i+3]==bytes([0xa6,1,1]) for i in range(0,len(data),180)),(stem,'invalid capture')
    got=detect(data,stem)
    return dict(name=stem,scope=scope,expected=want,actual=got,passed=got==want if want is not None else None,log_bytes=len(data))
def record(port,ip,counts,multi=0,mixed=0):
    return struct.pack('<4B3IQ39I',0xa6,1,1,port,ip,multi,mixed,0,*counts)
def mutations():
    bot=[47]*39;shop=[160 if s%16<8 else 0 for s in range(39)]
    a=record(0,0x0a0101c8,bot);b=record(1,0x0a010151,shop);good=a+b
    cases=[('positive',good,True),('reorder',b+a,True),('duplicate',good+good,True),('empty',b'',False),('truncated',good[:-1],False),
           ('no-shoppers',a,False),('wrong-network',a+record(1,0x0a010251,shop),False),('multiple-sources',record(0,0x0a0101c8,bot,1)+b,False),
           ('mixed-network',a+record(1,0x0a010151,shop,1,1),False),('all-steady',a+record(1,0x0a010151,bot),False)]
    for value in (0,0xffffffff,44,45,49,50):
        for bins in (1,2,3):
            n=bot.copy();n[20:20+bins]=[value]*bins
            want=45<=value<=49
            cases.append((f'{bins}-bins-{value}',record(0,0x0a0101c8,n)+b,want))
    for active,quiet,want in [(11,12,False),(12,11,False),(12,12,True)]:
        n=[1]+[5]*6+[0]*quiet+[5]*(active-6)+[1]*(38-active-quiet)
        cases.append((f'shopper-sums-{active}-{quiet}',a+record(1,0x0a010151,n),want))
    for start,length,want in [(1,36,True),(2,36,True),(3,36,True),(2,35,False)]:
        n=[0]*39;n[start:start+length]=[47]*length
        cases.append((f'contiguous-{start}-{length}',record(0,0x0a0101c8,n)+b,want))
    for value,want in [(9,False),(10,True),(11,False),(12,False)]:
        n=[10]*39;n[20:23]=[value]*3
        cases.append((f'low-rate-three-bins-{value}',record(0,0x0a0101c8,n)+b,want))
    for rate,want in [(9,False),(10,True),(37,True),(1000,True)]:cases.append((f'rate-{rate}',record(0,0x0a0101c8,[rate]*39)+b,want))
    conflict=bot.copy();conflict[2]+=1;cases.append(('conflict',good+record(0,0x0a0101c8,conflict),False))
    invalid=bytearray(180);invalid[:3]=bytes([0xa6,1,2]);cases.append(('invalid',good+invalid,False))
    version=bytearray(good);version[1]=2;cases.append(('version',version,False))
    for total,want in [(16,True),(17,False)]:
        data=good+b''.join(record(i,0x0b000001+i,[0]*39) for i in range(2,total));cases.append((f'profiles-{total}',data,want))
    results=[]
    for name,data,want in cases:
        got=detect(data,'mutation-'+name);results.append(dict(name=name,expected=want,actual=got,passed=got==want))
    return results
def capacity_checks():
    base=(ROOT/'worlds/amazon-bot/s7/yes-reference.toml').read_text();results=[]
    for extra,want in [(13,True),(14,False),(32,False)]:
        text=base
        for i in range(extra):
            text+=f'\n[[app]]\nid = {9000+i}\nswitch = 7\nprefix = "10.250.{i}.0/24"\nhosts = [1]\nname = "Capacity distractor {i}"\npreset = "netflix"\nrate_mbps = 0.048\nsize_bytes = 200\npeer = 301\n'
        world=OUT/f'capacity-{extra}.toml';world.write_text(text);log=OUT/f'capacity-{extra}.team'
        p=subprocess.run([str(SIM),'run-world',str(world),'--program',str(SW),'--team-log',str(log)],capture_output=True,text=True,timeout=180)
        (OUT/f'capacity-{extra}.txt').write_text(p.stdout+p.stderr)
        assert p.returncode==0 and 'program failed:' not in p.stdout+p.stderr,(p.stdout,p.stderr)
        data=log.read_bytes();got=detect(data,f'capacity-{extra}')
        assert len(data)==(2880 if extra==13 else 180),(extra,len(data))
        results.append(dict(extra_sources=extra,expected=want,actual=got,passed=got==want,log_bytes=len(data),invalid_record=data[2]==2))
    return results
def main():
    ap=argparse.ArgumentParser();ap.add_argument('--audit',action='store_true');args=ap.parse_args()
    OUT.mkdir(parents=True,exist_ok=True)
    # Agent-owned original worlds and expectations remain untouched. S7 variants
    # normalize placement to the observed topology; portable originals are a separate scope.
    manifest=json.loads((ROOT/'worlds/amazon-bot/s7/answers.json').read_text())
    jobs=[(ROOT/'worlds/amazon-bot/s7'/r['file'],load,r['expected'],'core') for r in manifest for load in (1,1.25,1.5)]
    jobs += [(ROOT/'worlds/amazon-bot/s7'/r['file'],load,None,'explore') for r in json.loads((ROOT/'worlds/amazon-bot/s7/exploratory.json').read_text()) for load in (1,1.25,1.5)]
    jobs += [(ROOT/'worlds/truth-like/run1.toml',load,True,'full-model') for load in (1,1.25,1.5)]
    for letter in 'abc':
        path=OUT/f'practice-{letter}.toml'
        subprocess.run(['python3',str(ROOT/'scripts/make-grid-world.py'),str(ROOT/f'worlds/practice/truth/run-{letter}.toml'),str(path)],capture_output=True,text=True,check=True)
        jobs += [(path,load,False,'practice') for load in (1,1.25,1.5)]
    results=[]
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        for r in pool.map(run,jobs):results.append(r);print(json.dumps(r),flush=True)
    mutant=mutations();capacity=capacity_checks();audit=[]
    if args.audit:
        for name in ('yes-reference','no-ordinary-only','near-two-alternating-hosts','near-staggered-ordinary-population'):
            world=ROOT/f'worlds/amazon-bot/s7/{name}.toml'
            assert world.exists(), world
            with tempfile.TemporaryDirectory(prefix='amazon-trace-') as temp:
                trace=Path(temp)/'trace.simlog';log=Path(temp)/'team.log'
                p=subprocess.run([str(SIM),'run-world',str(world),'--load-scale','1.25','--program',str(SW),'--team-log',str(log),'--log',str(trace)],capture_output=True,text=True,timeout=180)
                assert p.returncode==0,(p.stdout,p.stderr)
                p=subprocess.run([str(BASE/'release/audit'),str(trace)],capture_output=True,text=True,timeout=90)
                audit.append(dict(name=name,passed=p.returncode==0,output=p.stdout+p.stderr));print(audit[-1],flush=True)
    report=dict(simulations=results,capacity=capacity,mutations=mutant,audits=audit)
    (OUT/'RESULTS.json').write_text(json.dumps(report,indent=2)+'\n')
    core=[r for r in results if r['expected'] is not None]
    summary=f"Labeled simulations {sum(r['passed'] for r in core+capacity)}/{len(core)+len(capacity)}; exploratory {len(results)-len(core)} (unscored); mutations {sum(r['passed'] for r in mutant)}/{len(mutant)}; audits {sum(r['passed'] for r in audit)}/{len(audit)}; max log {max(r['log_bytes'] for r in results+capacity)} bytes"
    print(summary);(OUT/'RESULTS.txt').write_text(summary+'\n')
    raise SystemExit(not all(r['passed'] for r in core+capacity+mutant+audit))
if __name__=='__main__':main()
