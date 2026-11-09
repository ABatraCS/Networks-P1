#!/usr/bin/env python3
"""Controlled run3 logger validation; generated worlds are NOT hidden truth.

The packet oracle is independent of the logger. Missing log feature adapters are
reported as pending, never converted into successful assertions or exact zeros.
"""
import argparse
from array import array
from bisect import bisect_left
from collections import Counter, defaultdict
import hashlib
import importlib.util
import json
import ipaddress
import math
from pathlib import Path
import re
import subprocess
import struct
import sys
try:
    import tomllib
except ModuleNotFoundError:  # Python 3.10 development machines
    import tomli as tomllib

ROOT = Path(__file__).resolve().parents[1]

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    obj = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj

truth = module('truth_suite', ROOT / 'scripts/truth-suite.py')

def add_app(app_id, switch, prefix, peer=None, **fields):
    fields = dict(id=app_id, switch=switch, prefix=prefix, **fields)
    if peer is not None:
        fields['peer'] = peer
    return '\n[[app]]\n' + ''.join(f'{k} = {json.dumps(v)}\n' for k, v in fields.items())

def variants(base):
    # Reuse the original suite's syntax-preserving transformations and controls.
    old = truth.variants(base)
    heavy = base.replace('log_cap_bytes = 65536', 'log_cap_bytes = 65535')
    # 4,000 original packets/s plus echoes: nominal 800 packets per 100 ms.
    # Hosts share the same low nibble, intentionally skewing XOR discovery.
    heavy += add_app(200, 0, '10.200.0.0/24', 201, name='Shared-sequence echo',
        preset='amazon', proto='udp', rate_mbps=4.096, size_bytes=128,
        on_ms=4000, off_ms=1000, hosts=[1,17,33,49,65,81,97,113], echo=True)
    heavy += add_app(201, 10, '10.201.0.0/24', name='Rotating destinations',
        hosts=[1,17,33,49,65,81,97,113])
    # Small active flows coexist with large flows; they must not disappear from
    # exact aggregate accounting when discovery buckets fill.
    for i in range(8):
        heavy += add_app(210+i, 3, f'10.210.{i}.0/24', 201,
            name=f'Small-{i}', preset='fortnite', proto='udp',
            rate_mbps=0.001024*(i+1), size_bytes=128, hosts=[1,17,33,49],
            ttl_start=[65,66,67,68,255,64,1,2][i])
    # Broad TCP selection, late history, stopped sender and near misses.
    heavy += add_app(220, 0, '10.220.0.0/24', 201, name='Late steady camera',
        preset='amazon', proto='tcp', rate_mbps=0.64, size_bytes=256,
        on_ms=40000, off_ms=1, start_ms=14000)
    heavy += add_app(221, 0, '10.221.0.0/24', 201, name='Camera near miss',
        preset='amazon', proto='tcp', rate_mbps=0.64, size_bytes=256,
        on_ms=3000, off_ms=1000)
    heavy += add_app(222, 0, '10.222.0.0/24', 201, name='Final-second discovery',
        preset='amazon', proto='udp', rate_mbps=0.128, size_bytes=128,
        on_ms=1000, off_ms=40000, start_ms=39000, hosts=[1,17,33,49])
    cases = {
        'baseline': (old['baseline'][0], 'Original 53-app observed-pattern approximation.'),
        'heavy-mixed': (heavy, '66 apps; >255/100ms; skewed buckets; multi-IP/multi-destination shared sequence; small flows; late selection and last-second arrivals.'),
        'report-pressure': (heavy.replace('export_bytes_per_s = 16000', 'export_bytes_per_s = 4000')
            .replace('export_burst_bytes = 8000', 'export_burst_bytes = 2000')
            .replace('[harness]\n', '[harness]\nreport_queue_packets = 2\n'),
            'Same heavy traffic; two-report queues and 4 KB/s exports. Coverage gaps must be explicit.'),
        'delayed-control': (heavy.replace('control_delay_us = 2000', 'control_delay_us = 250000'),
            '250 ms control delivery exceeds the 100 ms discovery epoch; no assumed install time.'),
        'wire-loss': (old['cam-wire-loss'][0], 'Paired actual transmission/arrival oracle with randomized link loss; ACK deficit is not packet loss.'),
        'healthy-links': (old['cam-normal-link'][0], 'Camera bottleneck removed; propagation still moves packets across bin edges.'),
        'addresses-2': (old['addresses-2'][0], 'Deterministic baseline prefix permutation; behavior selections cannot key on literal IPs.'),
        'late-stop': (old['login-late'][0], 'Traffic continues into final measured second; report drain must record cutoff.'),
    }
    # More than 350 distinct addresses at a single source switch, with many
    # inventory-only identities and contention. Prefixes remain nonoverlapping.
    identity = heavy + add_app(230, 1, '10.230.0.0/24', 231,
        name='Identity pressure A', preset='fortnite', proto='udp',
        rate_mbps=1.024, size_bytes=128, hosts=list(range(1,201)))
    identity += add_app(231, 11, '10.231.0.0/24', name='Identity pressure B', hosts=list(range(1,201)))
    cases['identity-pressure'] = (identity, '400 endpoint addresses offered from one app; IP bound and unknown attribution must remain explicit.')
    # The public on/off generator emits a boundary packet on its first OFF
    # tick. Heavy-mixed was a whole-second near miss and now exercises the
    # approved phase-independent nine-bin rule. Use
    # 4.5-on/1.5-off for an actually empty integer second between busy ones.
    pause=truth.change(heavy,'app',lambda block:'\nid = 200\n' in block,
        lambda block:truth.field(truth.field(block,'on_ms',4500),'off_ms',1500))
    cases['pause-boundary']=(pause,'Phase-shifted pause: positive under nine-quiet-bin rule, formerly ambiguous under integer-second sampling.')
    pause=truth.change(pause,'app',lambda block:'\nid = 200\n' in block,lambda block:truth.field(block,'start_ms',10))
    cases['pause-qualified']=(pause,'4.5s on/1.5s off with10ms initialphase leaves a genuine full zero sampled second despite boundary packets and2ms controloffset.')
    selection=heavy
    for i in range(13):
        selection+=add_app(240+i,4,f'10.240.{i}.0/24',201,
            name=f'Qualifying pause {i}',preset='amazon',proto='udp',
            rate_mbps=0.04096,size_bytes=128,on_ms=4500,off_ms=1500,start_ms=10)
    cases['selection-pressure']=(selection,'13 qualifying UDP app slots at one switch, exactly16 total host ports; tests deterministic12 limit and explicit rejected count.')
    short=truth.change(pause,'app',lambda block:'\nid = 200\n' in block,lambda block:truth.field(block,'off_ms',800))
    cases['short-pause']=(short,'Only800ms quiet between large UDP bursts: must not satisfy nine consecutive quiet100ms bins.')
    ttl_case=base
    for index,ttl in enumerate([64,65,66,67,255]):
        ttl_case+=add_app(250+index,0,f'10.250.{index}.0/24',127,
            name=f'Arrival TTL {ttl}',preset='amazon',proto='udp',
            rate_mbps=0.01024,size_bytes=128,on_ms=40000,off_ms=1,
            ttl_start=ttl,hosts=[1])
    cases['ttl-boundaries']=(ttl_case,'Arrival TTL64/65/66/67/255 across real harness decrements and multiple switch inputs; subtype13 must count pre-decrement arrival thresholds.')
    # Match the recorded run2 attachments explicitly: S6 p101 Cam-B, p102 Cam-A.
    # The old inferred run1 baseline has different app ordering and stays unchanged.
    blocks=truth.sections(base)
    s6=[b for b in blocks if b.startswith('[[app]]') and '\nswitch = 6\n' in b]
    by_id={int(re.search(r'^id = (\d+)',b,re.M).group(1)):b for b in s6}
    ordered=iter(by_id[i] for i in [130,132,133,131])
    pinned=''.join(next(ordered) if b in s6 else b for b in blocks)
    for i in range(10):
        pinned+=add_app(260+i,4,f'10.252.{i}.0/24',126,
            name=f'Busier camera distractor {i}',preset='netflix',proto='tcp',
            rate_mbps=0.512,size_bytes=128,hosts=[1])
    cases['camera-pinned-competition']=(pinned,'Run2 camera attachments compete against ten busier steady TCP sources; both source and remote offer windows must survive.')
    remapped=truth.variants(pinned)['addresses-2'][0]
    cases['camera-pinned-addresses']=(remapped,'Same reserved attachments and competing TCP sources after IP prefix permutation; no camera IP may be hardcoded.')
    late = base + add_app(300, 0, '10.253.0.0/24', 301,
        name='Late many-source UDP flood', preset='amazon', proto='udp',
        rate_mbps=2.56, size_bytes=128, hosts=list(range(1,33)),
        start_ms=15000, on_ms=14000, off_ms=40000)
    late += add_app(301, 10, '10.253.1.0/24', name='Late flood destination', hosts=[8])
    cases['late-flood'] = (late, '32 source IPs first appear at15s after baseline pair pressure; require their identities at the collector.')
    echo = truth.change(late, 'app', lambda b:'\nid = 300\n' in b,
        lambda b:truth.field(b, 'echo', 'true'))
    cases['late-flood-echo'] = (echo, 'Same late flood with real generator echoes; require observed duplicate sequences and late pair coverage.')
    distributed = base
    for i, (source, peer) in enumerate([(0,10),(1,11),(3,13)]):
        distributed += add_app(320+2*i, source, f'10.254.{2*i}.0/24', 321+2*i,
            name=f'Dictionary source {i}', preset='amazon', proto='udp',
            rate_mbps=0.065536, size_bytes=128, hosts=list(range(1,65)),
            on_ms=40000, off_ms=1)
        distributed += add_app(321+2*i, peer, f'10.254.{2*i+1}.0/24',
            name=f'Dictionary destination {i}', hosts=list(range(1,65)))
    cases['dictionary-distributed'] = (distributed, '384 added endpoints spread over three source switches; require >512 exact logged IPs without exceeding350 observed ingress endpoints at one switch.')
    return cases

