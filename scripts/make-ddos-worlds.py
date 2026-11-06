#!/usr/bin/env python3
"""Deterministic hypothesis controls, authored separately from execution results.

These labels are local interpretations, not independent-agent or hidden labels.
The generator does not import the detector. It uses only the public simulator.
"""
import json
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'worlds/ddos'
GRID = [(a, a + 1) for a in range(15) if a % 5 != 4] + [(a, a + 5) for a in range(10)]
CASES = [
    ('yes-reference', True, {}, '155 source addresses send 2,000 small UDP packets/s to one destination for 15 s.'),
    ('yes-shuffled', True, {'seed': 9917}, 'Same behavior with shuffled addresses, app order, and seed.'),
    ('yes-16-senders', True, {'hosts': 16}, 'A smaller distributed pool, with no dominant sender.'),
    ('yes-slower', True, {'rate': 800, 'hosts': 32}, 'Lower aggregate rate remains a substantial distributed burst.'),
    ('yes-phase', True, {'start': 15437, 'stop': 30437}, 'Subsecond shift of the 15-second burst.'),
    ('yes-eight-seconds', True, {'start': 22300, 'stop': 30300}, 'Shorter sustained burst with partial boundary bins.'),
    ('yes-multiple-prefixes', True, {'mode': 'prefixes'}, 'Four source populations in different /24s attack one destination.'),
    ('yes-other-destination', True, {'peer_switch': 12, 'peer_host': 93}, 'Destination identity is learned, not fixed to the observed Fastly address.'),
    ('yes-background-same-dst', True, {'baseline': 100, 'hosts': 32}, 'Low-rate normal UDP to the victim exists before and after the burst.'),
    ('yes-eight-colliding-keys', True, {'mode': 'eight_keys'}, 'Eight distributed exact pairs fit a single bucket without merging.'),
    ('yes-full-pair-table', True, {'mode': 'full_pairs'}, 'All 256 exact pair slots occupied by four distributed fan-in bursts.'),
    ('no-ordinary', False, {'rate': 0}, 'TCP clients, UDP game traffic, and bursty ordinary TCP only.'),
    ('near-single-source', False, {'hosts': 1}, 'High-rate single-source DoS does not establish a distributed flood.'),
    ('near-seven-sources', False, {'hosts': 7}, 'Below the chosen eight-active-source hypothesis boundary.'),
    ('near-dominant-plus-noise', False, {'mode': 'dominant'}, 'One source generates most traffic; eight other sources add small streams.'),
    ('near-many-destinations', False, {'mode': 'dispersed'}, 'Same aggregate volume spread over eight destinations, each at low rate.'),
    ('near-two-seconds', False, {'start': 15200, 'stop': 17200}, 'Short distributed spike.'),
    ('near-steady', False, {'start': 0, 'stop': 40000}, 'Steady distributed UDP lacks an increase over its own baseline.'),
    ('near-low-rate', False, {'rate': 200, 'hosts': 16}, 'Many senders with low total volume.'),
    ('near-tcp-demand', False, {'proto': 'tcp'}, 'Many-to-one TCP activity is outside this UDP hypothesis.'),
    ('near-rotating-destination', False, {'mode': 'rotate'}, 'High-rate destination changes each second; no target sustains a burst.'),
    ('near-sequential-sources', False, {'mode': 'sequential'}, 'Sources take turns; no simultaneous distribution within a second.'),
    ('near-other-switch', False, {'switch': 3}, 'Deliberate S2 scope control, not a universal negative for DDoS.'),
    ('explore-large-packets', None, {'size': 1000}, 'Packet-size scope is inferred from truth, not established by the hidden grader.'),
    ('explore-300-sources', None, {'mode': 'many'}, 'Large pool across two /24s challenges bounded identity storage.'),
    ('explore-legitimate-udp-flash', None, {'mode': 'legitimate'}, 'Identical observable fan-in may be legitimate; intent is unavailable.'),
    ('capacity-collision', False, {'mode': 'collision'}, 'Seventeen exact pairs in one sixteen-way bucket must invalidate, never merge.'),
    ('capacity-destinations', False, {'mode': 'destinations'}, 'Seventeen observed destinations must invalidate the capture.'),
    ('capacity-max-log', False, {'mode': 'max_log'}, 'Sixteen steady destinations for all 39 bins exercise the maximum valid log.'),
]

