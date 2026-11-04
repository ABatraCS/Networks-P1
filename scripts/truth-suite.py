#!/usr/bin/env python3
"""Generate controlled truth-like variants; optionally run and audit selected cases."""
import argparse
import hashlib
import importlib.util
import json
import random
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def sections(text):
    return re.split(r'(?=^\[\[)', text, flags=re.M)


def change(text, heading, match, transform):
    found = 0
    result = []
    for block in sections(text):
        if block.startswith('[[' + heading + ']]') and match(block):
            block = transform(block)
            found += 1
        result.append(block)
    if not found:
        raise ValueError('No matching ' + heading)
    return ''.join(result)


def field(block, key, value):
    pattern = rf'^{key} = .*'
    if re.search(pattern, block, re.M):
        return re.sub(pattern, f'{key} = {value}', block, flags=re.M)
    return block.rstrip() + f'\n{key} = {value}\n\n'


def variants(base):
    cases = {'baseline': (base, 'Observed-pattern approximation; inferred owners and mechanisms remain guesses.')}
    login = lambda b: 'kind = "side_flow"' in b and '\napp = 134\n' in b
    for name, stop in [('login-continues', 40000), ('login-early', 10000), ('login-late', 39500)]:
        cases[name] = (change(base, 'plant', login, lambda b: field(b, 'stop_ms', stop)),
                       f'S8 unnumbered TCP stops at {stop} ms.')
    resume = '\n[[plant]]\nkind = "side_flow"\napp = 134\nto = 119\nrate_pps = 25\nsize_bytes = 100\nstart_ms = 20000\nproto = "tcp"\n'
    cases['login-short-pause'] = (base + resume, 'S8 stops at 18 s and resumes at 20 s.')
    cases['login-other-sender'] = (change(base, 'plant', login, lambda b: field(field(b, 'app', 119), 'to', 134)),
                                    'The stopping side flow originates at S7 instead of S8.')
    cam = lambda b: 'a = 6\nb = 7\n' in b and 'kind = "link_capacity"' in b
    queue = lambda b: 'switch = 6\ntoward = 7\n' in b
    healthy = change(change(base, 'plant', cam, lambda b: ''), 'harness.queue', queue, lambda b: '')
    cases['cam-normal-link'] = (healthy, 'Remove inferred 2 Mbps cap and shallow queue on 6-7.')
    cases['cam-deep-queue'] = (change(base, 'harness.queue', queue, lambda b: field(b, 'packets', 40)),
                              'Keep 2 Mbps bottleneck, increase queue to 40 packets.')
    cases['cam-shallow-only'] = (change(base, 'plant', cam, lambda b: ''), 'Shallow queue at nominal 10 Mbps.')
    cases['cam-wire-loss'] = (healthy + '\n[[plant]]\nkind = "wire_loss"\na = 6\nb = 7\nloss_pct = 65.0\n',
                             'Alternative hypothesis: link-wide random loss, affecting both cameras.')
    cases['cam-bursty'] = (change(healthy, 'app', lambda b: '\nid = 132\n' in b,
                                  lambda b: field(field(field(field(b, 'preset', '"amazon"'),
                                  'rate_mbps', 9.84), 'on_ms', 100), 'off_ms', 900)),
                           'Cam-B: same nominal mean, 100 ms bursts at ten times the rate.')
    flood = lambda b: '\nid = 110\n' in b
    for name, rate, start, on in [('flood-off', 0.000001, 15000, 15000),
                                 ('flood-weak', 0.512, 15000, 15000),
                                 ('flood-short', 1.024, 15000, 2000),
                                 ('flood-late', 1.024, 39000, 1000)]:
        cases[name] = (change(base, 'app', flood, lambda b: field(field(field(b,
                           'rate_mbps', rate), 'start_ms', start), 'on_ms', on)),
                        'UDP flood timing/rate variant; ownership remains hypothetical.')
    # Remove the preset entirely for a genuinely absent flood, not a tiny residual stream.
    cases['flood-off'] = (change(base, 'app', flood,
                                 lambda b: re.sub(r'^(preset|proto|rate_mbps|size_bytes|on_ms|off_ms|start_ms|peer) = .*\n', '', b, flags=re.M)),
                          'Flood source remains attached but sends no preset traffic.')
    cases['report-pressure'] = (base.replace('export_bytes_per_s = 16000', 'export_bytes_per_s = 4000')
                                .replace('export_burst_bytes = 8000', 'export_burst_bytes = 2000')
                                .replace('[harness]\n', '[harness]\nreport_queue_packets = 2\n'),
                                'Constrained reporting bandwidth and two-packet report queues.')
    cases['claim-cap'] = (base.replace('log_cap_bytes = 65536', 'log_cap_bytes = 24576'), 'Same instrumentation under claim cap.')
    for seed in (2, 3):
        rng = random.Random(seed)
        prefixes = sorted(set(re.findall(r'prefix = "(10\.\d+\.\d+)\.', base)))
        shuffled = list(prefixes)
        rng.shuffle(shuffled)
        mapping = dict(zip(prefixes, shuffled))
        text = re.sub(r'prefix = "(10\.\d+\.\d+)\.', lambda m: 'prefix = "' + mapping[m[1]] + '.', base)
        cases[f'addresses-{seed}'] = (text.replace('seed = 1\n', f'seed = {seed}\n'),
                                      'Seeded /24-group address permutation preserving split subnet relationships.')
    # Ablate each physical plant family while retaining all background customers.
    for kind in ('fail', 'link_delay', 'link_capacity'):
        cases['without-' + kind] = (change(base, 'plant', lambda b: f'kind = "{kind}"' in b, lambda b: ''),
                                    f'Remove all {kind} plants; retain other phenomena.')
    return cases