def audit_challenge(name, oracle, rows, world_text):
    """Stronger scenario-specific coverage; never infer receipt from producer state.

    Full late-pair retention is a stress objective, not a promise of the bounded
    inventory. Failing it makes this challenge incomplete, not numerically wrong.
    """
    missing = {}
    result = dict(missing=missing)
    if name.startswith('late-flood'):
        app=next(a for a in tomllib.loads(world_text)['app'] if a['id']==300)
        network=ipaddress.ip_network(app['prefix'])
        expected={p for p in oracle.pairs if p[0]==app['switch'] and p[3]==2
                  and ipaddress.ip_address(p[1]) in network}
        logged={(r['switch'],r['src'],r['dst'],r['class']) for r in rows if r['kind']=='pair'}
        ports={port for sw,src,port in oracle.source_ports if sw==app['switch'] and ipaddress.ip_address(src) in network}
        echoes=sum(n for (sw,port,tick,kind),n in oracle.repeats_tick.items()
                   if sw==app['switch'] and port in ports and kind=='equal')
        result.update(expected_pairs=len(expected), received_pairs=len(expected & logged),
                      source_ips=len({p[1] for p in expected}), equal_sequences=echoes)
        if len({p[1] for p in expected})!=32:missing['fixture_sources']=32
        if any(oracle.pair_first_ns.get(p,0)<15_000_000_000 for p in expected):missing['fixture_started_early']=True
        if expected-logged:missing['late_pairs']=[list(p) for p in sorted(expected-logged)]
        if name.endswith('-echo') and not echoes:missing['fixture_echo_absent']=True
        if not name.endswith('-echo') and echoes:missing['fixture_unexpected_echo']=echoes
    elif name=='dictionary-distributed':
        observed=defaultdict(set)
        for sw,src,dst,cls in oracle.pairs:observed[sw].update((src,dst))
        logged={r[k] for r in rows for k in ('src','dst') if k in r and r[k] is not None}
        result.update(logged_exact_ips=len(logged), observed_ips_by_switch={str(sw):len(ips) for sw,ips in sorted(observed.items())})
        if len(logged)<=512:missing['dictionary_overflow_not_exercised']=len(logged)
        if any(len(ips)>350 for ips in observed.values()):missing['fixture_native_ip_pressure']=True
    return result

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def count_range(code):
    if not 0 <= code <= 255:
        raise ValueError('invalid count code')
    lower = lambda c: 0 if c == 0 else math.ceil(2 ** ((c-1)/8))
    return lower(code), None if code == 255 else (0 if code == 0 else lower(code+1)-1)

def contains(code, exact):
    lo, hi = count_range(code)
    return exact >= lo and (hi is None or exact <= hi)

