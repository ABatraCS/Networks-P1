#!/usr/bin/env python3
"""Truth-derived profile tests and same-author simulator models; never submits a claim."""
import argparse
import ast
import csv
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
FIXTURE = ROOT / 'tests/fixtures/fortnite-run3/bins.csv'
FIXTURE_HASH = 'd73ab6a1640f7910ba56157b7345da6ca97e4285d39c41c11a0c424a01573161'
TRUTH_HASH = 'caec5e7558b5fe7f7f90d7feb14ee4aa3233a556f1a1140effcfc368b0d922f9'
UNKNOWN = 65535
BINS = 390
spec = importlib.util.spec_from_file_location('existing', ROOT / 'scripts/check-udp-catchup-100ms.py')
existing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(existing)


def fixtures():
    assert hashlib.sha256(FIXTURE.read_bytes()).hexdigest() == FIXTURE_HASH
    with FIXTURE.open() as f:
        rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]
    assert len(rows) == 200
    for i, r in enumerate(rows):
        assert (r['switch'], r['port'], r['tick'], r['flags']) == (2, 103, i, int(i == 199))
        assert r['lower'] <= r['upper']
    return rows


def cases(rows):
    result = []

    def add(name, counts, expected, rationale, *, model=True, phase_ms=0, ip='10.211.77.99'):
        assert len(counts) == BINS
        result.append(dict(name=name, counts=counts, expected=expected, rationale=rationale,
                           synthetic_extension=model, phase_ms=phase_ms, ip=ip))

    for bound in ['lower', 'upper']:
        measured = [r[bound] for r in rows]
        add(f'measured-20s-{bound}', measured + [UNKNOWN] * 190, False,
            'Only three non-startup events; unobserved tail remains unknown.', model=False)
        # Extend the entire 20 s sequence, retaining all four measured normal-bin orders.
        extended = [measured[i % 200] for i in range(BINS)]
        add(f'extended-{bound}', extended, True, 'Repeat measured 20 s bounds through 39 s.')
    base = result[1]['counts']
    for peak in range(65, 69):
        n = base.copy()
        for i in range(12, BINS, 50):
            n[i] = peak
        add(f'peak-{peak}', n, True, 'Interior integer allowed by compressed 64..69 peak.')
    for phase in [1, 5, 9, 25, 49]:
        n = [rows[(i - phase) % 200]['lower'] for i in range(BINS)]
        add(f'phase-{phase * 100}ms', n, True, 'Whole-bin phase shift of the measured sequence.')
    for phase in [25, 75]:
        add(f'subbin-phase-{phase}ms', base.copy(), True,
            'Synthetic packet schedule shifted within bins; not recovered truth timing.', phase_ms=phase)
    add('double-rate', [v * 2 for v in base], True, 'Scale all ordinary and deferred traffic together.')
    add('shuffled-address', base.copy(), True, 'No literal truth IP required.', ip='10.177.31.42')
    for count in [5, 6]:
        n = base[:count * 50] + [UNKNOWN] * (BINS - count * 50)
        add(f'covered-cycles-{count}', n, count == 6,
            'Startup is excluded: six displayed cycles supply five modeled events.')
    for kind in ['steady', 'no-catchup', 'oversized', 'smeared', 'late', 'missing-silence', 'missing-peak', 'zero-third']:
        n = base.copy()
        for start in range(0, BINS, 50):
            if start + 21 > BINS:
                continue
            if kind == 'steady':
                n[start:start + 13] = [6] * 13
            elif kind == 'no-catchup':
                n[start + 11:start + 13] = [6, 6]
            elif kind == 'oversized':
                n[start + 12] *= 3
            elif kind == 'smeared':
                total = sum(n[start + 11:start + 21])
                n[start + 11:start + 21] = [total // 10 + (i < total % 10) for i in range(10)]
            elif kind == 'late':
                n[start + 18] = n[start + 12]
                n[start + 11:start + 13] = [6, 6]
            elif kind == 'missing-silence':
                n[start:start + 11] = [UNKNOWN] * 11
            elif kind == 'missing-peak':
                n[start + 12] = UNKNOWN
            elif kind == 'zero-third':
                n[start + 13] = 0
        add(kind, n, False, {
            'steady': 'Ordinary activity has no recurring pause.',
            'no-catchup': 'Pauses discard demand instead of recovering it.',
            'oversized': 'Burst volume exceeds the deferred demand.',
            'smeared': 'Same cycle total, recovery spread over a second.',
            'late': 'A later burst cannot replace immediate recovery.',
            'missing-silence': 'Unknown observations are not zero traffic.',
            'missing-peak': 'Recovery volume is unobserved.',
            'zero-third': 'No skipping a zero inside the three-bin recovery window.',
        }[kind])
    return result


def world(case, seed):
    t = existing.t
    prefix, host = case['ip'].rsplit('.', 1)
    apps = t.app(900, 2, prefix + '.0/24', 'Truth-derived candidate', f'[{host}]')
    apps += t.app(901, 4, '10.70.11.0/24', 'Peer', '[185]')
    apps += t.app(902, 2, '10.170.1.0/24', 'Steady distractor', '[17]',
                  preset='fortnite', rate_mbps=.128, size_bytes=200, peer=901)
    text = t.base(seed, case['name'], 'Run3 hypothesis model', apps, t.LOGIN_PEER_PREFIX)
    text = text[text.index('[world]'):text.index('[[app]]')] + apps + text[text.index('[workload]'):]
    text = '# Generated by scripts/check-fortnite-run3.py; modeled timing, not a truth replay.\n' + text
    text += t.BACKGROUND
    for tick, count in enumerate(case['counts']):
        if count:
            # Uniform 80 ms scheduling inside each nominal bin is an explicit model.
            # The 10 ms margin clears logger config delay at phase zero.
            start = tick * 100 + 10 + case['phase_ms']
            # side_flow sends at start. Keep stop halfway between sends, so
            # nanosecond period rounding cannot add a boundary packet.
            text += t.flow(900, 901, (count - 0.5) * 12.5, 200, 'udp', start, start + 80)
    return text


def command(args):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True)
    if p.returncode or 'program failed:' in p.stdout + p.stderr:
        raise RuntimeError(f'{args}\n{p.stdout}\n{p.stderr}')
    return p.stdout + p.stderr