def decoder():
    spec = importlib.util.spec_from_file_location('stress', ROOT / 'scripts/stress-check.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def audit(team, dump, world):
    """Compare host-ingress bytes by switch/second, including unnumbered traffic."""
    dec = decoder()
    raw = team.read_bytes()
    records, used, by_kind = dec.decode(raw)
    observed, present = Counter(), set()
    for tag, head, cells in dec.filled(records):
        if tag not in dec.TRAFFIC:
            continue
        switch, sec = head[:2]
        present.add((switch, sec))
        for _, cls, _, size in cells:
            if cls != 4 and not cls & 0x40:
                observed[switch, sec] += size
    actual = Counter()
    with dump.open() as source:
        for line in source:
            m = re.match(r'(\d+) ns  HOST S(\d+) p\d+ .* bytes=(\d+) seq=', line)
            if m:
                actual[int(m[2]), int(m[1]) // 1_000_000_000] += int(m[3])
    if not actual:
        raise ValueError('No HOST ground truth found; rebuild simlog_dump with --host-traffic support')
    switches = [int(x) for x in re.findall(r'\[\[switch\]\]\nid = (\d+)', world)]
    duration = int(re.search(r'duration_ms = (\d+)', world)[1]) // 1000
    missing = {str(s): [t for t in range(duration) if (s, t) not in present] for s in switches}
    keys = set(actual) | set(observed)
    covered = [k for k in keys if k in present]
    return {'decoded_bytes': used, 'log_bytes': len(raw), 'bytes_by_kind': dict(by_kind),
            'missing_switch_seconds': {s: ts for s, ts in missing.items() if ts},
            'host_ingress_truth_bytes': sum(actual.values()),
            'host_ingress_logged_bytes': sum(observed.values()),
            'absolute_byte_error_on_reported_windows': sum(abs(actual[k] - observed[k]) for k in covered),
            'truth_bytes_in_missing_windows': sum(v for k, v in actual.items() if k not in present),
            'largest_window_errors': [{'switch': s, 'second': t, 'truth': actual[s,t],
                                      'logged': observed[s,t], 'report_present': (s,t) in present}
                                     for s,t in sorted(keys, key=lambda k: abs(actual[k]-observed[k]), reverse=True)[:15]]}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--output', type=Path, default=ROOT / 'runs/truth-suite')
    ap.add_argument('--run', nargs='+', default=[], help='Case names or all; omission generates only')
    ap.add_argument('--program', type=Path, default=ROOT / 'examples/our_logger/target/wasm32-unknown-unknown/release/our_logger.wasm')
    ap.add_argument('--load', type=float, default=1.0)
    ap.add_argument('--timeout', type=int, default=180)
    args = ap.parse_args()
    cases = variants((ROOT / 'worlds/truth-like/run1.toml').read_text())
    selected = list(cases) if args.run == ['all'] else args.run
    if set(selected) - cases.keys():
        ap.error('Unknown cases: ' + ', '.join(set(selected) - cases.keys()))
    args.output.mkdir(parents=True, exist_ok=True)
    if selected:
        # Freeze the executable so rebuilding the logger during a suite cannot
        # silently mix implementations across cases.
        program = args.program.read_bytes()
        args.program = args.output / (hashlib.sha256(program).hexdigest() + '.wasm')
        args.program.write_bytes(program)
    for name, (world, _) in cases.items():
        (args.output / (name + '.toml')).write_text(world)
    (args.output / 'manifest.json').write_text(json.dumps({n: d for n, (_, d) in cases.items()}, indent=2) + '\n')
    print(f'Generated {len(cases)} worlds in {args.output}', flush=True)
    failed = False
    for name in selected:
        stem = args.output / f'{name}-load{args.load}'
        world = args.output / (name + '.toml')
        team, trace, dump = (Path(str(stem) + ext) for ext in ('.team', '.simlog', '.dump'))
        with Path(str(stem) + '.out').open('w') as out:
            subprocess.run([str(ROOT / 'target/release/competitive_net_sim'), 'run-world', str(world),
                            '--program', str(args.program.resolve()), '--load-scale', str(args.load),
                            '--team-log', str(team), '--log', str(trace)], stdout=out, stderr=subprocess.STDOUT,
                           check=True, timeout=args.timeout)
        with dump.open('w') as out:
            subprocess.run([str(ROOT / 'target/release/simlog_dump'), str(trace), '--host-traffic'],
                           stdout=out, check=True, timeout=args.timeout)
        report = audit(team, dump, cases[name][0])
        cap = int(re.search(r'log_cap_bytes = (\d+)', cases[name][0])[1])
        with Path(str(stem) + '.checks.txt').open('w') as out:
            result = subprocess.run([sys.executable, str(ROOT / 'scripts/stress-check.py'), '--team', str(team),
                                     '--dump', str(dump), '--out', str(stem) + '.out', '--run-ms', '40000',
                                     '--cap', str(cap)], stdout=out, stderr=subprocess.STDOUT, timeout=args.timeout)
        report['stress_check_exit'] = result.returncode
        report['load'] = args.load
        report['program_sha256'] = hashlib.sha256(args.program.read_bytes()).hexdigest()
        report['world_sha256'] = hashlib.sha256(world.read_bytes()).hexdigest()
        Path(str(stem) + '.audit.json').write_text(json.dumps(report, indent=2) + '\n')
        print(f'{name}: {report["log_bytes"]} B; missing windows '
              f'{sum(map(len, report["missing_switch_seconds"].values()))}; '
              f'covered-window absolute byte error {report["absolute_byte_error_on_reported_windows"]}; '
              f'stress exit {result.returncode}', flush=True)
        failed |= (result.returncode != 0 or report['decoded_bytes'] != report['log_bytes']
                   or bool(report['missing_switch_seconds'])
                   or report['absolute_byte_error_on_reported_windows'] != 0)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
