#!/usr/bin/env python3
"""Observed exact endpoint IPs in old truth logs; deliberately a lower bound.

Usage: python3 scripts/run3-ip-capacity.py runs/submit/run1/team.log runs/submit/run2/team.log
No /24 is expanded into invented hosts. PAIRS includes both endpoints at the
reporting switch; traffic maps add only explicitly recorded /32 identities.
"""
import argparse
import hashlib
import importlib.util
import json
from collections import defaultdict
from pathlib import Path

spec=importlib.util.spec_from_file_location('decoder',Path(__file__).with_name('stress-check.py'))
decoder=importlib.util.module_from_spec(spec);spec.loader.exec_module(decoder)

def audit(path):
    raw=path.read_bytes();records,used,_=decoder.decode(raw)
    if used!=len(raw):raise ValueError(f'{path}: incomplete decode {used}/{len(raw)}')
    ranges={};pairs=defaultdict(set);seen=defaultdict(set)
    for tag,head,cells in records:
        if tag==3:ranges.update({i+1:r for i,r in enumerate(cells)})
        elif tag==31:ranges.update({head[0]+i:r for i,r in enumerate(cells)})
        elif tag==6:
            for src,dst in cells:
                pairs[head[0]].update((src,dst));seen[head[0]].update((src,dst))
        elif tag==17:
            for port,ip in cells:seen[head[0]].add(ip)
        elif tag==30:
            for ip,prefix,*_ in cells:
                if prefix==32:seen[head[0]].add(ip)
        elif tag==32:
            for identity,*_ in cells:
                if identity in ranges and ranges[identity][1]==32:seen[head[0]].add(ranges[identity][0])
    return dict(source=f'{path.parent.name}/{path.name}',sha256=hashlib.sha256(raw).hexdigest(),bytes=len(raw),decoded_bytes=used,
                semantics='observed exact endpoint identities, lower bounds; missing identities and transit-only visibility are not reconstructed',
                global_distinct_ips=len(set().union(*seen.values())),
                switches=[dict(switch=sw,pair_endpoint_ips=len(pairs[sw]),all_exact_observed_ips=len(seen[sw])) for sw in range(15)])

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('logs',type=Path,nargs='+')
    args=parser.parse_args();print(json.dumps([audit(p) for p in args.logs],indent=2))