def make_case(name, options):
    opt = dict(seed=2813, hosts=155, rate=2000, size=64, proto='udp',
               start=15000, stop=30000, switch=2, peer_switch=7, peer_host=8, mode='normal')
    opt.update(options)
    rng = random.Random(opt['seed'])
    apps, plants, used = [], [], set()
    def app(id, switch, name, hosts, **kw):
        while True:
            block = (rng.randrange(1, 224), rng.randrange(1, 254))
            if block not in used:
                used.add(block)
                break
        row = dict(id=id, switch=switch, prefix=f'10.{block[0]}.{block[1]}.0/24',
                   name=name, hosts=hosts, **kw)
        apps.append(row)
        return row
    def flow(source, target=101, rate=None, start=None, stop=None, proto=None, size=None):
        rate = opt['rate'] if rate is None else rate
        if rate:
            plants.append(dict(kind='side_flow', app=source, to=target, rate_pps=rate,
                               size_bytes=opt['size'] if size is None else size,
                               proto=opt['proto'] if proto is None else proto,
                               start_ms=opt['start'] if start is None else start,
                               stop_ms=opt['stop'] if stop is None else stop))
    app(100, opt['switch'], 'Client population', list(range(1, opt['hosts'] + 1)),
        preset='netflix', rate_mbps=.3, size_bytes=1000, peer=101)
    app(101, opt['peer_switch'], 'Candidate destination', [opt['peer_host']])
    app(200, 2, 'Ordinary UDP game', [231, 233, 235], preset='fortnite',
        rate_mbps=.48, size_bytes=200, peer=201)
    app(201, 4, 'Game peer', [77])
    app(300, 6, 'Ordinary TCP stream', [3], preset='netflix', rate_mbps=1.2,
        size_bytes=1000, peer=301)
    app(301, 9, 'Stream peer', [7])
    app(400, 7, 'Ordinary shoppers', [5, 9, 11], preset='amazon', rate_mbps=.8,
        size_bytes=1000, peer=401, on_ms=8000, off_ms=8000)
    app(401, 12, 'Shopper peer', [11])
    mode = opt['mode']
    if mode in ('normal', 'legitimate'):
        flow(100)
    elif mode in ('prefixes', 'many'):
        groups, n = (4, 8) if mode == 'prefixes' else (2, 150)
        for i in range(groups):
            hosts = list(range(i * 16 + 1, i * 16 + n + 1)) if mode == 'prefixes' else list(range(1, n + 1))
            app(500 + i, 2, 'Separate source block', hosts)
            flow(500 + i, rate=opt['rate'] / groups)
    elif mode == 'dominant':
        app(500, 2, 'Dominant sender', [1])
        app(501, 2, 'Small independent senders', list(range(11, 19)))
        flow(500, rate=1800)
        flow(501, rate=80)
    elif mode == 'dispersed':
        for i in range(8):
            app(500 + i, 2, 'Separate distributed group', list(range(i * 16 + 1, i * 16 + 17)))
            app(600 + i, 7, 'Separate target', [i + 20])
            flow(500 + i, 600 + i, rate=250)
    elif mode == 'rotate':
        for i in range(8):
            app(600 + i, 7, 'Rotating target', [20 + i])
        # Only 16 attackers to keep the distinct-pair table within scope.
        apps[0]['hosts'] = list(range(1, 17))
        for second in range(15, 30):
            flow(100, 600 + second % 8, start=second * 1000, stop=(second + 1) * 1000)
    elif mode == 'sequential':
        for i in range(15):
            app(500 + i, 2, 'Sequential individual', [i + 1])
            flow(500 + i, start=(15 + i) * 1000, stop=(16 + i) * 1000)
    elif mode in ('collision', 'eight_keys'):
        for i in range(17 if mode == 'collision' else 8):
            app(500 + i, 2, 'Intentional same-bucket key', [1])
            flow(500 + i, rate=400)
    elif mode in ('destinations', 'max_log'):
        # The ordinary game already contributes one destination.
        for i in range(17 if mode == 'destinations' else 15):
            app(500 + i, 2, 'Separate source', [i + 1])
            app(600 + i, 7, 'Destination capacity', [8])
            flow(500 + i, 600 + i, rate=50, start=0 if mode == 'max_log' else None,
                 stop=40000 if mode == 'max_log' else None)
    elif mode == 'full_pairs':
        # Isolate the exact table-capacity experiment: no extra game UDP pairs.
        game = next(a for a in apps if a['id'] == 200)
        for key in ('preset', 'rate_mbps', 'size_bytes', 'peer'):
            game.pop(key)
        for i in range(4):
            app(500 + i, 2, 'Capacity source population', list(range(1, 65)))
            app(600 + i, 7, 'Capacity target', [8])
            flow(500 + i, 600 + i, rate=800)
    if opt.get('baseline'):
        flow(100, rate=opt['baseline'], start=0, stop=40000)
    rng.shuffle(apps)
    sections = [('[world]', dict(name='ddos-' + name, seed=opt['seed'], version=1, family='harness')),
                ('[params]', dict(link_capacity_mbps=10, link_latency_us=500, queue_capacity_bytes=40000,
                                  warmup_ms=3000, duration_ms=40000, delivery_floor_pct=0.0,
                                  packet_size_bytes=1000, control_delay_us=2000))]
    sections += [('[[switch]]', dict(id=i)) for i in range(15)]
    sections += [('[[link]]', dict(a=a, b=b)) for a, b in GRID]
    sections += [('[[app]]', row) for row in apps]
    sections += [('[workload]', dict(kind='mixed', size_bytes=1000)),
                 ('[observe]', dict(punt_events_per_s=80, punt_backlog=64, export_bytes_per_s=16000,
                                    export_burst_bytes=8000)),
                 ('[harness]', dict(keepalive_ms=100, log_cap_bytes=24576))]
    sections += [('[[plant]]', row) for row in plants]
    return '\n\n'.join(h + '\n' + '\n'.join(f'{k} = {json.dumps(v)}' for k, v in row.items())
                       for h, row in sections) + '\n', opt

