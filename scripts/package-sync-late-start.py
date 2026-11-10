#!/usr/bin/env python3
"""Package a validated local pair without submitting or replacing old artifacts."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile

ROOT=Path(__file__).resolve().parent.parent
OUT=ROOT/'runs/sync-late-start-v4-validation'
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    report=json.loads((OUT/'RESULTS.json').read_text())
    for key in ['simulations','log_tests','audits']:
        assert report[key] and all(r['ok'] for r in report[key]),key
    for path,digest in report['hashes'].items():assert sha(ROOT/path)==digest,path
    extended=ROOT/'runs/sync-late-start-v4-extended'
    extra=json.loads((extended/'RESULTS.json').read_text())
    assert extra['hashes']==report['hashes']
    for key in ['simulations','log_tests','audits']:
        assert extra[key] and all(r['ok'] for r in extra[key]),key
    dest=OUT/'prepared'
    # A second package gets a distinct directory rather than replacing an earlier pair.
    if dest.exists():
        suffix=sha(OUT/'RESULTS.json')[:12]
        dest=OUT/f'prepared-{suffix}'
    dest.mkdir(exist_ok=False)
    crate=ROOT/'examples/sync_late_start'
    for kind in ['switch','detect']:
        source=crate/f'target/{kind}/wasm32-unknown-unknown/release/sync_late_start.wasm'
        target=dest/f'{kind}-sync-late-start.wasm';shutil.copy2(source,target)
        assert sha(target)==sha(source)
    for name in ['RESULTS.json','TRUTH.json','CHECK.txt','manifest.json']:
        shutil.copy2(OUT/name,dest/name)
    for name in ['RESULTS.json','CHECK.txt','manifest.json','PROVENANCE.json']:
        shutil.copy2(extended/name,dest/('EXTENDED_'+name))
    shutil.copy2(crate/'README.md',dest/'REQUIREMENTS.md')
    commit=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
    (dest/'BASE_COMMIT').write_text(commit+'\n')
    paths={ROOT/'Cargo.toml',ROOT/'Cargo.lock',ROOT/'Makefile'}
    for directory in ['src','switch_program_sdk','switch_program_types','examples/sync_late_start']:
        paths.update(p for p in (ROOT/directory).rglob('*') if p.is_file()
                     and 'target' not in p.relative_to(ROOT/directory).parts)
    for script in ['check-sync-late-start.py','check-sync-late-start-extended.py','analyze-sync-late-start.py','package-sync-late-start.py',
                   'make-traffic-worlds.py','traffic-vs-run1.py','stress-check.py']:
        paths.add(ROOT/'scripts'/script)
    paths.add(ROOT/'worlds/practice/truth/run-c.toml')
    source_hashes={str(p.relative_to(ROOT)):sha(p) for p in sorted(paths)}
    with tarfile.open(dest/'SOURCE.tar.gz','w:gz') as archive:
        for p in sorted(paths):archive.add(p,arcname=str(p.relative_to(ROOT)),recursive=False)
    with tarfile.open(dest/'SOURCE.tar.gz') as archive:
        for name,digest in source_hashes.items():
            assert hashlib.sha256(archive.extractfile(name).read()).hexdigest()==digest,name
    (dest/'SOURCE_SHA256.json').write_text(json.dumps(source_hashes,indent=2)+'\n')
    (dest/'README.md').write_text(
        '# Sync late-start: prepared, not submitted\n\n'
        'The named switch/detect WASMs match RESULTS.json and passed all recorded checks.\n'
        'See REQUIREMENTS.md for the exact rule and limitations. No egg win or difficulty is established.\n'
        'BASE_COMMIT is the checkout base, not a claim that these new files were committed.\n'
        'SOURCE.tar.gz and SOURCE_SHA256.json preserve actual build inputs and local validation tools.\n'
        'The source archive includes the working Makefile with pre-existing unrelated targets.\n'
        'TRUTH.json is retrospective evidence; it is not a compatible full detector truth test.\n'
        'Rebuild/validate from source with make check-sync-late-start.\n')
    files=sorted(p for p in dest.iterdir() if p.is_file())
    (dest/'SHA256SUMS').write_text(''.join(f'{sha(p)}  {p.name}\n' for p in files))
    print(dest)
if __name__=='__main__':main()
