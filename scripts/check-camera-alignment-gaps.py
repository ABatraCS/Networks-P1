#!/usr/bin/env python3
"""Exercise actual detector WASM with lost-snapshot encodings of simulator logs."""
import importlib.util,json,struct,subprocess
from pathlib import Path
spec=importlib.util.spec_from_file_location('alignment',Path(__file__).with_name('check-camera-alignment.py'));m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
cases=[('quiet-gap','eight-bursts-1',[300],True),('boundary-gaps','eight-bursts-1',[0,380],True),('one-of-eight-lost','eight-bursts-1',[12],False),('one-of-many-lost','aligned-1',[12],True),('all-missing','aligned-1',list(range(381)),False),('inconsistent-markers','aligned-1',[300],False)]
results=[]
for name,source,gaps,want in cases:
 raw=bytearray((m.OUT/f'{source}.team').read_bytes());count=struct.unpack_from('<H',raw,6)[0]
 for j in gaps:
  struct.pack_into('<I',raw,16+4*j,0)
  if name!='inconsistent-markers':
   for s in range(count):
    for i in [j-1,j]:
     if 0<=i<380:struct.pack_into('<I',raw,1540+s*1528+8+4*i,0xffffffff)
 path=m.OUT/f'gap-{name}.team';path.write_bytes(raw)
 p=subprocess.run([str(m.SIM),'detect',str(m.DE),str(path)],capture_output=True,text=True,check=True)
 assert p.stdout.strip() in ('true','false')
 got=p.stdout.strip()=='true';results.append(dict(name=name,expected=want,actual=got,passed=got==want))
 print(results[-1])
(m.OUT/'GAP_CHECK.json').write_text(json.dumps(results,indent=2)+'\n')
assert all(r['passed'] for r in results)
