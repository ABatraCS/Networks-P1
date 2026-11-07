#!/usr/bin/env python3
"""Extract candidate evidence from saved collector bytes, never packet-oracle events.

Requires the ignored replay captures listed below. Fixture addresses select the
known test subjects; they are not proposed hidden-run detector keys.
"""
import hashlib
import importlib.util
import ipaddress
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('run3', ROOT/'scripts/run3-validation.py')
suite = importlib.util.module_from_spec(spec)
spec.loader.exec_module(suite)
CAPTURES = {
    'flood': 'expanded-challenges/late-flood-load1.0',
    'echo': 'expanded-challenges/late-flood-echo-load1.0',
    'camera': 'run3-dictionary-v2/camera-pinned-competition-load1.0',
    'heavy': 'run3-dictionary-v2/heavy-mixed-load1.0',
}


def extract(name, stem):
    base = ROOT/'runs/local-run3'/stem
    raw = Path(str(base)+'.team').read_bytes()
    audit = json.loads(Path(str(base)+'.audit.json').read_text())
    assert hashlib.sha256(raw).hexdigest() == audit['team_sha256']
    records, used, _ = suite.decode_records(raw)
    assert used == len(raw)
    rows = suite.normalize_records(records)
    result = dict(capture=stem, program_sha256=audit['program_sha256'],
                  team_sha256=audit['team_sha256'], audit_status=audit['status'])
    if name in ('flood', 'echo'):
        result['source_ips'] = sorted(str(ipaddress.ip_address(ip)) for ip in {
            r['src'] for r in rows if r['kind']=='source_port' and
            r['switch']==0 and r['port']==101 and r['src']>>8==0x0afd00})
        result['pair_rows'] = sum(r['kind']=='pair' and r['switch']==0 and
                                 r['src']>>8==0x0afd00 and r['class']==2 and
                                 r['dst']==0x0afd0108 for r in rows)
        result['destination'] = '10.253.1.8'
        result['destination_series'] = [r for r in rows if r['kind']=='destination'
                                       and r['switch']==0 and r['dst']==0x0afd0108]
        result['basic_series'] = [r for r in rows if r['kind']=='basic' and
                                  r['switch']==0 and r['port']==101 and r['direction']=='ingress']
        result['last_repeats'] = [r for r in rows if r['kind']=='repeat_cumulative'
                                   and r['switch']==0 and r['port']==101][-1]
    if name=='camera':
        result['cameras'] = []
        for pin in [r for r in rows if r['kind']=='camera_pin']:
            camera = dict(port=pin['port'], ip=str(ipaddress.ip_address(pin['src'])))
            for observation in ('source_ip_emission','source_ip_offered_to_host'):
                series = [r for r in rows if r['kind']=='camera' and r['src']==pin['src']
                          and r['observation']==observation and r['valid']]
                bounds = [suite.count_range(r['code']) for r in series]
                assert all(high is not None for low, high in bounds)
                camera[observation] = dict(valid_bins=len(series),
                    packets_lower=sum(low for low, high in bounds),
                    packets_upper=sum(high for low, high in bounds))
            result['cameras'].append(camera)
        result['s6_port2_drops_15_25'] = [dict(second=h[1], customer=c[1], report=c[2])
            for tag,h,cells in records if tag==8 and h[0]==6 and 15<=h[1]<25
            for c in cells if c[0]==2]
    if name=='heavy':
        fine = sorted((r for r in rows if r['kind']=='fine'), key=lambda r:r['tick'])
        result['fine_series'] = sorted(set((r['switch'],r['port']) for r in fine))
        result['valid_fine_bins'] = sum(r['valid'] for r in fine)
        quiet = []
        for r in fine:
            if r['valid'] and r['code']==0:
                if quiet and quiet[-1][1]==r['tick']: quiet[-1][1] += 1
                else: quiet.append([r['tick'],r['tick']+1])
        result['quiet_tick_ranges'] = quiet
        result['high_ttl_rows'] = [r for r in rows if r['kind']=='ttl' and (r['gt64'] or r['gt66'])]
        result['nonzero_transport_rows'] = [r for r in rows if r['kind']=='ports' and r['nonzero']]
        for label,sw,port in [('sync_a',1,101),('sync_b',1,102),('vault',3,102),('steam',7,102)]:
            result[label] = dict(basic_series=[r for r in rows if r['kind']=='basic' and r['switch']==sw
                and r['port']==port and r['direction']=='ingress'],
                last_repeats=[r for r in rows if r['kind']=='repeat_cumulative' and r['switch']==sw and r['port']==port][-1:])
    return result


if __name__=='__main__':
    print(json.dumps({name: extract(name, stem) for name,stem in CAPTURES.items()}, indent=2))
