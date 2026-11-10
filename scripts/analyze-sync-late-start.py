#!/usr/bin/env python3
"""Read original truth logs with matching decoders; never invent missing bins."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

ROOT=Path(__file__).resolve().parent.parent
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path)
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--decoder-root',type=Path,required=True)
    a=p.parse_args();out=ROOT/'runs/sync-late-start-validation';out.mkdir(parents=True,exist_ok=True)
    m=module('sync_legacy',ROOT/'scripts/traffic-vs-run1.py')
    raw=(ROOT/'runs/submit/run2/team.log').read_bytes()
    records,used,_=m.stress_check().decode(raw);assert used==len(raw)
    covered={h[1] for tag,h,_ in records if tag==18 and h[0]==1}
    assert covered==set(range(39)),sorted(covered)
    data={13:[0]*39,27:[0]*39}
    for tag,h,cells in m.filled(records):
        if tag==18 and h[0]==1:
            for cust,cls,packets,nbytes in cells:
                if cust in data and not cls&0x40 and cls&0x3f==1 and nbytes:
                    data[cust][h[1]]+=packets
    run2=dict(bytes=len(raw),decoded_bytes=used,sha256=hashlib.sha256(raw).hexdigest(),
              covered_seconds=sorted(covered),tcp_packets_by_customer=data,
              note='Reconstructed legacy one-second customer counters; not compatible 100ms source profiles.')
    decoder=a.decoder_root/'scripts/run3-validation.py'
    sys.path.insert(0,str(decoder.parent));dec=module('sync_fine',decoder)
    raw=(ROOT/'runs/submit/run3/team.log').read_bytes()
    records,used,_=dec.decode_records(raw);assert used==len(raw)
    rows=dec.normalize_records(records);profiles=[]
    for port in [101,102]:
        bins={r['tick']:dec.count_range(r['code']) for r in rows
              if r['kind']=='sync' and r['switch']==1 and r['port']==port
              and r['direction']=='ingress' and r['class']==1 and r['valid']}
        assert set(bins)==set(range(180,280))
        groups=[]
        for tick,(lo,hi) in sorted(bins.items()):
            if hi==0:continue
            assert lo>0,'Ambiguous activity'
            if not groups or tick!=groups[-1][-1]+1:groups.append([])
            groups[-1].append(tick)
        profiles.append(dict(port=port,covered_ticks=sorted(bins),bins=bins,
            bursts=[dict(start_tick=g[0],end_tick=g[-1]+1,
                         packets_lo=sum(bins[t][0] for t in g),packets_hi=sum(bins[t][1] for t in g),
                         truncated_at_end=g[-1]==279) for g in groups]))
    run3=dict(bytes=len(raw),decoded_bytes=used,sha256=hashlib.sha256(raw).hexdigest(),
              decoder_sha256=hashlib.sha256(decoder.read_bytes()).hexdigest(),profiles=profiles,
              note='100ms coverage only [18,28)s, port aggregates. Insufficient initial/tail coverage for a full detector pass.')
    result=dict(run2=run2,run3=run3)
    (out/'TRUTH.json').write_text(json.dumps(result,indent=2)+'\n')
    print('Run2:',run2['decoded_bytes'],'bytes decoded;',data)
    print('Run3:',run3['decoded_bytes'],'bytes decoded;',[(p['port'],p['bursts']) for p in profiles])
if __name__=='__main__':main()