class Oracle:
    """Read simulator lifecycle, with no dependency on logger thresholds/layouts."""
    def __init__(self):
        self.host = Counter()  # switch, second -> packets, bytes in separate counters
        self.host_bytes = Counter()
        self.fine = Counter()  # switch, app port, class, 100ms -> count
        self.dest = Counter()  # switch, dst, 100ms -> packet count
        self.dest_bytes = Counter()
        self.dest_events = defaultdict(list)
        self.basic = Counter()
        self.camera_send = Counter()
        self.camera_offered = Counter()
        self.timed = {}
        self.destinations = []
        self.destination_cache = {}
        self.repeats = Counter()  # switch, app port, second, equal/below
        self.ttl = Counter()  # legacy post-decrement thresholds
        self.arrival_ttl = Counter()  # current pre-decrement arrival thresholds
        self.highest = {}
        self.repeats_tick = Counter()
        self.installs = []
        self.destination_installed = {}
        self.destination_active = set()
        self.destination_entries = {}
        self.destination_tracked = Counter()
        self.destination_tracked_bytes = Counter()
        self.packets = {}
        self.sent = Counter()  # switch, output, 100ms
        self.arrived = Counter()  # switch, input, 100ms
        self.delivered = Counter()  # app, 100ms
        self.ports = set()
        self.app_ports = {}
        self.pairs = set()
        self.pair_first_ns = {}
        self.source_ports = set()
        self.packet_kinds = Counter()
        self.diagnostics = Counter()
        self.version = None

    def timed_add(self,name,key,ns,value):
        arrays=self.timed.setdefault((name,key),(array('Q'),array('Q')))
        times,sums=arrays
        if times and times[-1]==ns:
            sums[-1]+=value
        else:
            times.append(ns);sums.append((sums[-1] if sums else 0)+value)

    def timed_sum(self,name,key,start_ns,end_ns):
        times,sums=self.timed.get((name,key),((),()))
        a=bisect_left(times,start_ns);b=bisect_left(times,end_ns)
        return (sums[b-1] if b else 0)-(sums[a-1] if a else 0)

    def configure_world(self, text):
        # Local destination ownership supplies the harness host route. This
        # reconstructs offered-to-host, never actual host delivery.
        ports=Counter()
        for app in tomllib.loads(text)['app']:
            sw=app['switch']; port=100+ports[sw]; ports[sw]+=1
            self.destinations.append((ipaddress.ip_network(app['prefix']),sw,port))
        self.destinations.sort(key=lambda row: -row[0].prefixlen)

    def add(self, frame):
        ns = frame['at_ns']; sec = ns // 1_000_000_000; tick = ns // 100_000_000
        kind, p = next(iter(frame['event'].items()))
        if kind == 'Header':
            self.version = p['version']
        elif kind == 'LinkAdded':
            for a,b,ap in [('a','b','a_port'),('b','a','b_port')]:
                if 'Switch' in p[a]:
                    self.ports.add((p[a]['Switch'],p[ap]))
                    if 'App' in p[b]:
                        self.app_ports[p[b]['App']] = (p[a]['Switch'],p[ap])
        elif kind == 'PacketIngress':
            packet = p['packet']; sw,port = p['switch'],p['port']
            self.packets[packet['id']] = packet
            self.packet_kinds[packet['kind']] += 1
            # Schema ingress precedes harness_ingress: ttl==0 never reaches VM;
            # customer data/ACK TTL is decremented exactly once before VM.
            if packet['kind'] not in (0,4) or packet['ip_proto'] == 93 or packet['ip_ttl'] == 0:
                return
            ttl = packet['ip_ttl'] - 1
            for limit in (64,66):
                self.ttl[sw,port,tick,limit] += int(ttl > limit)
                self.timed_add('ttl'+str(limit),(sw,port),ns,int(ttl>limit))
                arrival_high=int(packet['ip_ttl']>limit)
                self.arrival_ttl[sw,port,tick,limit] += arrival_high
                self.timed_add('arrival_ttl'+str(limit),(sw,port),ns,arrival_high)
            self.arrived[sw,port,tick] += 1
            dst=packet['ip_dst']
            if dst not in self.destination_cache:
                destination=ipaddress.ip_address(dst)
                self.destination_cache[dst]=next(((owner,out_port) for network,owner,out_port in self.destinations if destination in network),None)
            route=self.destination_cache[dst]
            sync_class=3 if packet['kind']==4 else {6:1,17:2}.get(packet['ip_proto'],0)
            if route is not None and route[0]==sw:
                out_port=route[1]
                if packet['size_bytes']>0:self.timed_add('sync',(sw,out_port,'egress',sync_class),ns,1)
                if packet['kind']==4:self.timed_add('acks',(sw,out_port,'egress'),ns,1)
                self.basic[sw,out_port,'egress',tick,'packets'] += 1
                self.basic[sw,out_port,'egress',tick,'bytes'] += packet['size_bytes']
                self.timed_add('basic_packets',(sw,out_port,'egress'),ns,1)
                self.timed_add('basic_bytes',(sw,out_port,'egress'),ns,packet['size_bytes'])
                if packet['kind']==0:
                    self.camera_offered[packet['ip_src'],sw,tick] += 1
                    self.timed_add('camera_offered',(packet['ip_src'],sw),ns,1)
            if port < 100:
                return
            if packet['size_bytes']>0:self.timed_add('sync',(sw,port,'ingress',sync_class),ns,1)
            if packet['kind']==4:self.timed_add('acks',(sw,port,'ingress'),ns,1)
            cls = 3 if packet['kind'] == 4 else {6:1,17:2}.get(packet['ip_proto'],0)
            self.host[sw,sec] += 1; self.host_bytes[sw,sec] += packet['size_bytes']
            self.fine[sw,port,cls,tick] += 1
            self.timed_add('fine',(sw,port,cls),ns,1)
            self.dest[sw,packet['ip_dst'],tick] += 1
            self.dest_bytes[sw,packet['ip_dst'],tick] += packet['size_bytes']
            self.dest_events[sw,packet['ip_dst']].append((ns,packet['size_bytes']))
            self.timed_add('destination_packets',(sw,packet['ip_dst']),ns,1)
            self.timed_add('destination_bytes',(sw,packet['ip_dst']),ns,packet['size_bytes'])
            if (sw,packet['ip_dst']) in self.destination_active:
                self.destination_tracked[sw,packet['ip_dst'],tick] += 1
                self.destination_tracked_bytes[sw,packet['ip_dst'],tick] += packet['size_bytes']
                self.timed_add('tracked_packets',(sw,packet['ip_dst']),ns,1)
                self.timed_add('tracked_bytes',(sw,packet['ip_dst']),ns,packet['size_bytes'])
            self.basic[sw,port,'ingress',tick,'packets'] += 1
            self.basic[sw,port,'ingress',tick,'bytes'] += packet['size_bytes']
            self.timed_add('basic_packets',(sw,port,'ingress'),ns,1)
            self.timed_add('basic_bytes',(sw,port,'ingress'),ns,packet['size_bytes'])
            if packet['kind']==0:
                self.camera_send[packet['ip_src'],sw,tick] += 1
                self.timed_add('camera_send',(packet['ip_src'],sw),ns,1)
            pair=(sw,packet['ip_src'],packet['ip_dst'],cls)
            self.pairs.add(pair)
            self.pair_first_ns.setdefault(pair,ns)
            self.source_ports.add((sw,packet['ip_src'],port))
            seq = packet['seq']
            # Planted observation copies expose a synthetic full-width seq.
            if packet['id'] & (1 << 61):
                seq = packet['id'] & ((1 << 40)-1)
            if packet['kind'] != 0 or not seq:
                return
            key = sw,port
            if key in self.highest:
                if seq == self.highest[key]:
                    self.repeats[sw,port,sec,'equal'] += 1
                    self.repeats_tick[sw,port,tick,'equal'] += 1
                    self.timed_add('repeat_equal',(sw,port),ns,1)
                if seq < self.highest[key]:
                    self.repeats[sw,port,sec,'below'] += 1
                    self.repeats_tick[sw,port,tick,'below'] += 1
                    self.timed_add('repeat_below',(sw,port),ns,1)
            self.highest[key] = max(seq,self.highest.get(key,seq))
        elif kind == 'TableEntryInstalled':
            self.installs.append((ns,p))
            entry=p['entry']; action=entry.get('action',{}).get('SetMeta',{})
            if p['table']==7 and entry['key']<=0xffffffff and action.get('key')==50 and 1<=action.get('value',0)<=350:
                self.destination_installed.setdefault((p['switch'],entry['key']),ns)
                key=(p['switch'],entry.get('id',entry['key']))
                old=self.destination_entries.get(key)
                if old is not None:self.destination_active.discard((p['switch'],old))
                self.destination_entries[key]=entry['key']
                self.destination_active.add((p['switch'],entry['key']))
        elif kind == 'TableEntryDeleted':
            if p['table']==7:
                ip=self.destination_entries.pop((p['switch'],p['entry_id']),None)
                if ip is not None:self.destination_active.discard((p['switch'],ip))
        elif kind == 'PacketEgress':
            packet = self.packets.get(p['packet_id'])
            if packet and packet['kind'] in (0,4) and packet['ip_proto'] != 93:
                self.sent[p['switch'],p['port'],tick] += 1
        elif kind == 'PacketDelivered':
            packet = self.packets.get(p['packet_id'])
            if packet and packet['kind'] in (0,4) and packet['ip_proto'] != 93:
                self.delivered[p['app'],tick] += 1
        elif kind in ('ObservationDropped','TeamLogRefused'):
            self.diagnostics[kind] += 1

    @classmethod
    def read(cls, path, world=None):
        result = cls()
        if world is not None: result.configure_world(world)
        with path.open() as source:
            for line in source:
                result.add(json.loads(line))
        if result.version is None or result.version < 3:
            raise ValueError('missing or incompatible lifecycle trace version')
        return result

    def cumulative(self,counter,key,cutoff,tick_index):
        cache=self._prefix_cache
        token=id(counter)
        if token not in cache:
            groups=defaultdict(lambda:[0]*401)
            for identity,value in counter.items():
                tick=identity[tick_index]
                if 0<=tick<400:
                    group=identity[:tick_index]+identity[tick_index+1:]
                    groups[group][tick+1]+=value
            for values in groups.values():
                for i in range(1,401): values[i]+=values[i-1]
            cache[token]=groups
        return cache[token].get(key,[0]*401)[min(cutoff,400)]

    def summary(self):
        return dict(host_ingress_packets=sum(self.host.values()), host_ingress_bytes=sum(self.host_bytes.values()),
            max_100ms_packets=max(self.fine.values(),default=0), pairs=len(self.pairs),
            equal_to_highest=sum(n for k,n in self.repeats.items() if k[-1]=='equal'),
            below_highest=sum(n for k,n in self.repeats.items() if k[-1]=='below'),
            observed_gt64=sum(n for k,n in self.ttl.items() if k[-1]==64),
            observed_gt66=sum(n for k,n in self.ttl.items() if k[-1]==66),
            actual_transmissions=sum(self.sent.values()), host_deliveries=sum(self.delivered.values()),
            diagnostics=dict(self.diagnostics))

