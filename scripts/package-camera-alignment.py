#!/usr/bin/env python3
"""Preserve exact locally validated camera-alignment artifacts; no submission."""
import hashlib,json,shutil,subprocess,tarfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/camera-alignment-v2-validation'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
 report=json.loads((OUT/'RESULTS.json').read_text())
 gaps=json.loads((OUT/'GAP_CHECK.json').read_text());assert len(gaps)==6 and all(r['passed'] for r in gaps)
 assert len(report['cases'])==81 and all(r['passed'] for r in report['cases'])
 assert sum(r.get('audit_ok',False) for r in report['cases'])==6
 for p,digest in report['hashes'].items():assert sha(ROOT/p)==digest,p
 dest=OUT/'prepared'
 if dest.exists():dest=OUT/f'prepared-{sha(OUT/"RESULTS.json")[:12]}'
 dest.mkdir(exist_ok=False)
 for kind in ['switch','detect']:
  p=ROOT/f'examples/camera_alignment/target/{kind}/wasm32-unknown-unknown/release/camera_alignment.wasm'
  q=dest/f'{kind}-camera-alignment.wasm';shutil.copy2(p,q);assert sha(p)==sha(q)
 for name in ['RESULTS.json','TRUTH.json','manifest.json','CHECK.txt','NATIVE_CHECK.txt','GAP_CHECK.json']:
  shutil.copy2(OUT/name,dest/name)
 for p in OUT.glob('*-*.audit.txt'):shutil.copy2(p,dest/p.name)
 shutil.copy2(ROOT/'examples/camera_alignment/README.md',dest/'REQUIREMENTS.md')
 (dest/'BASE_COMMIT').write_text(subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True))
 paths={ROOT/'Cargo.toml',ROOT/'Cargo.lock'}
 for folder in ['src','switch_program_sdk','switch_program_types','examples/camera_alignment']:
  paths.update(p for p in (ROOT/folder).rglob('*') if p.is_file() and 'target' not in p.relative_to(ROOT/folder).parts)
 for script in ['check-camera-alignment.py','check-camera-alignment-gaps.py','analyze-camera-alignment.py','package-camera-alignment.py','make-traffic-worlds.py']:
  paths.add(ROOT/'scripts'/script)
 hashes={str(p.relative_to(ROOT)):sha(p) for p in sorted(paths)}
 with tarfile.open(dest/'SOURCE.tar.gz','w:gz') as archive:
  for p in sorted(paths):archive.add(p,arcname=str(p.relative_to(ROOT)),recursive=False)
 with tarfile.open(dest/'SOURCE.tar.gz') as archive:
  for name,digest in hashes.items():assert hashlib.sha256(archive.extractfile(name).read()).hexdigest()==digest
 (dest/'SOURCE_SHA256.json').write_text(json.dumps(hashes,indent=2)+'\n')
 (dest/'README.md').write_text('# Camera alignment: prepared, not submitted\n\nThe named WASMs match the tested pair. See REQUIREMENTS.md and RESULTS.json.\nBASE_COMMIT identifies the checkout base; SOURCE.tar.gz preserves actual dirty build inputs.\nTRUTH.json is a retrospective partial-coverage evidence check, not a new truth run.\nRebuild the simulator with cargo build --release, then make -C examples/camera_alignment check.\n')
 (dest/'SHA256SUMS').write_text(''.join(f'{sha(p)}  {p.name}\n' for p in sorted(dest.iterdir()) if p.is_file()))
 print(dest)
if __name__=='__main__':main()
