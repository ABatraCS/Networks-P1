#!/usr/bin/env python3
"""Generate independent Amazon constant-host worlds; optional simulator validation.

Uses only the assignment handout, raw truth run2, and public simulator semantics.
No detector is imported or invoked. See worlds/amazon-bot/README.md.
"""
from __future__ import annotations
import argparse
import json
from pathlib import Path
import random
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / 'worlds' / 'amazon-bot'
GRID = [(a, a + 1) for a in range(15) if a % 5 != 4] + [(a, a + 5) for a in range(10)]
# Expectations are logical hypotheses, not thresholds obtained from an implementation.
CASES = [
    ('yes-reference', 'yes', 'steady', 711, 'A 200-byte TCP host in the shoppers /24 sends continuously at 47 packets/s.'),
    ('yes-shuffled', 'yes', 'steady', 829, 'Same behavior with independently shuffled IPs, app order, switches, and seed.'),
    ('yes-slower', 'yes', 'slow', 937, 'Continuous Amazon host at 30 packets/s; shoppers still have repeated quiet periods.'),
    ('yes-faster', 'yes', 'fast', 1049, 'Continuous Amazon host at 70 packets/s; no exact truth-run rate assumption.'),
    ('yes-shifted-shoppers', 'yes', 'shifted', 1163, 'Shopper bursts are offset by 3 seconds; the small host continues through every shopper gap.'),
    ('yes-second-amazon', 'yes', 'second', 1277, 'The steady host belongs to the second of two Amazon /24s, not the first.'),
    ('yes-two-bots', 'yes', 'two', 1381, 'Both Amazon /24s contain a continuously sending 200-byte TCP host.'),
    ('no-ordinary-only', 'no', 'absent', 1493, 'Only ordinary bursty Amazon traffic; steady Netflix, UDP games, and unrelated small TCP remain.'),
    ('no-receive-only-host', 'no', 'receive_only', 1607, 'A small-prefix host exists inside Amazon but is only a receiver, never a data sender.'),
    ('no-extra-large-shoppers', 'no', 'more_shoppers', 1721, 'More ordinary 1000-byte shoppers join Amazon with the same on/off schedule.'),
    ('near-small-bursty', 'near-miss', 'bursty', 1831, 'The small TCP host follows 8-second on/off cycles; it is not continuous.'),
    ('near-small-anti-phase', 'near-miss', 'anti', 1949, 'The small host sends only while ordinary shoppers are quiet, then stops during their bursts.'),
    ('near-wrong-prefix-same-switch', 'near-miss', 'wrong', 2063, 'A continuous small TCP host shares the Amazon source switch but belongs to a different /24.'),
    ('near-two-alternating-hosts', 'near-miss', 'alternating', 2179, 'Two small hosts alternate 8-second bursts; their combined traffic is constant but neither host is.'),
    ('near-staggered-ordinary-population', 'near-miss', 'staggered', 2239, 'Four multi-host ordinary shopper populations alternate 8-second bursts at offsets 0, 4, 8, and 12 seconds; aggregate traffic never stops, but every individual host has repeated gaps.'),
    ('near-small-long-pause', 'near-miss', 'pause', 2293, 'The small host has a deliberate 12-second pause in the middle of the run.'),
    ('explore-udp', 'ambiguous', 'udp', 2411, 'Continuous Amazon host uses UDP: truth evidence is TCP, but the supplied hypothesis does not specify protocol.'),
    ('explore-large-packets', 'ambiguous', 'large', 2521, 'Continuous Amazon host sends 1000-byte TCP: unclear whether the egg requires the observed small-packet fingerprint.'),
    ('explore-late-start', 'ambiguous', 'late', 2633, 'The small host starts at 15 seconds then stays constant: required duration is unpublished.'),
    ('explore-same-shopper-host', 'ambiguous', 'same_host', 2749, 'A normal shopper host also emits constant small TCP through a side_flow plant; no distinct bot address.'),
    ('explore-subsecond-gaps', 'ambiguous', 'microgaps', 2857, 'Small host alternates 900 ms on / 100 ms off: continuity tolerance is unspecified.'),
    ('explore-entire-amazon-steady', 'ambiguous', 'all_steady', 2971, 'Every ordinary Amazon shopper sends continuously; no distinct small host or burst fingerprint remains.'),
]