def audit_normalized(oracle, rows):
    """Optional normalized record contract, also usable by independent decoder.

    cutoff_tick is exclusive; cumulative reports REPLACE earlier reports. Fine
    bins require valid=true; invalid observations never stand for zero. Repeated
    identical records are idempotent; conflicting duplicates are failures.
    """
    errors=[]; checked=Counter(); seen={}
    oracle._prefix_cache={}
    timing={r['switch']:(r['min_offset_ns'],r['max_offset_ns']) for r in rows if r['kind']=='timing_bounds'}
    interval_ambiguities=0
    for row in rows:
        kind=row['kind']
        if kind=='dictionary_full':
            checked[kind]+=1
            continue
        if kind in ('manifest','counter_reset','summary_end'):
            checked[kind]+=1
            continue
        identity=(kind, row.get('switch'), row.get('port'), row.get('class'), row.get('tick'), row.get('second'), row.get('cutoff_tick'),row.get('direction'),row.get('dst'),row.get('observation'),row.get('cutoff_ns'),row.get('src'))
        if kind == 'pair': identity=(kind,row['switch'],row['src'],row['dst'],row['class'])
        if identity in seen:
            if seen[identity] != row: errors.append(f'conflicting duplicate {identity}')
            continue
        seen[identity]=row
        if kind == 'source_port':
            if (row['switch'],row['src'],row['port']) not in oracle.source_ports:errors.append('invented source-port mapping '+str(identity))
        elif kind == 'camera_pin':
            if row['switch']!=7:errors.append('camera reservation was not recorded by collector')
            if row['src'] is not None:
                if (6,row['src'],row['port']) not in oracle.source_ports:errors.append('camera reservation lacks observed attachment')
                if not any(sw==6 and src==row['src'] and cls==1 for sw,src,dst,cls in oracle.pairs):errors.append('camera reservation lacks TCP source')
        elif kind == 'pair':
            key=(row['switch'],row['src'],row['dst'],row['class'])
            if key not in oracle.pairs: errors.append(f'invented pair {key}')
        elif kind == 'destination':
            if row.get('from_install_trace'):
                key=(row['switch'],row['dst'])
                if key not in oracle.destination_installed:
                    errors.append('destination never installed in trace'); continue
                expected_packets=oracle.timed_sum('tracked_packets',key,0,row['cutoff_ns'])
                expected_bytes=oracle.timed_sum('tracked_bytes',key,0,row['cutoff_ns'])
            else:
                if row.get('start_ns') is None:
                    errors.append('destination coverage start missing'); continue
                observed=[size for ns,size in oracle.dest_events[row['switch'],row['dst']] if row['start_ns'] <= ns < row['cutoff_ns']]
                expected_packets,expected_bytes=len(observed),sum(observed)
            if row['packets'] != expected_packets or row['bytes'] != expected_bytes:
                errors.append(f'destination {identity}: tracked interval differs from actual local ingress')
        elif kind == 'destination_partition':
            observed=[size for (sw,_),events in oracle.dest_events.items() if sw==row['switch'] for ns,size in events if ns < row['cutoff_ns']]
            if row['known_packets']+row['unknown_packets'] != len(observed) or row['known_bytes']+row['unknown_bytes'] != sum(observed):
                errors.append(f'destination partition {identity}: known+unknown does not conserve local ingress')
        elif kind == 'basic':
            for field in ('packets','bytes'):
                exact=oracle.timed_sum('basic_'+field,(row['switch'],row['port'],row['direction']),row['start_tick']*100_000_000,row.get('cutoff_ns',row['cutoff_tick']*100_000_000))
                if row[field] != exact: errors.append(f'basic {identity} {field}: {row[field]} != {exact}')
        elif kind == 'acks':
            exact=oracle.timed_sum('acks',(row['switch'],row['port'],row['direction']),row.get('start_tick',0)*100_000_000,row.get('cutoff_ns',row['cutoff_tick']*100_000_000))
            if row['packets']!=exact:errors.append(f'acks {identity}: {row["packets"]} != {exact}')
        elif kind == 'repeat_cumulative':
            for label in ('equal','below'):
                exact=oracle.timed_sum('repeat_'+label,(row['switch'],row['port']),0,row.get('cutoff_ns',row['cutoff_tick']*100_000_000))
                if row[label] != exact: errors.append(f'repeat cumulative {identity} {label}: {row[label]} != {exact}')
            checked['repeat']+=1
        elif kind == 'status':
            sw=row['switch'];cutoff=row.get('cutoff_ns',row['cutoff_tick']*100_000_000)
            total_p=sum(oracle.timed_sum('destination_packets',(s,d),0,cutoff) for s,d in oracle.dest_events if s==sw)
            total_b=sum(oracle.timed_sum('destination_bytes',(s,d),0,cutoff) for s,d in oracle.dest_events if s==sw)
            known_p=sum(oracle.timed_sum('tracked_packets',(s,d),0,cutoff) for s,d in oracle.dest_events if s==sw)
            known_b=sum(oracle.timed_sum('tracked_bytes',(s,d),0,cutoff) for s,d in oracle.dest_events if s==sw)
            if (row['unknown_packets'],row['unknown_bytes']) != (total_p-known_p,total_b-known_b):
                errors.append(f'destination partition {identity}: unknown totals do not conserve tracked+unknown ingress')
            checked['destination_partition']+=1
            continue
        elif kind in ('history_end','selection_status','camera_selection','timing_bounds','pair_coverage'):
            continue
        elif kind == 'repeat':
            key=(row['switch'],row['port'],row['second'])
            for label in ('equal','below'):
                if row[label] != oracle.repeats[key+(label,)]: errors.append(f'repeat {key} {label}: {row[label]} != {oracle.repeats[key+(label,)]}')
        elif kind == 'ttl':
            for limit in (64,66):
                prefix='arrival_ttl' if row.get('ttl_semantics')=='arrival' else 'ttl'
                exact=oracle.timed_sum(prefix+str(limit),(row['switch'],row['port']),0,row.get('cutoff_ns',row['cutoff_tick']*100_000_000))
                if row[f'gt{limit}'] != exact: errors.append(f'ttl {identity} gt{limit}: {row[f"gt{limit}"]} != {exact}')
        elif kind == 'fine':
            if not row['valid']: continue
            if row['switch'] not in timing: continue
            low_offset,high_offset=timing[row['switch']]
            tick=row['tick']; key=(row['switch'],row['port'],row['class'])
            start_lo=0 if tick==0 else tick*100_000_000+low_offset
            start_hi=0 if tick==0 else tick*100_000_000+high_offset
            lower=oracle.timed_sum('fine',key,start_hi,(tick+1)*100_000_000+low_offset)
            upper=oracle.timed_sum('fine',key,start_lo,(tick+1)*100_000_000+high_offset)
            lo,hi=count_range(row['code'])
            if upper<lo or hi is not None and lower>hi: errors.append(f'fine {identity}: code excludes actual timing envelope [{lower},{upper}]')
            interval_ambiguities+=int(lower!=upper)
        elif kind in ('sync','sync_total'):
            if kind=='sync' and not row['valid']:continue
            if row['switch'] not in timing:continue
            low_offset,high_offset=timing[row['switch']]
            key=(row['switch'],row['port'],row['direction'],row['class'])
            ticks=[row['tick']] if kind=='sync' else [row['tick']+i for i,valid in enumerate(row['validity']) if valid]
            lower=sum(oracle.timed_sum('sync',key,t*100_000_000+high_offset,(t+1)*100_000_000+low_offset) for t in ticks)
            upper=sum(oracle.timed_sum('sync',key,t*100_000_000+low_offset,(t+1)*100_000_000+high_offset) for t in ticks)
            lo,hi=count_range(row['code']) if kind=='sync' else (row['total'],row['total'])
            if upper<lo or hi is not None and lower>hi:errors.append(f'{kind} {identity}: excludes actual timing envelope [{lower},{upper}]')
            interval_ambiguities+=int(lower!=upper)
        elif kind in ('camera','camera_reference'):
            if not row['valid']: continue
            source={'actual_send':oracle.sent,'ingress_receive':oracle.arrived,'source_ip_emission':oracle.camera_send,'source_ip_offered_to_host':oracle.camera_offered}.get(row['observation'])
            if source is None:
                errors.append('camera observation lacks an independently available trace hook: '+row['observation']); continue
            if row['observation'].startswith('source_ip_'):
                if row['switch'] not in timing: continue
                low_offset,high_offset=timing[row['switch']];tick=row['tick']
                name='camera_send' if row['observation']=='source_ip_emission' else 'camera_offered'
                key=(row['src'],row['switch'])
                lower=oracle.timed_sum(name,key,tick*100_000_000+high_offset,(tick+1)*100_000_000+low_offset)
                upper=oracle.timed_sum(name,key,tick*100_000_000+low_offset,(tick+1)*100_000_000+high_offset)
                lo,hi=count_range(row['code'])
                if upper<lo or hi is not None and lower>hi:errors.append(f'camera {identity}: code excludes actual timing envelope [{lower},{upper}]')
                interval_ambiguities+=int(lower!=upper)
            else:
                exact=source[row['switch'],row['port'],row['tick']]
                if not contains(row['code'],exact): errors.append(f'camera {identity}: code excludes {exact}')
        elif kind == 'ports':
            # All current public-world generator transport ports are absent/zero.
            if row['nonzero'] != 0: errors.append(f'ports {identity}: public generator supplied no nonzero transport port')
        else:
            errors.append('unsupported normalized record '+kind); continue
        checked[kind]+=1
    required={'pair','source_port','destination','destination_partition','basic','repeat','ttl','fine','camera','ports'}
    return dict(checked=dict(checked),errors=errors,pending=sorted(required-checked.keys()),timing_bounds={str(sw):list(bounds) for sw,bounds in timing.items()},timing_ambiguous_bins=interval_ambiguities)

def quiet_gap_qualifies(activity, quiet):
    """Independent exhaustive window oracle for the approved UDP rule.

    Select two disjoint 10-bin activity windows with sums >=20 and at least
    nine zero bins between. Prefix sums make this bounded reference search
    independent of the production maximal-run implementation.
    """
    n=len(activity)
    totals=[0];nonzero=[0]
    for active,zero in zip(activity,quiet):
        totals.append(totals[-1]+active)
        nonzero.append(nonzero[-1]+int(zero!=0))
    for left_end in range(10,n-18):
        if totals[left_end]-totals[left_end-10]<20:continue
        for right_start in range(left_end+9,n-9):
            if nonzero[right_start]!=nonzero[left_end]:break
            if totals[right_start+10]-totals[right_start]>=20:return True
    return False

