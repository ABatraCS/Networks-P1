#!/usr/bin/env python3
"""Validate real DDoS WASMs; retain mismatches and unscored outcomes explicitly."""
import concurrent.futures
import hashlib
import json
import struct
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'runs/ddos-validation'
SIM = ROOT / 'target/release/competitive_net_sim'
BASE = ROOT / 'examples/ddos/target'
SW = BASE / 'switch/wasm32-unknown-unknown/release/ddos.wasm'
DE = BASE / 'detect/wasm32-unknown-unknown/release/ddos.wasm'
MAX_LOG = 39 * (8 + 16 * 20)

def invoke(args, timeout=90):
    p = subprocess.run([str(x) for x in args], capture_output=True, text=True, timeout=timeout)
    return p, p.stdout + p.stderr

def detect(data, name):
    path = OUT / f'{name}.team'
    path.write_bytes(data)
    p, output = invoke([SIM, 'detect', DE, path])
    assert p.returncode == 0 and p.stdout.strip() in ('true', 'false'), output
    return p.stdout.strip() == 'true'

def snapshots(data):
    at, rows, invalid = 0, [], False
    while at < len(data):
        h = struct.unpack_from('<8B', data, at)
        assert h[:2] == (0xd6, 1) and h[2] in (1, 2) and h[4] <= 16, h
        end = at + 8 + 20 * h[4]
        assert end <= len(data)
        invalid |= h[2] == 2
        rows.append(data[at:end])
        at = end
    return rows, invalid

def run(job):
    row, path, load, scope = job
    name = f'{scope}-{row["name"]}-{load}'
    log = OUT / f'{name}.team'
    p, output = invoke([SIM, 'run-world', path, '--load-scale', load,
                        '--program', SW, '--team-log', log])
    (OUT / f'{name}.txt').write_text(output)
    health = p.returncode == 0 and 'program failed:' not in output
    if not health:
        return dict(name=name, expected=row['expected'], execution_ok=False, output=output[-2000:], passed=False)
    data = log.read_bytes()
    records, invalid = snapshots(data)
    actual = detect(data, name)
    valid = len(data) <= MAX_LOG and invalid == row.get('invalid_expected', False)
    if not invalid:
        valid &= len(records) == 39 and {r[3] for r in records} == set(range(39))
    result = dict(name=name, scope=scope, load=load, expected=row['expected'], actual=actual,
                  execution_ok=True, capture_ok=valid, invalid=invalid, log_bytes=len(data),
                  passed=(actual == row['expected'] and valid) if row['expected'] is not None else None)
    print(json.dumps(result), flush=True)
    return result

def synthetic(burst=range(15, 30), p=1000, sources=16, largest=63, size=64, baseline=0):
    records = []
    for second in range(39):
        n = p if second in burst else baseline
        body = struct.pack('<5I', 0x0a010203, n, n * size,
                           sources if second in burst else 0,
                           largest if second in burst else n)
        records.append(bytes([0xd6, 1, 1, second, 1, 0, 0, 0]) + body)
    return records

def mutations():
    r = synthetic()
    good = b''.join(r)
    conflict = bytearray(r[20]); conflict[12] ^= 1
    wrong_version = bytearray(good); wrong_version[1] = 2
    invalid = bytes([0xd6, 1, 2, 0, 0, 0, 0, 0])
    cases = [('reference', good, True), ('empty', b'', False), ('truncated', good[:-1], False),
             ('duplicate', good + good, True), ('reordered', b''.join(reversed(r)), True),
             ('conflict', good + conflict, False), ('invalid', good + invalid, False),
             ('wrong-version', wrong_version, False), ('trailing-garbage', good + b'\x00', False)]
    for sec in (0, 1, 20, 38):
        cases.append((f'missing-{sec}', b''.join(x for i, x in enumerate(r) if i != sec), sec == 0))
    for n, want in ((7, False), (8, True)):
        cases.append((f'sources-{n}', b''.join(synthetic(sources=n, largest=143)), want))
    for n, want in ((499, False), (500, True)):
        cases.append((f'rate-{n}', b''.join(synthetic(p=n, largest=63, sources=8)), want))
    for n, want in ((500, True), (501, False)):
        cases.append((f'dominance-{n}', b''.join(synthetic(largest=n)), want))
    for n, want in ((256, True), (257, False)):
        cases.append((f'size-{n}', b''.join(synthetic(size=n)), want))
    for n, want in ((4, False), (5, True)):
        cases.append((f'duration-{n}', b''.join(synthetic(burst=range(15, 15+n))), want))
    for start in (1, 34):
        cases.append((f'window-{start}', b''.join(synthetic(burst=range(start, start+5))), True))
    # At baseline 200, ratio 4 binds; at baseline 100, excess 500 binds.
    for base, packets, want in ((200, 799, False), (200, 800, True), (100, 599, False), (100, 600, True)):
        cases.append((f'baseline-{base}-{packets}', b''.join(synthetic(p=packets, baseline=base)), want))
    for name, indices in [('split', set(range(15, 19)) | set(range(20, 24))), ('steady', set(range(39)))]:
        cases.append((name, b''.join(synthetic(burst=indices)), False))
    duplicate_dst = bytearray(r[20][:8]); duplicate_dst[4] = 2
    cases.append(('duplicate-destination', good + duplicate_dst + r[20][8:] * 2, False))
    reserved = bytearray(good); reserved[5] = 1
    cases.append(('reserved', reserved, False))
    impossible = bytearray(good); struct.pack_into('<I', impossible, 20, 512)
    cases.append(('impossible-stats', impossible, False))
    rows = []
    for name, data, want in cases:
        got = detect(data, 'mutation-' + name)
        rows.append(dict(name=name, expected=want, actual=got, passed=want == got))
    return rows