def toml_value(v):
    return json.dumps(v)


def make_case(name, category, mode, seed, rationale, colocate=False):
    rng = random.Random(seed)
    used = set()
    def subnet():
        while True:
            x = (rng.randrange(1, 224), rng.randrange(1, 254))
            if x not in used:
                used.add(x)
                return f'10.{x[0]}.{x[1]}'
    groups = [subnet() for _ in range(14)]
    switches = rng.sample(range(15), 15)
    apps, plants = [], []
    def app(id, switch, prefix, name, **kw):
        apps.append(dict(id=id, switch=switch, prefix=prefix, name=name, **kw))
    def pair(id, group, sw, peer_sw, title, preset, rate, size=1000, **kw):
        app(id, sw, f'{group}.0/24', title, preset=preset, rate_mbps=rate,
            size_bytes=size, peer=id+1, **kw)
        app(id+1, peer_sw, f'{subnet()}.0/24', title+' peer')
    shopper_rate = round(rng.uniform(.85, 1.45), 3)
    for idx in range(2):
        app(100+idx*10, switches[idx], f'{groups[idx]}.0/26', f'Amazon shoppers group {idx+1}',
            preset='amazon', rate_mbps=shopper_rate*(1 if idx==0 else .8),
            size_bytes=1000, hosts=[1,7,13,21], peer=101+idx*10,
            on_ms=8000, off_ms=0 if mode=='all_steady' else 8000,
            start_ms=3000 if mode=='shifted' else idx*4000)
        app(101+idx*10, switches[idx+7], f'{subnet()}.0/24', f'Amazon shoppers group {idx+1} peer')
    # A substantial mixture remains in every case, including counterexamples.
    pair(200, groups[2], switches[2], switches[9], 'Netflix', 'netflix', 1.9, law='aimd')
    pair(210, groups[3], switches[3], switches[10], 'Fortnite A', 'fortnite', .16, 200, hosts=[1,9,17])
    apps[-1].update(preset='fortnite', rate_mbps=.16, size_bytes=200, peer=210)
    pair(220, groups[4], switches[4], switches[11], 'Jane Street', 'jane_street', .08, 160, hosts=[2,5,11])
    pair(230, groups[5], switches[5], switches[12], 'Ordinary burst transfer', 'amazon', .7,
         on_ms=5000, off_ms=11000, start_ms=1700, hosts=[1,3])
    pair(240, groups[6], switches[6], switches[13], 'Unrelated steady small TCP', 'netflix', .08, 200)
    pair(250, groups[7], switches[8], switches[14], 'Ping', 'ping', .0064, 80)
    bot_specs=[]
    def bot(id=300, idx=0, offset=None, **extra):
        if offset is None: offset=rng.choice([192,200,208,216,224,232,240,248])
        prefix=f'{groups[idx]}.{offset}/30'
        if mode=='wrong': prefix=f'{groups[8]}.{offset}/30'
        kw=dict(preset='netflix', rate_mbps=.0752, size_bytes=200, peer=id+1)
        kw.update(extra)
        app(id,switches[idx],prefix,'Candidate small sender',**kw)
        app(id+1,switches[(idx+10)%15],f'{subnet()}.0/24','Candidate peer')
        bot_specs.append({'app':id,'prefix':prefix,'source_ip':prefix.split('/')[0].rsplit('.',1)[0]+'.'+str(offset+1),
                          'switch':switches[idx],**kw})
    if mode in ('steady','slow','fast','shifted','second','two','wrong','udp','large','pause','bursty','anti','late','microgaps'):
        kw={}
        if mode=='slow':kw['rate_mbps']=.048
        if mode=='fast':kw['rate_mbps']=.112
        if mode=='udp':kw['proto']='udp'
        if mode=='large':kw['size_bytes']=1000
        if mode in ('bursty','anti','late','microgaps'):
            kw.update(preset='amazon',on_ms=8000,off_ms=8000,start_ms=8000 if mode=='anti' else 0)
        if mode=='late':kw.update(on_ms=40000,off_ms=0,start_ms=15000)
        if mode=='microgaps':kw.update(on_ms=900,off_ms=100)
        bot(idx=1 if mode=='second' else 0,**kw)
        if mode=='two':bot(id=310,idx=1)
        if mode=='pause':plants.append(dict(kind='pause',app=300,at_ms=13000,for_ms=12000))
    elif mode=='alternating':
        bot(offset=192,preset='amazon',on_ms=8000,off_ms=8000,start_ms=0)
        bot(id=310,offset=200,preset='amazon',on_ms=8000,off_ms=8000,start_ms=8000)
    elif mode=='receive_only':
        app(300,switches[0],f'{groups[0]}.192/30','Receive-only Amazon host')
        pair(310,groups[9],switches[3],switches[5],'Remote sender to Amazon receiver','netflix',.06,200)
        apps[-2]['peer']=300
    elif mode=='more_shoppers':
        bot(size_bytes=1000,preset='amazon',on_ms=8000,off_ms=8000,start_ms=0)
    elif mode=='staggered':
        for n,offset in enumerate([64,128,192],1):
            app(320+n,switches[0],f'{groups[0]}.{offset}/26','Staggered ordinary shoppers',
                preset='amazon',rate_mbps=shopper_rate,size_bytes=1000,hosts=[1,7,13,21],
                peer=101,on_ms=8000,off_ms=8000,start_ms=n*4000)
    elif mode=='same_host':
        plants.append(dict(kind='side_flow',app=100,rate_pps=47,size_bytes=200,proto='tcp'))
    if colocate:
        candidate_ids={c['app'] for c in bot_specs}
        amazon_roots=set(groups[:2])
        for row in apps:
            if row['prefix'].rsplit('.',1)[0] in amazon_roots or row['id'] in candidate_ids:
                row['switch']=7
        for candidate in bot_specs:
            candidate['switch']=7
    rng.shuffle(apps)
    sections=[('# Generated by scripts/make-amazon-worlds.py; see README.md.\n[world]',
               dict(name='amazon-bot-'+('s7-' if colocate else '')+name,seed=seed,version=1,family='harness')),
              ('[params]',dict(link_capacity_mbps=10,link_latency_us=500,queue_capacity_bytes=40000,
                               warmup_ms=3000,duration_ms=40000,delivery_floor_pct=0.0,packet_size_bytes=1000,control_delay_us=2000))]
    sections += [('[[switch]]',dict(id=i)) for i in range(15)]
    sections += [('[[link]]',dict(a=a,b=b)) for a,b in GRID]
    sections += [('[[app]]',a) for a in apps]
    sections += [('[workload]',dict(kind='mixed',size_bytes=1000)),
                 ('[observe]',dict(punt_events_per_s=80,punt_backlog=64,export_bytes_per_s=16000,export_burst_bytes=8000)),
                 ('[harness]',dict(keepalive_ms=100,log_cap_bytes=24576))]
    sections += [('[[plant]]',p) for p in plants]
    content='\n\n'.join(head+'\n'+'\n'.join(f'{k} = {toml_value(v)}' for k,v in values.items()) for head,values in sections)+'\n'
    info=dict(name=name,file=name+'.toml',expected=None if category=='ambiguous' else category=='yes',
              rationale=rationale,category=category,seed=seed,
              amazon_groups=[dict(prefix=g+'.0/24',switch=7 if colocate else switches[i],shopper_prefix=g+'.0/26',rate_mbps=shopper_rate*(1 if i==0 else .8),start_ms=3000 if mode=='shifted' else i*4000) for i,g in enumerate(groups[:2])],
              candidates=bot_specs,plants=plants)
    info['scope']='fixed-s7' if colocate else 'randomized-placement'
    return content,info