def audit_coverage(oracle, rows, fortnite_rule="quiet9", require_camera_pins=False):
    """Check explicit final coverage independently of numerical correctness."""
    expected_switches={sw for sw,_ in oracle.ports}
    revised=any(row['kind']=='summary_end' for row in rows)
    expected_host_ports={(sw,p) for sw,p in oracle.ports if p>=100}
    timing={r['switch']:(r['min_offset_ns'],r['max_offset_ns']) for r in rows if r['kind']=='timing_bounds'}
    last_basic={};last_ttl={};last_status={};ends={};fine=defaultdict(set)
    destination_rows=defaultdict(set);camera=defaultdict(set);camera_valid=Counter();camera_valid_ticks=defaultdict(set);selected_ips=set();pair_coverage=[]
    for row in rows:
        kind=row['kind'];sw=row.get('switch')
        if kind=='pair_coverage':pair_coverage.append(row)
        elif kind=='basic': last_basic[sw,row['port']]=max(row['cutoff_tick'],last_basic.get((sw,row['port']),0))
        elif kind=='ttl': last_ttl[sw,row['port']]=max(row['cutoff_tick'],last_ttl.get((sw,row['port']),0))
        elif kind=='status':
            if sw not in last_status or row['cutoff_tick']>last_status[sw]['cutoff_tick']:last_status[sw]=row
        elif kind=='history_end':ends[sw]=row
        elif kind=='fine':fine[sw,row['port']].add(row['tick'])
        elif kind=='destination':destination_rows[sw,row['cutoff_ns']//100_000_000].add(row['dst'])
        elif kind=='camera':
            camera[sw,row['src'],row['observation']].add(row['tick'])
            camera_valid[row['src'],row['observation']]+=int(row['valid'])
            if row['valid']:camera_valid_ticks[row['src'],row['observation']].add(row['tick'])
        elif kind=='camera_selection':selected_ips.add(row['src'])
    missing={}
    missing['dictionary_exhaustion']=[r for r in rows if r['kind']=='dictionary_full']
    missing['basic_ports']=[list(k) for k in sorted(expected_host_ports-last_basic.keys())]
    missing['early_basic_cutoff']=[dict(switch=k[0],port=k[1],cutoff=t) for k,t in last_basic.items() if t<(360 if revised else 390)]
    missing['early_interface_cutoff']=[dict(switch=k[0],port=k[1],cutoff=t) for k,t in last_ttl.items() if t<(360 if revised else 390)]
    missing['interface_ports']=[list(k) for k in sorted(oracle.ports-last_ttl.keys())]
    missing['status_switches']=sorted(expected_switches-last_status.keys())
    missing['timing_switches']=sorted(expected_switches-timing.keys())
    if not pair_coverage:missing['pair_coverage_record']=[True]
    missing['history_end_switches']=sorted(expected_switches-ends.keys())
    missing['destination_rows']=[dict(switch=sw,cutoff=status['cutoff_tick'],expected=status['ips'],received=len(destination_rows[sw,status['cutoff_tick']])) for sw,status in last_status.items() if len(destination_rows[sw,status['cutoff_tick']])<status['ips']]
    if revised:
        summary_ends=[r for r in rows if r['kind']=='summary_end']
        missing['summary_drain']=[r for r in summary_ends if r['pending'] or r['queued']!=r['written'] or not 385<=r['freeze_tick']<400]
        manifested={(r['switch'],r['port']) for r in rows if r['kind']=='manifest'}
        missing['manifest_ports']=[list(k) for k in sorted(oracle.ports-manifested)]
        ack_cutoffs={}
        for r in rows:
            if r['kind']=='acks':ack_cutoffs[r['switch'],r['port'],r['direction']]=r['cutoff_tick']
        missing['ack_coverage']=[dict(switch=sw,port=p,direction=d,cutoff=ack_cutoffs.get((sw,p,d))) for sw,p in sorted(expected_host_ports) for d in ('ingress','egress') if ack_cutoffs.get((sw,p,d),-1)<360]
        latest_dest={}
        for r in rows:
            if r['kind']=='destination':latest_dest[r['switch'],r['dst']]=max(r['cutoff_ns'],latest_dest.get((r['switch'],r['dst']),0))
        missing['destination_rows']=[dict(switch=sw,ip=ip,last_cutoff_ns=latest_dest.get((sw,ip))) for (sw,ip),installed in sorted(oracle.destination_installed.items()) if installed<32_000_000_000 and latest_dest.get((sw,ip),0)<32_000_000_000]
    missing['history_chunks']=[dict(switch=sw,port=port,received_bins=len(ticks),first_tick=min(ticks),last_tick=max(ticks),declared_truncated=bool(ends[sw]['flags']&2)) for (sw,port),ticks in fine.items() if sw in ends and ((len(ticks)!=200 or max(ticks)-min(ticks)+1!=200) if revised else bool(set(range(ends[sw]['cutoff']))-ticks))]
    if revised:
        sync=defaultdict(dict);sync_totals=defaultdict(dict);reference=defaultdict(set);reference_valid=defaultdict(set)
        for row in rows:
            if row['kind']=='sync':sync[row['switch'],row['port'],row['direction'],row['class']][row['tick']]=row['valid']
            elif row['kind']=='sync_total':sync_totals[row['switch'],row['port'],row['direction'],row['class']][row['tick']]=row
            elif row['kind']=='camera_reference':
                reference[row['switch'],row['src'],row['observation']].add(row['tick'])
                if row['valid']:reference_valid[row['src'],row['observation']].add(row['tick'])
        expected_sync={(1,port,direction,cls) for port in (101,102) for direction in ('ingress','egress') for cls in range(4)}
        missing['sync_channels']=[list(key) for key in sorted(expected_sync-sync.keys())]
        missing['sync_history_bins']=[dict(key=list(key),missing_bins=sorted(set(range(180,280))-sync[key].keys()),invalid_bins=sorted(t for t,valid in sync[key].items() if not valid)) for key in sorted(expected_sync) if set(sync[key])!=set(range(180,280)) or not all(sync[key].values())]
        missing['sync_exact_total_chunks']=[dict(key=list(key),missing_starts=sorted(set(range(180,280,20))-sync_totals[key].keys())) for key in sorted(expected_sync) if set(sync_totals[key])!=set(range(180,280,20))]
        missing['sync_total_validity_mismatch']=[dict(key=list(key),start=start) for key,chunks in sync_totals.items() for start,chunk in chunks.items() if any(sync[key].get(start+i)!=valid for i,valid in enumerate(chunk['validity']))]
        reserved={row['src'] for row in rows if row['kind']=='camera_pin' and row['src'] is not None}
        observations=('source_ip_emission','source_ip_offered_to_host')
        missing['camera_reference_rows']=[dict(switch=sw,src=ip,observation=obs,missing_bins=sorted(set(range(10,60))-reference[sw,ip,obs])) for sw in sorted(expected_switches) for ip in sorted(reserved) for obs in observations if reference[sw,ip,obs]!=set(range(10,60))]
        missing['camera_reference_valid_bins']=[dict(src=ip,observation=obs,missing_bins=sorted(set(range(10,60))-reference_valid[ip,obs])) for ip in sorted(reserved) for obs in observations if reference_valid[ip,obs]!=set(range(10,60))]
    missing['selected_histories']=[dict(switch=sw,selected=end['selected'],received=sum(s==sw for s,p in fine)) for sw,end in ends.items() if sum(s==sw for s,p in fine)<end['selected']]
    missing['selected_camera_ips']=sorted(selected_ips-{src for sw,src,obs in camera})
    missing['camera_direction_without_valid_bins']=[dict(src=ip,observation=obs) for ip in sorted(selected_ips) for obs in ('source_ip_emission','source_ip_offered_to_host') if camera_valid[ip,obs]==0]
    pin_rows=[r for r in rows if r['kind']=='camera_pin']
    pins={r['port']:r['src'] for r in pin_rows}
    if pin_rows or require_camera_pins:
        missing['camera_pin_status']=[p for p in (101,102) if p not in pins]
        missing['reserved_camera_selection']=[dict(port=p,src=src) for p,src in pins.items() if src is not None and src not in selected_ips]
        resolved={src for src in pins.values() if src is not None}
        if len(selected_ips-resolved)>6:missing['general_camera_slot_limit']=[len(selected_ips-resolved)]
        if require_camera_pins:
            missing['unresolved_camera_pins']=[p for p in (101,102) if pins.get(p) is None]
            missing['reserved_camera_windows']=[dict(port=p,src=src,observation=obs,bins=len(camera_valid_ticks[src,obs]&set(range(150,250)))) for p,src in pins.items() if src is not None for obs in ('source_ip_emission','source_ip_offered_to_host') if not set(range(150,250))<=camera_valid_ticks[src,obs]]
    eligible=defaultdict(list)
    selection_unknown=[]
    for sw,port in sorted(expected_host_ports):
        if sw not in timing:
            selection_unknown.append([sw,port]);continue
        lo,hi=timing[sw];key=(sw,port,2)
        count,span=(390,100_000_000) if fortnite_rule=='quiet9' else (39,1_000_000_000)
        lower=[oracle.timed_sum('fine',key,0 if tick==0 else tick*span+hi,(tick+1)*span+lo) for tick in range(count)]
        upper=[oracle.timed_sum('fine',key,0 if tick==0 else tick*span+lo,(tick+1)*span+hi) for tick in range(count)]
        if fortnite_rule=='quiet9':
            definite=quiet_gap_qualifies(lower,upper)
            possible=quiet_gap_qualifies(upper,lower)
        else:
            definite=any(lower[i-1]>=20 and upper[i]==0 and lower[i+1]>=20 for i in range(1,38))
            possible=any(upper[i-1]>=20 and lower[i]==0 and upper[i+1]>=20 for i in range(1,38))
        if definite:eligible[sw].append(port)
        elif possible:selection_unknown.append([sw,port])
    uncertain_switches={sw for sw,_ in selection_unknown}
    missing['selection_rule_mismatch']=[dict(switch=sw,eligible=ports,expected_selected=min(12,len(ports)),reported=end['selected']) for sw,end in ends.items() if sw in timing and sw not in uncertain_switches and end['selected']!=min(12,len(eligible[sw])) for ports in [eligible[sw]]]
    missing['selection_rejection_mismatch']=[dict(switch=sw,expected_rejected=max(0,len(eligible[sw])-12),reported=end['rejected']) for sw,end in ends.items() if 'rejected' in end and sw in timing and sw not in uncertain_switches and end['rejected']!=max(0,len(eligible[sw])-12)]
    cutoffs=sorted(set(last_basic.values())|set(last_ttl.values()))
    return dict(missing={k:v for k,v in missing.items() if v},reported_cutoff_ticks=cutoffs,
                unobserved_tail_ms=(400-max(cutoffs))*100 if cutoffs else 40000,
                explicit_invalid_fine_bins=sum(r['kind']=='fine' and not r['valid'] for r in rows),
                explicit_invalid_camera_bins=sum(r['kind']=='camera' and not r['valid'] for r in rows),
                camera_observation_series=len(camera),camera_selected_ips=len(selected_ips),
                camera_valid_bins=[dict(src=ip,observation=obs,bins=n) for (ip,obs),n in sorted(camera_valid.items())],
                expected_fine_sources={str(sw):ports for sw,ports in eligible.items() if ports},
                fine_selection_unknown=selection_unknown,all_history_ends=len(ends)==len(expected_switches),
                reported_fine_selected=sum(end['selected'] for end in ends.values()),
                pair_inventory_coverage=pair_coverage)

def decode_records(raw):
    """Strict byte decoder independent of the Rust formatter.

    Legacy layouts come from the existing stress tool; run3 varints, length
    bounds, masks and records are checked here directly from team-log bytes.
    """
    dec=truth.decoder(); records=[]; sizes=Counter(); pos=0; last_latency={}
    ip_dictionary=[]; ip_ids={}; customers=[]
    exact_ips=[]; exact_ids={}; new_references=[]; definition_start=0
    def learn_ip(ip):
        if ip not in ip_ids and len(ip_dictionary)<512:
            ip_ids[ip]=len(ip_dictionary);ip_dictionary.append(ip)
    def endpoint(mode):
        if mode in (0,1):
            identity=take('<B' if mode==0 else '<H')[0]
            if identity>=len(ip_dictionary) or (mode==1 and identity<256):raise ValueError('invalid exact IP reference')
            ip=ip_dictionary[identity]
        elif mode==2:
            customer,host=take('<BB')
            if not 1<=customer<=len(customers):raise ValueError('missing customer address map')
            prefix,length=customers[customer-1]
            if length==24:ip=(prefix&0xffffff00)|host
            elif length==32 and host==0:ip=prefix
            else:raise ValueError('unsupported customer address encoding')
        elif mode==3:ip=take('<I')[0]
        else:raise ValueError('invalid endpoint mode')
        learn_ip(ip);return ip
    def exact_ip(identity):
        if identity>=len(exact_ips):raise ValueError('undefined exact IP ID')
        if identity>=definition_start and identity not in new_references:new_references.append(identity)
        return exact_ips[identity]
    def single_ip(packed):
        if packed==2:return exact_ip(take('<H')[0])
        return endpoint(take('<B')[0]) if packed else take('<I')[0]
    def take(fmt):
        nonlocal pos
        size=struct.calcsize(fmt)
        if pos+size>len(raw): raise ValueError('truncated record at '+str(pos))
        row=struct.unpack_from(fmt,raw,pos);pos+=size;return row
    def varint():
        value=0
        for shift in range(0,70,7):
            byte=take('<B')[0]
            if shift==63 and byte>1: raise ValueError('u64 varint overflow')
            value|=(byte&127)<<shift
            if byte<128:
                if shift and byte==0: raise ValueError('noncanonical varint')
                return value
        raise ValueError('unterminated varint')
    def bins(maximum):
        n=take('<B')[0]
        if n==0 or n>maximum: raise ValueError('invalid history count')
        masks=take('<'+'B'*((n+7)//8)); codes=take('<'+'B'*n)
        if n%8 and masks[-1]>>(n%8): raise ValueError('noncanonical validity bitmap')
        result=[]
        for i,code in enumerate(codes):
            valid=bool(masks[i//8]&(1<<(i%8)))
            if not valid and code: raise ValueError('nonzero code in missing bin')
            result.append(code if valid else None)
        return result
    def compressed_bins():
        mode=take('<B')[0]
        if mode==0:return bins(20)
        if mode!=1:raise ValueError('invalid history compression mode')
        n=take('<B')[0]
        if not 1<=n<=20:raise ValueError('invalid compressed history count')
        result=[]
        while len(result)<n:
            count,valid,code=take('<BBB')
            if count==0 or len(result)+count>n or valid>1 or (not valid and code):raise ValueError('invalid history run')
            value=code if valid else None
            if result and result[-1]==value:raise ValueError('noncanonical adjacent history runs')
            result.extend([value]*count)
        return result
    while pos<len(raw):
        begin=pos;tag=take('<B')[0]
        definition_start=len(exact_ips);new_references=[];added=0
        if tag in (54,57):
            added=take('<H')[0]
            if not 1<=added<=2048-len(exact_ips):raise ValueError('invalid definition count')
            for _ in range(added):
                identity,ip=take('<HI') if tag==54 else (len(exact_ips),take('<I')[0])
                if identity!=len(exact_ips) or ip in exact_ids:raise ValueError('invalid or reused IP definition')
                exact_ids[ip]=identity;exact_ips.append(ip)
            tag=take('<B')[0]
            if tag not in (55,56):raise ValueError('definitions must precede an ID record')
        packed=2 if tag in (55,56) else 1 if tag in (52,53) else 0
        if tag in (52,55):tag=51
        elif tag in (53,56):tag=50
        if tag==51:
            subtype,sw,tick=take('<BBH');offset_ns=varint();n=take('<B')[0]
            if offset_ns>=100_000_000: raise ValueError('invalid cutoff offset')
            if tick>400 or subtype>19: raise ValueError('invalid run3 header')
            rows=[]
            if packed and subtype not in (0,1,6,7,10,14):raise ValueError('invalid dictionary record subtype')
            for _ in range(n):
                if subtype==0:
                    if packed==2:
                        v=int.from_bytes(bytes(take('<BBB')),'little')
                        rows.append((exact_ip((v>>2)&2047),exact_ip(v>>13),v&3))
                    elif packed:
                        flags=take('<B')[0]
                        if flags&0xc0:raise ValueError('invalid pair control flags')
                        rows.append((endpoint((flags>>2)&3),endpoint((flags>>4)&3),flags&3))
                    else:
                        row=take('<IIB')
                        if row[2]>3:raise ValueError('invalid pair class')
                        rows.append(row)
                elif subtype==10: rows.append((single_ip(packed),take('<H')[0]))
                elif subtype==14:
                    port,present=take('<HB')
                    if n>2 or port not in (101,102) or present not in (0,1) or any(row[0]==port for row in rows):raise ValueError('invalid camera reservation')
                    rows.append((port,single_ip(packed) if present else None))
                elif subtype in (1,6,7):
                    ip=single_ip(packed); rows.append((ip,)+tuple(varint() for _ in range(2 if subtype==1 else 1)))
                elif subtype in (2,3,4,13,15):
                    port=take('<H')[0];rows.append((port,)+tuple(varint() for _ in range(2 if subtype in (4,15) else 4)))
                elif subtype==16: rows.append(take('<H'))
                elif subtype==17: rows.append(take('<BIH'))
                else: rows.append(tuple(varint() for _ in range(1 if subtype in (12,19) else 3 if subtype==11 else 2 if subtype==9 else 4 if subtype in (8,18) else 10)))
            if subtype in (5,8,9,11,12,18,19) and n!=1: raise ValueError('invalid status row count')
            for row in rows:
                if subtype==0:learn_ip(row[0]);learn_ip(row[1])
                elif subtype in (1,6,7,10):learn_ip(row[0])
                elif subtype==14 and row[1] is not None:learn_ip(row[1])
            records.append((tag,(subtype,sw,tick,offset_ns),rows)); sizes['run3_'+str(subtype)]+=pos-begin
        elif tag==50:
            subtype=take('<B')[0]
            if packed and subtype not in ((4,5,6) if packed==2 else (4,5)):raise ValueError('invalid dictionary history subtype')
            if subtype==0:
                sw,identity,start,flags=take('<BHHB'); first=bins(20)
                if start+len(first)>400: raise ValueError('history beyond run')
                head=dict(subtype=subtype,switch=sw,id=identity,start=start,flags=flags,first=first)
            elif subtype in (4,5):
                sw=take('<B')[0];ip=single_ip(packed);flags=take('<B')[0];learn_ip(ip)
                first=bins(100) if subtype==4 else [None]*100
                second=bins(100) if subtype==4 else [None]*100
                head=dict(subtype=subtype,switch=sw,ip=ip,flags=flags,first=first,second=second)
            elif subtype==6:
                sw=take('<B')[0];ip=single_ip(packed);start,flags=take('<HB');first=bins(100);second=bins(100)
                if len(first)!=len(second) or start+len(first)>400:raise ValueError('invalid camera reference window')
                head=dict(subtype=subtype,switch=sw,ip=ip,start=start,flags=flags,first=first,second=second)
            elif subtype==7:
                sw,port,direction,cls,start,flags,total=take('<BHBBHBQ');first=compressed_bins()
                if direction>1 or cls>3 or start+len(first)>400 or (all(x is None for x in first) and total):raise ValueError('invalid class history')
                head=dict(subtype=subtype,switch=sw,port=port,direction=direction,cls=cls,start=start,flags=flags,total=total,first=first)
            elif subtype==3:
                sw,cutoff,selected,rejected,cam_selected,cam_rejected,flags=take('<BHHHHHB')
                head=dict(subtype=subtype,switch=sw,cutoff=cutoff,selected=selected,rejected=rejected,camera_selected=cam_selected,camera_rejected=cam_rejected,flags=flags)
            elif subtype==1:
                sw,port,peer,relevant=take('<BHBB');first=bins(100);second=bins(100)
                head=dict(subtype=subtype,switch=sw,port=port,peer=peer,relevant=relevant,first=first,second=second)
            elif subtype==2:
                sw,port,peer,peer_port,flags=take('<BHBHB');first=bins(100);second=bins(100)
                head=dict(subtype=subtype,switch=sw,port=port,peer=peer,peer_port=peer_port,flags=flags,first=first,second=second)
            else: raise ValueError('unknown history subtype')
            if head.get('flags',0)&~7: raise ValueError('invalid history flags')
            if subtype in (1,2,4) and (len(first)!=100 or len(second)!=100): raise ValueError('camera slice not100bins')
            records.append((tag,head,[]));sizes['fine_history']+=pos-begin
        else:
            if tag==26:
                result=dec.read_delta(raw,begin,last_latency)
                if result is None: raise ValueError('invalid latency delta')
                head,cells,pos=result;last_latency[head[0]]=cells
                records.append((12,head,cells));sizes['latency']+=pos-begin;continue
            if tag not in dec.HEAD: raise ValueError(f'unknown tag {tag} at {begin}')
            hf,cf=dec.HEAD[tag];head=take(hf);cells=[take(cf) for _ in range(head[-1])] if cf else []
            sizes[dec.NAMES[tag]]+=pos-begin
            if tag==12: last_latency[head[0]]=cells
            if tag==3:customers=cells
            if tag in dec.SHORT:
                tag,widen=dec.SHORT[tag];cells=[widen(c) for c in cells]
            records.append((tag,head,cells))
        if added and new_references!=list(range(definition_start,definition_start+added)):
            raise ValueError('unused or reordered IP definitions')
    return records,pos,sizes


def normalize_records(records):
    rows=[]
    for tag,head,cells in records:
        if tag==51:
            subtype,sw,tick,offset_ns=head
            for cell in cells:
                base=dict(switch=sw,cutoff_tick=tick,cutoff_ns=tick*100_000_000+offset_ns)
                if subtype==11:
                    rows.append(dict(kind='pair_coverage',**base,logged_bytes=cell[0],logged_rows=cell[1],omitted_rows=cell[2]))
                elif subtype==10:
                    rows.append(dict(kind='source_port',**base,src=cell[0],port=cell[1]))
                elif subtype==0:
                    rows.append(dict(kind='pair',switch=sw,src=cell[0],dst=cell[1],**{'class':cell[2]}))
                elif subtype==1:
                    rows.append(dict(kind='destination',switch=sw,dst=cell[0],packets=cell[1],bytes=cell[2],cutoff_ns=tick*100_000_000+offset_ns,start_ns=None,from_install_trace=True))
                elif subtype==2:
                    for direction,p,b in [('ingress',cell[1],cell[2]),('egress',cell[3],cell[4])]:
                        rows.append(dict(kind='basic',**base,port=cell[0],direction=direction,start_tick=0,packets=p,bytes=b))
                elif subtype in (3,13):
                    for direction,count in [('ingress',cell[1]),('egress',cell[2])]: rows.append(dict(kind='ports',**base,port=cell[0],direction=direction,nonzero=count))
                    rows.append(dict(kind='ttl',**base,port=cell[0],gt64=cell[3],gt66=cell[4],ttl_semantics='arrival' if subtype==13 else 'observed'))
                elif subtype==4:
                    rows.append(dict(kind='repeat_cumulative',**base,port=cell[0],equal=cell[1],below=cell[2]))
                elif subtype==14:
                    rows.append(dict(kind='camera_pin',**base,source_switch=6,port=cell[0],src=cell[1]))
                elif subtype==7:
                    rows.append(dict(kind='camera_selection',**base,src=cell[0],score=cell[1]))
                elif subtype==9:
                    if not 0<=cell[0]<=cell[1]<100_000_000:raise ValueError('invalid timing bounds')
                    rows.append(dict(kind='timing_bounds',**base,min_offset_ns=cell[0],max_offset_ns=cell[1]))
                elif subtype==8:
                    rows.append(dict(kind='selection_status',**base,candidates=cell[0],selected=cell[1],rejected=cell[2],collector_skipped=cell[3]))
                elif subtype==15:
                    for direction,value in [('ingress',cell[1]),('egress',cell[2])]:rows.append(dict(kind='acks',**base,port=cell[0],direction=direction,start_tick=0,packets=value))
                elif subtype==16:rows.append(dict(kind='manifest',**base,port=cell[0]))
                elif subtype==17:rows.append(dict(kind='counter_reset',**base,record_kind=cell[0],identity=cell[1],reset_tick=cell[2]))
                elif subtype==19:rows.append(dict(kind='dictionary_full',**base,limit=cell[0]))
                elif subtype==18:rows.append(dict(kind='summary_end',**base,freeze_tick=cell[0],queued=cell[1],written=cell[2],pending=cell[3]))
                elif subtype==5:
                    rows.append(dict(kind='status' ,**base,generation=cell[0],ips=cell[1],pairs=cell[2],full_attempts=cell[3],untracked_packets=cell[4],untracked_bytes=cell[5],unknown_packets=cell[6],unknown_bytes=cell[7],flags=cell[8],collector_skipped=cell[9]))
        elif tag==50:
            sw=head['switch'];subtype=head['subtype']
            if subtype==0:
                for offset,code in enumerate(head['first']): rows.append(dict(kind='fine',switch=sw,port=head['id'],**{'class':2},tick=head['start']+offset,valid=code is not None,code=code or 0,flags=head['flags']))
            elif subtype in (4,5):
                for key,observation in [('first','source_ip_emission'),('second','source_ip_offered_to_host')]:
                    for offset,code in enumerate(head[key]): rows.append(dict(kind='camera',switch=sw,src=head['ip'],tick=150+offset,valid=code is not None,code=code or 0,observation=observation,flags=head['flags']))
            elif subtype==6:
                for key,observation in [('first','source_ip_emission'),('second','source_ip_offered_to_host')]:
                    for offset,code in enumerate(head[key]):rows.append(dict(kind='camera_reference',switch=sw,src=head['ip'],tick=head['start']+offset,valid=code is not None,code=code or 0,observation=observation,flags=head['flags']))
            elif subtype==7:
                base=dict(switch=sw,port=head['port'],direction='ingress' if head['direction']==0 else 'egress',**{'class':head['cls']},flags=head['flags'])
                for offset,code in enumerate(head['first']):rows.append(dict(kind='sync',**base,tick=head['start']+offset,valid=code is not None,code=code or 0))
                rows.append(dict(kind='sync_total',**base,tick=head['start'],total=head['total'],validity=[code is not None for code in head['first']]))
            elif subtype==3: rows.append(dict(kind='history_end',**{k:v for k,v in head.items() if k!='subtype'}))
    return rows

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output',type=Path,default=ROOT/'runs/run3-validation')
    parser.add_argument('--run',nargs='+',default=[],help='case names or all; omission generates only')
    parser.add_argument('--audit-only',action='store_true',help='refresh completed captures with the current oracle; preserve prior audit and verify artifact hashes')
    parser.add_argument('--program',type=Path,default=ROOT/'examples/our_logger/target/wasm32-unknown-unknown/release/our_logger.wasm')
    parser.add_argument('--sim',type=Path,default=ROOT/'target/release/competitive_net_sim')
    parser.add_argument('--dump-tool',type=Path,default=ROOT/'target/release/simlog_dump')
    parser.add_argument('--load',type=float,default=1.0)
    parser.add_argument('--timeout',type=int,default=300)
    parser.add_argument('--fortnite-rule',choices=['quiet9','seconds'],default='quiet9',help='quiet9 is current; seconds audits historical pre-broadening programs')
    args=parser.parse_args(); args.output.mkdir(parents=True,exist_ok=True)
    cases=variants((ROOT/'worlds/truth-like/run1.toml').read_text())
    selected=list(cases) if args.run==['all'] else args.run
    if set(selected)-cases.keys(): parser.error('unknown cases')
    manifest=json.loads((args.output/'manifest.json').read_text()) if args.audit_only and (args.output/'manifest.json').exists() else {}
    for name,(world,description) in cases.items():
        path=args.output/(name+'.toml')
        if args.audit_only:
            if not path.exists():
                if name in selected:parser.error('audit-only world missing: '+str(path))
                continue
            world=path.read_text();cases[name]=(world,description)
        else:path.write_text(world)
        parsed=tomllib.loads(world)
        manifest[name]=dict(description=description,world_sha256=digest(path),apps=len(parsed['app']),switches=len(parsed['switch']),seed=parsed['world']['seed'],status='generated; execution pending')
    (args.output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    if not selected:
        print(f'Generated {len(cases)} controlled worlds in {args.output}'); return 0
    tool_hashes={}
    if args.audit_only:
        first=args.output/f'{selected[0]}-load{args.load}.audit.json'
        previous=json.loads(first.read_text())
        program_hash=previous['program_sha256']
        if not re.fullmatch('[0-9a-f]{64}',program_hash):parser.error('invalid recorded program hash')
        frozen=args.output/(program_hash+'.wasm')
        if digest(frozen)!=program_hash:parser.error('frozen program hash changed')
    else:
        program=args.program.read_bytes(); frozen=args.output/(hashlib.sha256(program).hexdigest()+'.wasm'); frozen.write_bytes(program)
        # A rebuild during a suite cannot silently change the running tools.
        for field,suffix in [('sim','.sim'),('dump_tool','.dump-tool')]:
            original=getattr(args,field);data=original.read_bytes()
            path=args.output/(hashlib.sha256(data).hexdigest()+suffix)
            path.write_bytes(data);path.chmod(0o755);setattr(args,field,path)
        tool_hashes=dict(sim_sha256=digest(args.sim),dump_tool_sha256=digest(args.dump_tool))
    harness_sha256=digest(Path(__file__))
    failed=False
    for name in selected:
        stem=args.output/f'{name}-load{args.load}'
        paths={suffix:Path(str(stem)+'.'+suffix) for suffix in ['team','simlog','dump','oracle.jsonl','out','audit.json','normalized.jsonl']}
        provenance=dict(program_sha256=digest(frozen),world_sha256=manifest[name]['world_sha256'],harness_sha256=harness_sha256,load=args.load,**tool_hashes)
        prior=None
        try:
            if args.audit_only:
                old_bytes=paths['audit.json'].read_bytes();prior=json.loads(old_bytes)
                if prior.get('program_sha256')!=provenance['program_sha256'] or prior.get('world_sha256')!=provenance['world_sha256'] or prior.get('team_sha256')!=digest(paths['team']):
                    raise ValueError('audit-only artifact hash mismatch or incomplete prior audit')
                previous_hash=hashlib.sha256(old_bytes).hexdigest()
                Path(str(stem)+'.audit-prior-'+previous_hash[:16]+'.json').write_bytes(old_bytes)
                provenance.update(sim_sha256=prior['sim_sha256'],dump_tool_sha256=prior['dump_tool_sha256'],prior_audit_sha256=previous_hash,prior_harness_sha256=prior.get('harness_sha256'),audit_refreshed=True)
            else:
                with paths['out'].open('w') as out:
                    subprocess.run([str(args.sim.resolve()),'run-world',str((args.output/(name+'.toml')).resolve()),'--program',str(frozen.resolve()),'--load-scale',str(args.load),'--team-log',str(paths['team']),'--log',str(paths['simlog'])],stdout=out,stderr=subprocess.STDOUT,check=True,timeout=args.timeout)
                for suffix,flag in [('dump','--host-traffic'),('oracle.jsonl','--run3-oracle')]:
                    with paths[suffix].open('w') as out:
                        subprocess.run([str(args.dump_tool.resolve()),str(paths['simlog']),flag],stdout=out,check=True,timeout=args.timeout)
            oracle=Oracle.read(paths['oracle.jsonl'],cases[name][0])
            report=dict(execution=prior.get('execution',{'note':'completed prior capture'}) if prior else {'simulator_exit':0,'trace_decode':'complete'},oracle=oracle.summary(),**provenance)
            records,used,by_kind=decode_records(paths['team'].read_bytes())
            report['aggregate']=truth.audit(paths['team'],paths['dump'],cases[name][0]) if not any(tag==51 for tag,_,_ in records) else {'status':'replaced by basic/destination oracle'}
            report['decoded_bytes']=used
            report['log_bytes']=paths['team'].stat().st_size
            report['bytes_by_kind']=dict(by_kind)
            report['integrity_errors']=[]
            if any(tag==51 and head[0] in (6,12) for tag,head,_ in records):report['integrity_errors'].append('network-only run3 control record leaked into team log')
            if used!=paths['team'].stat().st_size: report['integrity_errors'].append('incomplete decode')
            if paths['team'].stat().st_size>65535: report['integrity_errors'].append('log exceeds 65535 B')
            if by_kind.get('links',0): report['integrity_errors'].append('obsolete LINKS emitted')
            if not by_kind.get('latency',0): report['integrity_errors'].append('LATENCY absent')
            if re.search(r'OutOfFuel|out of fuel|panicked|timer.*(?:exceed|too large)|trap',paths['out'].read_text(),re.I): report['integrity_errors'].append('execution diagnostic requires inspection')
            # Never read leftover normalized output: it could belong to another
            # program/world. The decoder adapter must consume this exact log.
            rows=normalize_records(records)
            paths['normalized.jsonl'].write_text(''.join(json.dumps(row)+'\n' for row in rows))
            report['team_sha256']=digest(paths['team'])
            report['features']=audit_normalized(oracle,rows)
            pair_marks=[row for row in rows if row['kind']=='pair_coverage']
            if pair_marks:
                final=max(pair_marks,key=lambda row:row['cutoff_ns'])
                pair_rows=sum(row['kind']=='pair' for row in rows)
                if final['logged_rows']!=pair_rows or final['logged_bytes']!=by_kind.get('run3_0',0):
                    report['features']['errors'].append('pair coverage totals disagree with actual binary inventory bytes/rows')
            report['fortnite_rule']=args.fortnite_rule
            report['coverage']=audit_coverage(oracle,rows,args.fortnite_rule,require_camera_pins=name.startswith('camera-pinned-'))
            if report['coverage']['missing']: report['features']['pending'].append('final coverage')
            report['challenge']=audit_challenge(name,oracle,rows,cases[name][0])
            if report['challenge']['missing']:report['features']['pending'].append('challenge coverage')
            if not report['coverage']['expected_fine_sources'] and report['coverage']['all_history_ends'] and report['coverage']['reported_fine_selected']==0:
                report['features']['pending']=[kind for kind in report['features']['pending'] if kind!='fine']
                report['features']['fine_negative_control_verified']=not report['coverage']['fine_selection_unknown']
                report['features']['fine_selection_ambiguous']=bool(report['coverage']['fine_selection_unknown'])
            report['status']='fail' if report['integrity_errors'] or report['features']['errors'] else 'pending' if report['features']['pending'] else 'audited'
            failed |= report['status']!='audited'
        except (subprocess.SubprocessError, OSError, ValueError, KeyError) as error:
            report=dict(status='execution-or-audit-error',error=str(error),**provenance); failed=True
        paths['audit.json'].write_text(json.dumps(report,indent=2)+'\n')
        manifest[name].update(status=report['status'],audit=str(paths['audit.json']),program_sha256=report['program_sha256'],load=args.load)
        (args.output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
        print(name+': '+report['status'],flush=True)
    return int(failed)

if __name__=='__main__': sys.exit(main())
