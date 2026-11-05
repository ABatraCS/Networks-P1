#!/usr/bin/env python3
"""Reproducible controlled traffic, real WASM logger and detector checks."""
from pathlib import Path
import subprocess
ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'runs/bottleneck-validation'
SIM = ROOT / 'target/release/competitive_net_sim'
BASE = ROOT / 'examples/bottleneck/target'

def world(name, swap=False, order=False, stagger=False, alone=None, equal=False, smooth=False):
    text = '''[world]
name = "bottleneck-control"
seed = 6701
version = 1
family = "harness"
[params]
link_capacity_mbps = 100
link_latency_us = 500
queue_capacity_bytes = 10000
warmup_ms = 1000
duration_ms = 40000
delivery_floor_pct = 0.0
packet_size_bytes = 1000
control_delay_us = 2000
[[switch]]
id = 5
[[switch]]
id = 6
[[switch]]
id = 7
[[switch]]
id = 8
[[link]]
a = 5
b = 6
[[link]]
a = 8
b = 6
[[link]]
a = 6
b = 7
capacity_mbps = 10
[workload]
kind = "mixed"
size_bytes = 1000
[observe]
punt_events_per_s = 80
punt_backlog = 64
export_bytes_per_s = 16000
export_burst_bytes = 8000
[harness]
keepalive_ms = 100
log_cap_bytes = 24576
'''
    for i in range(2):
        if alone is not None and i != alone: continue
        ip = (2-i if swap else i+1)
        rate, on, off, start = (10,800,200,2000) if i == 0 else (80,50,950,2200)
        if order: start = 2020 if i == 0 else 2000
        if stagger and i == 1: start = 2900
        if equal: rate,on,off,start = 40,100,900,2000
        if smooth: rate = rate * on / (on+off)
        text += f'''\n[[app]]
id = {100+i}
switch = {5 if i == 0 else 8}
prefix = "10.{ip}.1.0/24"
hosts = [1]
name = "sender-{i}"
preset = "{'netflix' if smooth else 'amazon'}"
rate_mbps = {rate}
size_bytes = 1000
peer = 200
'''
        if not smooth: text += f'on_ms = {on}\noff_ms = {off}\nstart_ms = {start}\n'
    text+='''\n[[app]]
id = 200
switch = 7
prefix = "10.3.1.0/24"
hosts = [1]
name = "receiver"
'''
    path = OUT / f'{name}.toml'; path.write_text(text); return path

def inspect(data):
    pos=0; seen={}; invalid=0
    while pos<len(data):
        assert data[pos:pos+2]==b'\xb7\x02'
        side,bad,n=data[pos+2:pos+5]; end=pos+17+14*n
        assert end<=len(data)
        sec=int.from_bytes(data[pos+5:pos+9],'little')
        counts={int.from_bytes(data[j:j+4],'little'):int.from_bytes(data[j+4:j+12],'little') for j in range(pos+17,end,14)}
        seen[side,sec]=counts; invalid+=bad if sec>=2 else 0; pos=end
    assert pos==len(data) and not invalid and len(data)<24576
    assert all((s,t) in seen for s in [6,7] for t in range(2,39)), 'missing telemetry'
    last=min(max(t for s,t in seen if s==side) for side in [6,7])
    offered=seen[6,last]; received=seen[7,last]
    return {str(ip):round(1-received.get(ip,0)/n,3) for ip,n in offered.items() if n}

if __name__=='__main__':
    OUT.mkdir(parents=True,exist_ok=True)
    cases=[('overlap',{},True),('identities',{'swap':True},True),('arrival-order',{'order':True},True),('staggered',{'stagger':True},False),('alone-a',{'alone':0},False),('alone-b',{'alone':1},False),('equal',{'equal':True},False),('smooth',{'smooth':True},False)]
    results=[]
    for name,kw,expected in cases:
        path=world(name,**kw); log=OUT/f'{name}.team'
        p=subprocess.run([str(SIM),'run-world',str(path),'--program',str(BASE/'switch/wasm32-unknown-unknown/release/bottleneck.wasm'),'--team-log',str(log)],capture_output=True,text=True)
        (OUT/f'{name}.txt').write_text(p.stdout+p.stderr)
        assert p.returncode==0 and 'program failed' not in p.stdout+p.stderr, p.stdout+p.stderr
        fractions=inspect(log.read_bytes())
        p=subprocess.run([str(SIM),'detect',str(BASE/'detect/wasm32-unknown-unknown/release/bottleneck.wasm'),str(log)],capture_output=True,text=True,check=True)
        got=p.stdout.strip()=='true'; ok=got==expected
        line=f'{name}: {"PASS" if ok else "FAIL"} expected={expected} got={got} bytes={log.stat().st_size} loss_fractions={fractions}'
        print(line,flush=True);results.append((ok,line))
    (OUT/'RESULTS.txt').write_text('\n'.join(line for _,line in results)+'\n')
    raise SystemExit(not all(ok for ok,_ in results))
