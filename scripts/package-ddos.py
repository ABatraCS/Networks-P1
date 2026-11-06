#!/usr/bin/env python3
"""Package only the exact locally validated DDoS WASMs. Does not submit a claim."""
import hashlib
import json
import shutil
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'runs/submit/claim-ddos'
VALIDATION = ROOT / 'runs/ddos-validation'

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    assert not (OUT / 'RESULT.txt').exists(), 'Preserve submitted artifacts; use a new package path.'
    report = json.loads((VALIDATION / 'VALIDATION.json').read_text())
    assert all(r['execution_ok'] and r['capture_ok'] for r in report['simulations'])
    scored = [r for r in report['simulations'] if r['expected'] is not None]
    assert all(r['passed'] for r in scored + report['mutations'] + report['audits'])
    for path, digest in report['artifacts'].items():
        assert sha(ROOT / path) == digest, f'Artifact changed after validation: {path}'
    OUT.mkdir(parents=True, exist_ok=True)
    for kind, feature in [('switch', 'switch'), ('detect', 'detect')]:
        source = ROOT / f'examples/ddos/target/{feature}/wasm32-unknown-unknown/release/ddos.wasm'
        shutil.copyfile(source, OUT / f'{kind}.wasm')
    for filename in ('VALIDATION.json', 'RESULTS.txt', 'EVIDENCE.json', 'BUILD-AND-CHECK.txt'):
        shutil.copyfile(VALIDATION / filename, OUT / filename)
    base = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    (OUT / 'BASE_COMMIT').write_text(base + '\n')
    toolchain = '\n'.join(subprocess.check_output([tool, '--version'], text=True).strip() for tool in ('rustc', 'cargo'))
    (OUT / 'TOOLCHAIN.txt').write_text(toolchain + '\n')
    paths = [ROOT / p for p in ('Cargo.toml', 'Cargo.lock', 'Makefile',
             'scripts/check-ddos.py', 'scripts/make-ddos-worlds.py', 'scripts/analyze-ddos.py',
             'scripts/package-ddos.py', 'scripts/stress-check.py', 'scripts/make-grid-world.py',
             'worlds/truth-like/run1.toml')]
    for folder in ('src', 'switch_program_sdk', 'switch_program_types', 'examples/ddos',
                   'worlds/ddos', 'worlds/practice'):
        paths.extend(p for p in (ROOT / folder).rglob('*')
                     if p.is_file() and 'target' not in p.parts and p.suffix in ('.rs', '.toml', '.lock', '.json', '.md'))
    paths = sorted(set(paths))
    with tarfile.open(OUT / 'SOURCE.tar.gz', 'w:gz') as archive:
        for path in paths:
            archive.add(path, arcname=str(path.relative_to(ROOT)))
    (OUT / 'SOURCE_SHA256SUMS').write_text(''.join(f'{sha(p)}  {p.relative_to(ROOT)}\n' for p in paths))
    readme = (ROOT / 'examples/ddos/README.md').read_text()
    requirements = readme[readme.index('## Evidence and requirements'):readme.index('## Capture, integrity')]
    (OUT / 'REQUIREMENTS.md').write_text('# Packaged DDoS requirements\n\n' + requirements)
    (OUT / 'README.md').write_text(f'''# DDoS candidate — prepared, not submitted

Exact tested switch/detector pair for a distributed, small-UDP burst at S2.
No new claim was made and no egg win is established.

For one exact destination, require five consecutive seconds with >=8 source IPs
each sending >=5 packets/s, no source exceeding half the traffic, mean size
<=256 bytes, and rate >=4 times its lower-quartile baseline and >=500 packets/s
above it. All post-startup bins 1–38 must be known.

- **{len(scored)}/{len(scored)} labeled simulations** at loads 1.0, 1.25, 1.5.
- **{len(report['mutations'])}/{len(report['mutations'])} actual-WASM boundary/integrity checks**.
- **{len(report['audits'])}/{len(report['audits'])} full-packet audits**.
- 4 native switch/detector tests and 2 detector-only tests passed.
- {len(report['simulations']) - len(scored)} exploratory/model outcomes remain unscored.
- Maximum valid log tested: 12,792 bytes; a full 256-pair table also passed.
- Bounded timer event with 16 worst-case drop ports: 3,732 bytes; maximum snapshot actions: 338 bytes.

The archived truth logs show the UDP burst but cannot prove its simultaneous
source distribution or concentration on one exact destination IP. A legitimate
UDP flash crowd with the same traffic shape also triggers. The rule is a local
hypothesis, not the hidden egg specification. See [requirements](REQUIREMENTS.md),
[implementation and limitations](../../../examples/ddos/README.md), and
[all worlds](../../../worlds/ddos/README.md).

`VALIDATION.json`, `RESULTS.txt`, `EVIDENCE.json`, and `BUILD-AND-CHECK.txt` preserve
the evidence. `SHA256SUMS` identifies the actual tested files.
Base commit: `{base}`. Changes were uncommitted at packaging; `SOURCE.tar.gz`
and `SOURCE_SHA256SUMS` identify the exact source snapshot. Verify these source
hashes against archive members after the live tree changes.

Reproduce from the repository root: `make check-ddos`, then
`python3 scripts/analyze-ddos.py`. Packaging uses `python3 scripts/package-ddos.py`.
Never rebuild over a submitted pair or infer a server result from local tests.
''')
    assets = sorted(p for p in OUT.iterdir() if p.is_file() and p.name != 'SHA256SUMS')
    (OUT / 'SHA256SUMS').write_text(''.join(f'{sha(p)}  {p.name}\n' for p in assets))
    print(f'Packaged {len(paths)} source files and tested WASMs in {OUT}')

if __name__ == '__main__':
    main()