def main():
    OUT.mkdir(parents=True, exist_ok=True)
    manifest = []
    for name, expected, options, rationale in CASES:
        text, opt = make_case(name, options)
        (OUT / (name + '.toml')).write_text(text)
        manifest.append(dict(name=name, file=name + '.toml', expected=expected,
                             rationale=rationale, options=opt,
                             invalid_expected=name in ('capacity-collision', 'capacity-destinations', 'explore-300-sources')))
    (OUT / 'answers.json').write_text(json.dumps(manifest, indent=2) + '\n')
    lines = ['# DDoS hypothesis controls', '',
             'Generated by `python3 scripts/make-ddos-worlds.py`. These are local labels authored',
             'by the implementing agent, not independent-agent or hidden-grader labels.',
             'Exploratory cases have no expected boolean and never count as passes.',
             'All cases use the 15-switch grid and background TCP, shoppers, and UDP games.', '',
             '| World | Expected | Reason |', '|---|---|---|']
    for row in manifest:
        expected = 'unscored' if row['expected'] is None else str(row['expected']).upper()
        lines.append(f"| [{row['name']}]({row['file']}) | {expected} | {row['rationale']} |")
    (OUT / 'README.md').write_text('\n'.join(lines) + '\n')
    print(f'Generated {len(manifest)} controls in {OUT}')

if __name__ == '__main__':
    main()
