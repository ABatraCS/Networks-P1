#!/usr/bin/env python3
"""Retain reproducible Login grid checks, log sizes and focused-log invariants."""
import concurrent.futures as cf
import subprocess
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'runs/login-validation'
SIM = ROOT / 'target/release/competitive_net_sim'
SWITCH = ROOT / 'examples/our_logger/target/login/wasm32-unknown-unknown/release/our_logger.wasm'
DETECT = ROOT / 'examples/our_detectors/target/wasm32-unknown-unknown/release/egg32_login_stop.wasm'

def inspect(data):
    """Claim format only: all known IDs introduced, S8 only, full seconds."""
    pos, count, secs = 0, 0, set()
    while pos < len(data):
        tag = data[pos]
        if tag == 31:
            first, n = data[pos+1:pos+3]
            assert first == count+1
            count += n; pos += 3+5*n
        elif tag == 32:
            assert data[pos+1] == 8
            sec = int.from_bytes(data[pos+2:pos+4],'little'); secs.add(sec)
            n=data[pos+4]
            for start in range(pos+5,pos+5+7*n,7): assert data[start] <= count
            pos += 5+7*n
        else: raise AssertionError(f'unexpected tag {tag}')
    assert pos == len(data)
    assert secs == set(range(39)), f'incomplete seconds: {sorted(secs)}'
    assert len(data) < 24576

def run(row):
    stem, world, load, expect = row
    log=OUT/f'{stem}.team'
    p=subprocess.run([str(SIM),'run-world',str(world),'--load-scale',str(load),'--program',str(SWITCH),'--team-log',str(log)],capture_output=True,text=True)
    (OUT/f'{stem}.txt').write_text(p.stdout+p.stderr)
    if p.returncode: return f'{stem}: FAIL simulator exit {p.returncode}',False,0
    data=log.read_bytes()
    try: inspect(data)
    except (AssertionError,IndexError) as e: return f'{stem}: FAIL log invariant {e}',False,len(data)
    d=subprocess.run([str(SIM),'detect',str(DETECT),str(log)],capture_output=True,text=True)
    answer=d.stdout.strip()
    ok=d.returncode==0 and answer==str(expect).lower()
    return f'{stem}: {"PASS" if ok else "FAIL"} expected={str(expect).lower()} got={answer} bytes={len(data)}',ok,len(data)

if __name__ == '__main__':
    OUT.mkdir(parents=True,exist_ok=True)
    read_toml = runpy.run_path(str(ROOT/'scripts/practice-check.py'))['read_toml']
    cases=read_toml((ROOT/'worlds/login/answers.toml').read_text())['run']
    jobs=[(f'login-{r["run"]:02}',ROOT/'worlds/login'/r['world'],r['load'],r['on']) for r in cases]
    for name in 'abc':
        world=OUT/f'grid-{name}.toml'
        subprocess.run(['python3',str(ROOT/'scripts/make-grid-world.py'),str(ROOT/f'worlds/practice/truth/run-{name}.toml'),str(world)],check=True)
        jobs += [(f'grid-{name}-{load}',world,load,False) for load in [1,1.25,1.5]]
    results=[]
    with cf.ThreadPoolExecutor(8) as pool:
        for result in pool.map(run,jobs):
            results.append(result);print(result[0],flush=True)
    summary=f'{sum(r[1] for r in results)}/{len(results)} passed; max log {max(r[2] for r in results)} bytes'
    print(summary,flush=True)
    (OUT/'RESULTS.txt').write_text('\n'.join(r[0] for r in results)+'\n'+summary+'\n')
    raise SystemExit(not all(r[1] for r in results))
