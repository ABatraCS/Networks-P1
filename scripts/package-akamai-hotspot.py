#!/usr/bin/env python3
"""Preserve the tested Akamai pair and its source; do not submit a claim."""
import hashlib,json,shutil,subprocess,tarfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/akamai-hotspot-validation'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
 report=json.loads((OUT/'RESULTS.json').read_text())
 assert len(report['cases'])==15 and all(r['passed'] for r in report['cases'])
 assert sum(r.get('audit',{}).get('passed',False) for r in report['cases'])==4
 for path,digest in report['hashes'].items():assert sha(ROOT/path)==digest,path
 assert 'test result: ok. 4 passed' in (OUT/'BUILD_AND_CHECK.txt').read_text()
 truth_path=ROOT/'runs/submit/run3/akamai-analysis/summary.json'
 truth=json.loads(truth_path.read_text())
 for r in truth['inputs']:assert sha(ROOT/r['path'])==r['sha256']
 dest=OUT/'prepared'
 if dest.exists():dest=OUT/f'prepared-{sha(OUT/"RESULTS.json")[:12]}'
 dest.mkdir(exist_ok=False)
 for kind in ['switch','detect']:
  src=ROOT/f'examples/akamai_hotspot/target/{kind}/wasm32-unknown-unknown/release/akamai_hotspot.wasm'
  dst=dest/f'{kind}-akamai-hotspot.wasm';shutil.copy2(src,dst);assert sha(src)==sha(dst)
 for name in ['RESULTS.json','manifest.json','BUILD_AND_CHECK.txt']:shutil.copy2(OUT/name,dest/name)
 shutil.copy2(ROOT/'examples/akamai_hotspot/README.md',dest/'REQUIREMENTS.md')
 (dest/'TRUTH.json').write_text(json.dumps(dict(status='Retrospective evidence only; not a new detector execution on hidden truth',source_sha256=sha(truth_path),evidence=truth),indent=2)+'\n')
 (dest/'BASE_COMMIT').write_text(subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True))
 paths={ROOT/'Cargo.toml',ROOT/'Cargo.lock',ROOT/'scripts/check-akamai-hotspot.py',Path(__file__),ROOT/'runs/submit/run3/akamai-analysis/balanced-control.toml'}
 for folder in ['src','switch_program_sdk','switch_program_types','examples/akamai_hotspot']:
  paths.update(p for p in (ROOT/folder).rglob('*') if p.is_file() and 'target' not in p.relative_to(ROOT/folder).parts)
 hashes={str(p.relative_to(ROOT)):sha(p) for p in sorted(paths)}
 with tarfile.open(dest/'SOURCE.tar.gz','w:gz') as archive:
  for p in sorted(paths):archive.add(p,arcname=str(p.relative_to(ROOT)),recursive=False)
 with tarfile.open(dest/'SOURCE.tar.gz') as archive:
  for name,digest in hashes.items():assert hashlib.sha256(archive.extractfile(name).read()).hexdigest()==digest
 (dest/'SOURCE_SHA256.json').write_text(json.dumps(hashes,indent=2)+'\n')
 (dest/'README.md').write_text('# Akamai hotspot: prepared, not submitted\n\nThe named WASMs match RESULTS.json. REQUIREMENTS.md contains every threshold.\nTRUTH.json is historical evidence, not an executable truth test.\nBASE_COMMIT is only the checkout base; SOURCE.tar.gz captures dirty build inputs.\nRebuild simulator tools with cargo build --release, then make -C examples/akamai_hotspot check.\n')
 (dest/'SHA256SUMS').write_text(''.join(f'{sha(p)}  {p.name}\n' for p in sorted(dest.iterdir()) if p.is_file()))
 print(dest)
if __name__=='__main__':main()