README='''# Amazon bot: independent constant-host worlds

These local worlds were designed from the assignment handout, the supplied requirement
“Amazon bot: constant traffic”, raw truth logs/customers, and public simulator source.
No detector implementation, prior Amazon analysis, existing claim suite, or detector
threshold was consulted. They are hypothesis tests, not recovered hidden server worlds.

## Evidence and behavioral interpretation

Raw `runs/submit/run2/team.log` decodes completely (50,490 / 50,490 bytes), using
`scripts/stress-check.py` only for record decoding and held-counter reconstruction.
The customers file maps `10.29.156.0/24` to Amazon shoppers and the nested
`10.29.156.200/32` to Amazon Prime member. Both originate at switch 7.
The ordinary shoppers send 1000-byte TCP packets, about 159 per second, in the
intervals 0–8, 16–24, and 32–40 seconds. The Prime member sends 200-byte TCP
packets in every recorded second 0–38: 46 in second 0 and 47 in each later
second. Another Amazon range, `10.34.207.0/24`, sends 1000-byte bursts offset
by 4 seconds, about 120 packets/s, without an exposed steady member.
One-packet boundary spill occurs just before some shopper restart seconds.
These are source/offered counters, not evidence of end-to-end delivery.
Run1 fully decodes (64,509 / 64,509 bytes), but its 15-entry dictionary omits
Amazon; it cannot independently confirm host behavior for Amazon.

The tested hypothesis is **an individually continuous small TCP sender within
an address block independently identified as Amazon by recurring shopper bursts**.
A matching source switch alone is insufficient; summing multiple intermittent
hosts is insufficient. IPs, host suffixes, switch numbers, app order, seeds, and
rates are not fixed identifiers. The truth data does not reveal hidden timing,
size, rate, or protocol tolerances. Cases that require guessing those tolerances
are explicitly separated below. Even the core labels are local interpretations,
not a guarantee of the hidden egg's precise definition.

## Public simulator modeling limits

The public simulator rejects overlapping app prefixes and rejects `/32` apps
because they have zero usable host capacity. This was verified against the
provided release binary. Therefore each Amazon /24 is represented by disjoint
app allocations: shoppers use `.0/26`, and a candidate uses a `/30` at `.192`,
`.200`, `.208`, `.216`, `.224`, `.232`, `.240`, or `.248`. The candidate address
is the first usable host of that allocation. Thus shared /24 membership is
preserved, while the exact truth-run `/24` plus nested `/32` customer contract
is **not** reproduced. A detector must not assume that each synthetic contract
row itself is a customer /24. This distinction is visible in every TOML.

All cases use the published 15-switch, 22-link grid, 40 seconds, 10 Mbps links,
500 us link latency, 40,000-byte queues, 80 controller events/s, 16,000 export
bytes/s, and a 24,576-byte claim log cap. Each has two Amazon shopper groups,
Netflix, bidirectional Fortnite, Jane Street, a separate burst transfer, Ping,
and unrelated constant small TCP. IP blocks, placement, and app row order are
seeded independently for each case. Base shoppers have four hosts and 8s on /
8s off, with the second group shifted 4s; exact seeds, rates, source blocks,
and candidate settings are recorded in the manifests. Congestion and unrelated
hidden eggs are not reconstructed. Network failures could obscure observations
without changing whether the source generated a continuous stream.

## Reproduction and manifests

Run `python3 scripts/make-amazon-worlds.py` from any directory. Generation is
deterministic and needs only Python. `answers.json` is a JSON array of the
unambiguous local core cases, with boolean `expected` values. Each row includes
name, file, category, rationale, seed, group identity, candidates, and plants.
`exploratory.json` has the ambiguous cases, whose expected values are `null`;
never count these as pass/fail tests until an explicit interpretation is chosen.

For simulator validation without any detector:

```sh
python3 scripts/make-amazon-worlds.py --validate /path/to/competitive_net_sim
```

This runs all 44 worlds (both placement scopes) for all 40 seconds with the built-in forwarding harness
and writes `validation.json` with exit status and the app-summary tail. It
checks simulator acceptance and completion, not classifier accuracy. To obtain
packet-level evidence, run an individual case with `run-world WORLD --log
/tmp/case.simlog` and inspect it with `simlog_dump /tmp/case.simlog --host-traffic`. A supplied logging program
can be tested separately with `--program LOGGER --team-log /tmp/case.team`.
No server upload or claim is performed by this generator.

## Packet-level spot-checks

`semantic-checks.json` records source-ingress data counts from full simulator
traces for four root cases, retaining only packets at least 200 bytes to exclude
ACKs. The reference positive has one host active in all 40 seconds and its four
ordinary shoppers active in only 24 seconds each. The alternating-host near miss
has small hosts active in 24 and 16 seconds, although the /24 aggregate is active
in all 40. The ordinary staggered population is also aggregate-active in all 40,
while every individual host is active in at most 25 seconds. The deliberately
paused candidate is active in only 28 seconds. Bin-boundary spill explains some
one-second differences among hosts in the same shopper population. These checks
verify the intended source behavior independently of any logging program or detector.

## Placement scopes

The root worlds intentionally shuffle source switches as a portability challenge.
The assignment explicitly promises address shuffling and fixes the physical map;
it does not explicitly promise shopper attachment changes. Raw run2 puts both
Amazon groups and the Prime member at S7. Thus randomized placement tests a
stronger generalization requirement than the currently observed truth setup.

The [`s7/`](s7/README.md) directory is a separate deterministic, matched suite:
Amazon-group apps and candidate sender apps move to S7, including the candidate
in the wrong-prefix near miss. Every IP, rate, schedule, peer, unrelated app
placement, and expected label is preserved. The receive-only Amazon app also
moves to S7. Peer apps remain where they originally were. These variants test
the observed attachment scope. They do not replace or relabel the originals.

## Every world

'''


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--validate',type=Path,help='simulator binary: run every full-length world')
    args=parser.parse_args()
    DEST.mkdir(parents=True,exist_ok=True)
    core, exploratory, scoped = [], [], []
    (DEST/'s7').mkdir(exist_ok=True)
    for spec in CASES:
        content,info=make_case(*spec)
        (DEST/info['file']).write_text(content)
        (exploratory if info['expected'] is None else core).append(info)
        s7_content,s7_info=make_case(*spec,colocate=True)
        (DEST/'s7'/s7_info['file']).write_text(s7_content)
        scoped.append(s7_info)
    (DEST/'answers.json').write_text(json.dumps(core,indent=2)+'\n')
    (DEST/'exploratory.json').write_text(json.dumps(exploratory,indent=2)+'\n')
    for manifest,entries in [('answers.json',[c for c in scoped if c['expected'] is not None]),
                             ('exploratory.json',[c for c in scoped if c['expected'] is None])]:
        (DEST/'s7'/manifest).write_text(json.dumps(entries,indent=2)+'\n')
    rows=['| World | Expected | Exact condition / rationale |','|---|---|---|']
    for c in core+exploratory:
        label='AMBIGUOUS' if c['expected'] is None else ('YES' if c['expected'] else 'NO')
        rows.append(f"| [{c['name']}]({c['file']}) | {label} | {c['rationale']} |")
    (DEST/'README.md').write_text(README+'\n'.join(rows)+'\n')
    (DEST/'s7'/'README.md').write_text('# Amazon bot: fixed-S7 matched variants\n\n'
        'See the [root README](../README.md) for evidence, interpretation, model limits, and reproduction.\n\n'
        'These worlds preserve the original IPs, seeds, rates, schedules, peer placements, and labels. '
        'Only Amazon-group apps and candidate sender apps (including the wrong-prefix candidate) '
        'move to switch 7; the receive-only Amazon host moves too. Unrelated apps and peers stay in place. '
        'This models the observed truth-run attachment, while the root suite remains a separate '
        'randomized-placement portability challenge. `answers.json` contains the same 16 boolean cases; '
        '`exploratory.json` contains the same 6 null-label ambiguous cases.\n\n'+'\n'.join(rows)+'\n')
    print(f'Generated {len(core)} core and {len(exploratory)} exploratory worlds, plus matched S7 variants, in {DEST}')
    if args.validate:
        results=[]
        checks=core+exploratory+[dict(c,name='s7/'+c['name'],file='s7/'+c['file']) for c in scoped]
        for c in checks:
            result=subprocess.run([str(args.validate.resolve()),'run-world',str(DEST/c['file'])],
                                  text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
            results.append(dict(name=c['name'],exit_code=result.returncode,
                                stdout_tail=result.stdout.splitlines()[-10:],stderr=result.stderr))
            print(f"{c['name']}: exit {result.returncode}",flush=True)
        (DEST/'validation.json').write_text(json.dumps(results,indent=2)+'\n')
        if any(r['exit_code'] for r in results):raise SystemExit(1)

if __name__=='__main__':main()
