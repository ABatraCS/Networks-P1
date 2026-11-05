#!/usr/bin/env python3
"""Audit source counters against full simulator packet events, with temporary traces."""
from pathlib import Path
import runpy
import subprocess
import tempfile
ROOT=Path(__file__).resolve().parent.parent
m=runpy.run_path(str(ROOT/'scripts/check-netflix-side.py'))
OUT=m['OUT'];OUT.mkdir(exist_ok=True,parents=True)
AUDIT=ROOT/'examples/netflix_side/target/release/audit'
results=[]
for name in ['on','wrong-destination','multi-source','udp-side','mixed-200-600','side-499b']:
 case=next(c for c in m['CASES'] if c[0]==name)
 world=OUT/f'audit-{name}.toml';world.write_text(m['world'](name,case[2]))
 with tempfile.TemporaryDirectory(prefix='netflix-audit-') as tmp:
  trace=Path(tmp)/'trace.simlog';log=OUT/f'audit-{name}.team'
  p=subprocess.run([str(m['SIM']),'run-world',str(world),'--load-scale','1.25','--program',str(m['SWITCH']),'--team-log',str(log),'--log',str(trace)],capture_output=True,text=True)
  (OUT/f'audit-{name}.txt').write_text(p.stdout+p.stderr)
  if p.returncode:raise RuntimeError(p.stderr)
  result=subprocess.run([str(AUDIT),str(trace)],capture_output=True,text=True)
  line=f'{name}: {result.stdout.strip()} {result.stderr.strip()}'.strip()
  print(line,flush=True);results.append(line)
  (OUT/'AUDIT.txt').write_text('\n'.join(results)+'\n')
  if result.returncode:raise RuntimeError('trace audit failed')
