#!/usr/bin/env python3
"""Exercise the actual detector WASM with corrupted and adversarial captured logs."""
import random
import runpy
import struct
import subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
m=runpy.run_path(str(ROOT/'scripts/check-netflix-side.py'));out=m['OUT']
raw=(out/'on-1.team').read_bytes()
rows=[raw[i:i+29] for i in range(0,len(raw),29)]
parsed=[list(struct.unpack('<BBB H 6I',r)) for r in rows]
candidate=next(r[2] for r in parsed if r[2]<32 and r[4]>100 and r[5]>0)
shuffled=rows.copy();random.Random(9035).shuffle(shuffled)
cases=[('original',raw,True),('shuffled',b''.join(shuffled),True),('duplicates',raw+raw,True),
 ('truncated',raw[:-1],False),('empty',b'',False),('bad-version',bytes([raw[0],99])+raw[2:],False),
 ('missing-heartbeat',b''.join(r for r in rows if not(r[2]==254 and int.from_bytes(r[3:5],'little')==20)),False),
 ('missing-port',b''.join(r for r in rows if not(r[2]==candidate and int.from_bytes(r[3:5],'little')==20)),False),
 ('invalid',raw+struct.pack('<BBB H 6I',0x4e,2,255,20,0,0,0,0,0,0),False)]
for name in ['no-small','all-acked','wrong-destination','overflow-values','split-ack-owner','mean-500','mean-499']:
 modified=[]
 for source in parsed:
  r=source.copy()
  if r[2]==candidate:
   if name=='no-small':r[5]=0;r[8]=0
   elif name=='mean-500':r[8]=500*r[5]
   elif name=='mean-499':r[8]=499*r[5]
   elif name=='all-acked':r[6]=r[4]+r[5]
   elif name=='wrong-destination':r[7]=r[5]
   elif name=='overflow-values':r[4:7]=[2**32-1]*3
   elif name=='split-ack-owner':
    modified.append(struct.pack('<BBB H 6I',0x4e,2,31,r[3],0,0,r[6],0,0,0));r[6]=0
  modified.append(struct.pack('<BBB H 6I',*r))
 cases.append((name,b''.join(modified),name=='mean-499'))
conflict=parsed[0].copy();conflict[4]+=1
cases.append(('conflicting-duplicate',raw+struct.pack('<BBB H 6I',*conflict),False))
results=[]
for name,data,expected in cases:
 path=out/f'mutant-{name}.team';path.write_bytes(data)
 p=subprocess.run([str(m['SIM']),'detect',str(m['DETECT']),str(path)],capture_output=True,text=True)
 ok=p.returncode==0 and p.stdout.strip()==str(expected).lower()
 line=f'{"PASS" if ok else "FAIL"} {name}: expected={expected} got={p.stdout.strip()} exit={p.returncode}'
 print(line);results.append((line,ok))
summary=f'{sum(ok for _,ok in results)}/{len(results)} WASM log mutations passed'
print(summary);(out/'MUTATIONS.txt').write_text('\n'.join(x for x,_ in results)+'\n'+summary+'\n')
raise SystemExit(not all(ok for _,ok in results))