def detect(path):
    result = command([existing.SIM, 'detect', existing.DE, path]).strip()
    assert result in ('true', 'false'), result
    return result == 'true'


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--generate-only', action='store_true')
    ap.add_argument('--loads', nargs='+', type=float, default=[1, 1.5])
    ap.add_argument('--out', type=Path, default=ROOT / 'runs/fortnite-run3-tests')
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    rows = fixtures()
    generated = cases(rows)
    manifest = dict(fixture_sha256=FIXTURE_HASH, truth_sha256=TRUTH_HASH,
                    scope='Port-aggregate truth converted to a single-source hypothesis model.',
                    authorship='Same-author controls, not independently labeled worlds.', cases=generated)
    for i, c in enumerate(generated):
        # Unknown is telemetry state; never turn it into physical zero traffic.
        c['world'] = None
        if c['synthetic_extension'] and UNKNOWN not in c['counts']:
            c['world'] = f"{c['name']}.toml"
            c['seed'] = 9300 + i
            (out / c['world']).write_text(world(c, c['seed']))
        ip = int.from_bytes(bytes(map(int, c['ip'].split('.'))), 'big')
        (out / f"{c['name']}.team").write_bytes(struct.pack('<3BHI390H', 197, 3, 1, 390, ip, *c['counts']))
    (out / 'MANIFEST.json').write_text(json.dumps(manifest, indent=2) + '\n')
    if args.generate_only:
        print(f'Generated {len(generated)} profiles and {sum(c["world"] is not None for c in generated)} worlds in {out}')
        return
    results = dict(profiles=[], simulations=[], hashes={
        str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in [existing.SIM, existing.SW, existing.DE, existing.AUDIT]})
    for c in generated:
        actual = detect(out / f"{c['name']}.team")
        results['profiles'].append(dict(case=c['name'], expected=c['expected'], actual=actual,
                                        ok=actual == c['expected']))
        if c['world'] is None:
            continue
        for load in args.loads:
            stem = f"{c['name']}-{load:g}"
            log = out / f'{stem}.team'
            with tempfile.TemporaryDirectory(prefix='fortnite-run3-') as tmp:
                trace = Path(tmp) / 'trace.simlog'
                output = command([existing.SIM, 'run-world', out / c['world'], '--load-scale', load,
                                  '--program', existing.SW, '--team-log', log, '--log', trace])
                (out / f'{stem}.txt').write_text(output)
                audit = command([existing.AUDIT, trace, c['ip']])
            (out / f'{stem}-audit.txt').write_text(audit)
            raw = ast.literal_eval(re.search(r'Target .*: Some\((\[.*\])\)', audit)[1])
            # At nominal phase/load the full trace must reproduce every intended bin,
            # including negative worlds where the candidate writes no profile.
            input_ok = raw == c['counts'] if load == 1 and c['phase_ms'] == 0 else True
            actual = detect(log)
            item = dict(case=stem, expected=c['expected'], actual=actual,
                        ingress_equals_fixture=input_ok if load == 1 and c['phase_ms'] == 0 else None,
                        raw_ingress=raw, log_bytes=log.stat().st_size,
                        ok=actual == c['expected'] and input_ok, audit_passed=True)
            results['simulations'].append(item)
            print(f'{stem}: {"PASS" if item["ok"] else "FAIL"}', flush=True)
    (out / 'RESULTS.json').write_text(json.dumps(results, indent=2) + '\n')
    for kind in ['profiles', 'simulations']:
        print(f'{sum(r["ok"] for r in results[kind])}/{len(results[kind])} {kind} passed')
    assert all(r['ok'] for kind in ['profiles', 'simulations'] for r in results[kind]), 'See RESULTS.json'


if __name__ == '__main__':
    main()
