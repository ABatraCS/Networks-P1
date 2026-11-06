#!/usr/bin/env python3
"""Boundary and malformed-log checks through the exact Downloads detector WASM."""
import struct,subprocess,json,os
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
OUT=Path(os.environ.get('UDP_AUDIT_OUT',str(ROOT/'runs/udp-catchup-preflight')));OUT.mkdir(parents=True,exist_ok=True)
DE=Path(os.environ.get('UDP_DETECT',str(Path.home()/'Downloads/detect-udp-catchup.wasm')))
SIM=ROOT/'target/release/competitive_net_sim'
def rec(kind,sec,ip=0,counts=None):return struct.pack('<4BI39I',197,2,kind,sec,ip,*(counts if counts is not None else [0]*39))
heart=b''
def pulse(n=47,phase=0):return [[0,2*n,n,n,n][(s+phase)%5] for s in range(39)]
def log(counts):return heart+rec(1,39,123,counts)
cases=[]
for n in [10,37,47,100,1000000000]:
 for phase in [0,1,4]:cases.append((f'rate-{n}-phase-{phase}',log(pulse(n,phase)),True))
for n in [0,1,9]:cases.append((f'below-floor-{n}',log(pulse(n)),False))
for start in [1,5,14]:
 for cycles in [4,5]:
  a=[47]*39
  for i in range(5*cycles):a[start+i]=[0,94,47,47,47][i%5]
  cases.append((f'cycles-{cycles}-start-{start}',log(a),cycles==5))
for name,pat,want in [
 ('lower-inclusive',[15,170,75,100,125],True),('upper-inclusive',[15,230,125,100,75],True),
 ('pause-outside',[16,200,100,100,100],False),('rebound-low',[0,169,100,100,100],False),
 ('rebound-high',[0,231,100,100,100],False),('normal-low',[0,200,74,100,100],False),
 ('normal-high',[0,200,126,100,100],False),('max-values',[2**32-1]*5,False)]:
 cases.append((name,log([pat[s%5] for s in range(39)]),want))
good=log(pulse());records=[good[i:i+164] for i in range(0,len(good),164)]
old=bytearray(good);old[1]=1
cases += [('missing-profile',good[164:],False),('truncated',good[:-1],False),
 ('conflicting-profile',good+rec(1,39,123,[47]*39),False),('invalid-marker',good+rec(2,39),False),
 ('old-version',old,False),('duplicate',good+good,True),('reordered',b''.join(reversed(records)),True),
 ('empty',b'',False),('heartbeat-has-ip',good+rec(0,1,99),False),('profile-wrong-second',heart+rec(1,38,123,pulse()),False),
 ('sixteen-profiles',heart+b''.join(rec(1,39,i,pulse()) for i in range(16)),True),
 ('seventeen-profiles',heart+b''.join(rec(1,39,i,pulse()) for i in range(17)),False)]
for at,want in [(1,True),(20,False),(38,True)]:
 a=pulse();a[at]=2**32-1;cases.append((f'unknown-second-{at}',log(a),want))
for high in [False,True]:
 a=[47]*39
 for cycle in range(5):
  pat=([15,200,125,125,125] if high else [0,170,75,75,75]) if cycle==0 else [0,200,100,100,100]
  a[5+5*cycle:10+5*cycle]=pat
 cases.append((f'no-total-limit-{high}',log(a),True))
results=[]
for name,data,want in cases:
 path=OUT/f'log-{name}.team';path.write_bytes(data)
 p=subprocess.run([str(SIM),'detect',str(DE),str(path)],capture_output=True,text=True)
 result={'case':name,'ok':p.returncode==0 and p.stdout.strip()==str(want).lower(),'expected':want,'actual':p.stdout.strip(),'stderr':p.stderr}
 results.append(result)
(OUT/'LOG-TESTS.json').write_text(json.dumps(results,indent=2)+'\n')
print(f'{sum(r["ok"] for r in results)}/{len(results)} exact-WASM log checks passed')
assert all(r['ok'] for r in results),[r for r in results if not r['ok']]
