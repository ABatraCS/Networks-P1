#!/usr/bin/env python3
"""Preserve the tested 100ms pair and exact local build inputs; never submit."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import tarfile

ROOT=Path(__file__).resolve().parent.parent
RUN=ROOT/'runs/udp-catchup-100ms-aligned-cycles-validation'
OUT=RUN/'prepared'
CRATE=ROOT/'examples/udp_catchup_100ms'
report=json.loads((RUN/'RESULTS.json').read_text())
assert len(report['simulations'])==70 and len(report['log_tests'])==55 and len(report['audits'])==4
assert all(r['ok'] for key in ['simulations','log_tests','audits'] for r in report[key])
build_log=(RUN/'BUILD_AND_CHECK.txt').read_text()
assert all(f'test result: ok. {n} passed' in build_log for n in (13,11,7))
paths={kind:CRATE/f'target/{kind}/wasm32-unknown-unknown/release/udp_catchup_100ms.wasm' for kind in ['switch','detect']}
hashes={kind+'.wasm':hashlib.sha256(p.read_bytes()).hexdigest() for kind,p in paths.items()}
assert sorted(report['hashes'].values())==sorted(hashes.values()),'Builds differ from validated WASMs'
assert not OUT.exists(),'Preserve the existing package; use a new destination for a different build'
OUT.mkdir()
for kind,p in paths.items():shutil.copy2(p,OUT/(kind+'.wasm'))
shutil.copy2(RUN/'RESULTS.json',OUT/'RESULTS.json')
shutil.copy2(RUN/'BUILD_AND_CHECK.txt',OUT/'BUILD_AND_CHECK.txt')
files=[ROOT/'Makefile',ROOT/'Cargo.toml',ROOT/'Cargo.lock',ROOT/'scripts/check-udp-catchup-100ms.py',
       ROOT/'scripts/package-udp-catchup-100ms.py',ROOT/'scripts/make-traffic-worlds.py']
for directory in [CRATE,ROOT/'switch_program_sdk',ROOT/'switch_program_types']:
    files.extend(p for p in directory.iterdir() if p.is_file() and p.suffix in ('.toml','.lock','.md'))
    files.extend((directory/'src').rglob('*.rs'))
files.extend((ROOT/'src').rglob('*.rs'))
files.extend((CRATE/'tests').rglob('*.rs'))
files.extend((ROOT/'tests/fixtures/fortnite-run3').glob('*.csv'))
files=sorted(set(files))
source_hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
(OUT/'SOURCE_SHA256.json').write_text(json.dumps(source_hashes,indent=2)+'\n')
with tarfile.open(OUT/'source.tar.gz','w:gz') as archive:
    for p in files:archive.add(p,arcname=str(p.relative_to(ROOT)))
base=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
(OUT/'BASE_COMMIT').write_text(base+'\n')
hashes['source.tar.gz']=hashlib.sha256((OUT/'source.tar.gz').read_bytes()).hexdigest()
(OUT/'SHA256SUMS').write_text(''.join(f'{digest}  {name}\n' for name,digest in hashes.items()))
(OUT/'README.md').write_text(f'''# UDP catch-up 100ms — prepared, not submitted

Exact source archive includes the new uncommitted implementation over base `{base}`.
The pair logs exact 100ms source-IP counts at S2 and sums them into aligned
seconds. With N the median known second (N >= 20 packets/s), it needs four
back-to-back 5 s cycles, the first dip by second 19: a second with <= N/5
packets, then one with >= 1.5N, then three within 75-125% of N.
Use both v3 files.

Validation: 70/70 simulator classifications, 55/55 actual-WASM log checks,
4/4 independent raw-ingress audits, 13/13 native unit tests, 11/11 release
detector unit tests, and 7/7 run3 fixture tests in both configurations.
See RESULTS.json and BUILD_AND_CHECK.txt. The source README documents the
rule and its scope assumptions.

Typical positive log: 789 bytes; maximum: 12,624 bytes. Final output is batched.
The 20 s of measured run3 history passes on its own (four cycles). Only
aligned seconds are tested, so a hold starting mid-second is missed. Synthetic
controls do not prove a hidden-egg win.

No upload, claim, ledger update, commit, or push was performed.
''')
print(OUT)
print((OUT/'SHA256SUMS').read_text())