def audit(name):
    with tempfile.TemporaryDirectory(prefix='ddos-audit-') as tmp:
        trace, log = Path(tmp) / 'trace.simlog', Path(tmp) / 'team.log'
        p, output = invoke([SIM, 'run-world', ROOT / f'worlds/ddos/{name}.toml',
                            '--load-scale', 1.25, '--program', SW, '--team-log', log, '--log', trace])
        assert p.returncode == 0 and 'program failed:' not in output, output
        p, output = invoke([BASE / 'release/audit', trace])
        return dict(name=name, passed=p.returncode == 0, output=output)

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(['python3', str(ROOT / 'scripts/make-ddos-worlds.py')], check=True)
    manifest = json.loads((ROOT / 'worlds/ddos/answers.json').read_text())
    jobs = [(r, ROOT / 'worlds/ddos' / r['file'], load, 'controls')
            for r in manifest for load in (1, 1.25, 1.5)]
    for letter in 'abc':
        path = OUT / f'practice-{letter}.toml'
        p, output = invoke(['python3', ROOT / 'scripts/make-grid-world.py',
                            ROOT / f'worlds/practice/truth/run-{letter}.toml', path])
        assert p.returncode == 0, output
        jobs.extend((dict(name='practice-' + letter, expected=False), path, load, 'practice')
                    for load in (1, 1.25, 1.5))
    # An older guessed broad model is included as an explicitly unscored challenge.
    jobs.extend((dict(name='older-reconstruction', expected=None), ROOT / 'worlds/truth-like/run1.toml', load, 'model')
                for load in (1, 1.25, 1.5))
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        simulations = list(pool.map(run, jobs))
    boundary = mutations()
    audits = [audit(n) for n in ('yes-reference', 'yes-phase', 'no-ordinary',
                                'near-single-source', 'near-dominant-plus-noise', 'near-many-destinations')]
    report = dict(artifacts={str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in (SW, DE)},
                  simulations=simulations, mutations=boundary, audits=audits)
    (OUT / 'VALIDATION.json').write_text(json.dumps(report, indent=2) + '\n')
    scored = [r for r in simulations if r.get('expected') is not None]
    failures = [r for r in scored + boundary + audits if not r.get('passed')]
    health_failures = [r for r in simulations if not r.get('execution_ok') or not r.get('capture_ok', False)]
    lines = [f'Labeled simulations: {sum(bool(r.get("passed")) for r in scored)}/{len(scored)}',
             f'Unscored simulations: {len(simulations) - len(scored)}',
             f'WASM boundary/integrity: {sum(r["passed"] for r in boundary)}/{len(boundary)}',
             f'Full-trace audits: {sum(r["passed"] for r in audits)}/{len(audits)}',
             f'Execution/capture mismatches including unscored: {len(health_failures)}',
             f'Maximum observed log: {max(r.get("log_bytes", 0) for r in simulations)} bytes',
             'Failures: ' + ', '.join(r['name'] for r in failures),
             'Execution/capture mismatches: ' + ', '.join(r['name'] for r in health_failures)]
    (OUT / 'RESULTS.txt').write_text('\n'.join(lines) + '\n')
    print('\n'.join(lines), flush=True)
    raise SystemExit(bool(failures or health_failures))

if __name__ == '__main__':
    main()
