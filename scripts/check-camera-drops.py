#!/usr/bin/env python3
"""Six real-WASM checks for the broad camera loss/load hypothesis (not egg29 labels)."""
import hashlib
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'runs/camera-drops-validation'
BASE = ROOT / 'examples/camera_drops'
SIM = ROOT / 'target/release/competitive_net_sim'
SWITCH = BASE / 'target/switch/wasm32-unknown-unknown/release/camera_drops.wasm'
DETECT = BASE / 'target/detect/wasm32-unknown-unknown/release/camera_drops.wasm'
# Set before execution. run20 intentionally differs from the old shallow-queue
# hypothesis: ordinary-depth burst congestion IS positive for this broad rule.
CASES = [(16, True, 'overlapping cameras, shallow queue'),
         (20, True, 'overlapping cameras, ordinary queue'),
         (1, False, 'smooth cameras'),
         (2, False, 'breathing link elsewhere'),
         (11, False, 'sustained overload on camera link'),
         (22, False, 'camera-like loss on another link')]

def read_log(path):
    raw = path.read_bytes()
    assert len(raw) == 31*44
    rows = []
    for b in struct.iter_unpack('<4sIHHQQQQ', raw):
        magic, sec, port, peer, capacity, time, size, drops = b
        assert magic == b'CAM1' and peer == 7 and capacity > 0
        assert time//10**9 == sec
        rows.append(dict(sec=sec, port=port, capacity=capacity, time=time, bytes=size, drops=drops))
    assert [r['sec'] for r in rows] == list(range(2,33))
    intervals = []
    for a,b in zip(rows,rows[1:]):
        assert a['port']==b['port'] and a['capacity']==b['capacity']
        size, drops = b['bytes']-a['bytes'], b['drops']-a['drops']
        assert size>=0 and drops>=0
        load = size*8*10**9/(b['time']-a['time'])/a['capacity']
        intervals.append(dict(second=a['sec'],load_pct=load*100,drops=drops,
                              qualifies=drops>=10 and size>0 and load<=.7))
    return rows, intervals

def main():
    OUT.mkdir(parents=True,exist_ok=True)
    results=[]
    for number, expected, reason in CASES:
        name=f'run{number:02}'
        world=ROOT/f'worlds/lossy/{name}.toml'
        team=OUT/f'{name}.team'
        cmd=[str(SIM),'run-world',str(world),'--program',str(SWITCH),'--team-log',str(team)]
        if number==16: cmd+=['--log',str(OUT/f'{name}.simlog')]
        p=subprocess.run(cmd,capture_output=True,text=True)
        output=p.stdout+p.stderr
        (OUT/f'{name}.txt').write_text(output)
        assert p.returncode==0 and not any(x in output.lower() for x in ['program failed','trapped','fuel exhaustion','output-too-large']),output
        rows, intervals=read_log(team)
        p=subprocess.run([str(SIM),'detect',str(DETECT),str(team)],capture_output=True,text=True,check=True)
        assert p.stdout.strip() in ('true','false'),p.stdout+p.stderr
        got=p.stdout.strip()=='true'
        result=dict(world=str(world.relative_to(ROOT)),world_sha256=hashlib.sha256(world.read_bytes()).hexdigest(),
                    reason=reason,expected=expected,got=got,passed=got==expected,
                    qualifying=sum(r['qualifies'] for r in intervals),bytes=team.stat().st_size,intervals=intervals)
        results.append(result)
        print(f'{name}: expected={expected} got={got}, {result["qualifying"]}/30 qualifying seconds ({reason})',flush=True)
    (OUT/'RESULTS.json').write_text(json.dumps(results,indent=2)+'\n')
    assert all(r['passed'] for r in results),'See RESULTS.json; expectations are not changed after execution.'
    print('PASS: 6/6 simulator cases; all 31 snapshots present, 1,364 bytes each log.')
    raw=(OUT/'run16.team').read_bytes()
    late=bytearray(raw)
    for offset in range(0,len(late),44):
        stamp=struct.unpack_from('<Q',late,offset+20)[0]
        struct.pack_into('<Q',late,offset+20,stamp+250_000_000)
    variations=[('missing-snapshot',raw[:10*44]+raw[11*44:],True),
                ('250ms-late',late,True),('too-few-intervals',raw[:20*44],False)]
    for name,data,expected in variations:
        path=OUT/f'{name}.team';path.write_bytes(data)
        p=subprocess.run([str(SIM),'detect',str(DETECT),str(path)],capture_output=True,text=True,check=True)
        assert p.stdout.strip()==str(expected).lower(),(name,p.stdout,p.stderr)
        print(f'PASS: detector WASM {name} -> {expected}')

if __name__=='__main__': main()
