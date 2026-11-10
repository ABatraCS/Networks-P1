"""Audit Dropbox timing and loss from all three truth logs; no claim or detector.

python3 runs/submit/run3/dropbox-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
"""
import argparse
import collections
import csv
import hashlib
import importlib.util
import ipaddress
import json
from pathlib import Path
import sys

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
TARGETS = [(11, 100), (11, 102), (12, 106)]
PREFIXES = {'10.30.171.0/24', '10.6.79.0/24', '10.5.178.0/24'}


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_csv(name, rows):
    with (OUT / name).open('w') as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--decoder-root', required=True, type=Path)
    args = parser.parse_args()
    decoder = args.decoder_root / 'scripts/run3-validation.py'
    sys.path.insert(0, str(decoder.parent))
    new = module('dropbox_new', decoder)
    old = module('dropbox_old', ROOT / 'scripts/stress-check.py')
    result = {'inputs': {}, 'old_coverage': [], 'identities': [], 'endpoints': []}
    old_rows, old_raw = [], []
    pairs = []
    for run, folder in [(1, ROOT / 'submissions/run1'), (2, ROOT / 'runs/submit/run2')]:
        path = folder / 'team.log'
        records, used, _ = old.decode(path.read_bytes())
        assert used == path.stat().st_size
        result['inputs'][str(run)] = dict(bytes=used, sha256=sha(path))
        ranges = next(c for t, h, c in records if t == 3)
        ids = {i+1: str(ipaddress.ip_network(p)) for i, p in enumerate(ranges)
               if str(ipaddress.ip_network(p)) in PREFIXES}
        result['old_coverage'].append(dict(run=run, named_prefixes=list(ids.values()),
            unnamed_prefixes=sorted(PREFIXES-set(ids.values())),
            switch_seconds={str(sw): sorted({h[1] for t,h,c in records if t in (4,18) and h[0]==sw}) for sw in (11,12)}))
        explicit = {(h[0], h[1], c, k): (p, b) for t, h, cells in records
                    if t in (4, 18) for c, k, p, b in cells}
        for t,h,cells in records:
            if t not in (4,18):
                continue
            for cust,cls,packets,byte_count in cells:
                if cust in ids and h[0] == (12 if ids[cust]=='10.5.178.0/24' else 11):
                    old_raw.append(dict(run=run,prefix=ids[cust],switch=h[0],second=h[1],
                        packet_class=cls,packets=packets,bytes=byte_count))
        # Bit 128 distinguishes unnumbered/sequence-zero observations.
        # Sum disjoint ingress TCP classes 1 and 129 in downstream comparisons.
        for t, h, cells in old.filled(records):
            if t not in (4, 18):
                continue
            for cust, cls, packets, byte_count in cells:
                if cust not in ids or h[0] != (12 if ids[cust]=='10.5.178.0/24' else 11):
                    continue
                old_rows.append(dict(run=run, prefix=ids[cust], switch=h[0], second=h[1],
                    packet_class=cls, packets=packets, bytes=byte_count,
                    explicit_update=(h[0], h[1], cust, cls) in explicit))
        for t, h, cells in records:
            if t == 6:
                for src, dst in cells:
                    if any(ipaddress.ip_address(src) in ipaddress.ip_network(p) for p in PREFIXES):
                        pairs.append(dict(run=run, switch=h[0], second=h[1],
                            src=str(ipaddress.ip_address(src)), dst=str(ipaddress.ip_address(dst))))

    path = OUT.parent / 'team.log'
    records, used, _ = new.decode_records(path.read_bytes())
    assert used == path.stat().st_size
    rows = new.normalize_records(records)
    result['inputs']['3'] = dict(bytes=used, sha256=sha(path), records=len(records))
    basic, repeat, ack = {}, {}, {}
    for r in rows:
        kind = r['kind']
        if kind in ('basic', 'acks', 'repeat_cumulative'):
            key = r['switch'], r['port'], r.get('direction', ''), r['cutoff_tick']
            dest = basic if kind == 'basic' else ack if kind == 'acks' else repeat
            assert key not in dest or dest[key] == r
            dest[key] = r
    windows, seconds = [], []
    for sw, port in TARGETS:
        ips = sorted({r['src'] for r in rows if r['kind']=='source_port'
                      and (r['switch'], r['port'])==(sw, port)})
        source_pairs = [r for r in rows if r['kind']=='pair' and r['switch']==sw
                        and r['src'] in ips and r['src']!=r['dst']]
        result['identities'].append(dict(switch=sw, port=port,
            sources=[str(ipaddress.ip_address(ip)) for ip in ips],
            peers=[dict(dst=str(ipaddress.ip_address(r['dst'])), packet_class=r['class']) for r in source_pairs],
            fine_rows=sum(r['kind']=='fine' and r['switch']==sw and r['port']==port for r in rows),
            camera_valid_rows=sum(r['kind']=='camera' and r['switch']==sw and r['src'] in ips and r['valid'] for r in rows)))
        # The VM starts these counters at zero. No omitted initial repeat is treated as a measurement.
        prior = dict(cutoff_tick=0, cutoff_ns=0, equal=0, below=0)
        for r in sorted((r for k,r in repeat.items() if k[:2]==(sw,port)), key=lambda r:r['cutoff_tick']):
            seconds.append(dict(switch=sw, port=port, start_tick=prior['cutoff_tick'], end_tick=r['cutoff_tick'],
                start_ns=prior['cutoff_ns'], end_ns=r['cutoff_ns'], equal=r['equal']-prior['equal'], below=r['below']-prior['below']))
            prior = r
        for start in range(0, 360, 40):
            a, b = [basic[sw,port,'ingress',t] for t in (start,start+40)]
            ar = repeat.get((sw,port,'',start), dict(cutoff_ns=0,equal=0,below=0) if start==0 else None)
            br = repeat[sw,port,'',start+40]
            assert ar is not None
            data = (b['bytes']-a['bytes'])//1000
            assert (b['bytes']-a['bytes'])%1000 == 0
            reps = br['equal']+br['below']-ar['equal']-ar['below']
            assert 0 <= reps <= data
            windows.append(dict(switch=sw,port=port,start_s=start/10,end_s=(start+40)/10,
                data=data,repeats=reps,repeat_percent=100*reps/data if data else '',
                start_ns=a['cutoff_ns'],end_ns=b['cutoff_ns'],
                start_skew_ns=ar['cutoff_ns']-a['cutoff_ns'],end_skew_ns=br['cutoff_ns']-b['cutoff_ns']))
        peer_sw, peer_port = {(11,100):(12,101),(11,102):(12,102),(12,106):(13,102)}[sw,port]
        sent=basic[sw,port,'ingress',360]['bytes']//1000
        received=basic[peer_sw,peer_port,'egress',360]['bytes']//1000
        ack_sent=ack[peer_sw,peer_port,'ingress',360]['packets']
        ack_back=ack[sw,port,'egress',360]['packets']
        reps=repeat[sw,port,'',360]['equal']+repeat[sw,port,'',360]['below']
        result['endpoints'].append(dict(switch=sw,port=port,peer_switch=peer_sw,peer_port=peer_port,
            data_sent=sent,data_offered_at_peer=received,ack_sent=ack_sent,ack_back=ack_back,repeats=reps,
            forward_deficit=sent-received,reverse_deficit=ack_sent-ack_back,
            forward_percent=100*(sent-received)/sent,reverse_percent=100*(ack_sent-ack_back)/ack_sent,
            repeat_percent=100*reps/sent,roundtrip_attempt_deficit_percent=100*(sent-ack_back)/sent))
    result['switch_drop_coverage'] = {str(sw): dict(
        seconds=sorted({h[1] for t,h,c in records if t==8 and h[0]==sw}),
        customer=sum(cust for t,h,c in records if t==8 and h[0]==sw for p,cust,report in c),
        report=sum(report for t,h,c in records if t==8 and h[0]==sw for p,cust,report in c)) for sw in (11,12)}
    result['provenance'] = dict(script_sha256=sha(Path(__file__)), decoder=str(decoder),
        decoder_sha256=sha(decoder), old_decoder_sha256=sha(ROOT/'scripts/stress-check.py'),
        flow_sha256=sha(ROOT/'src/flow.rs'), names_sha256=sha(OUT.parent/'customers.txt'))
    write_csv('older-traffic.csv',old_rows)
    write_csv('older-explicit.csv',old_raw)
    write_csv('older-pairs.csv',pairs)
    write_csv('windows.csv',windows)
    write_csv('repeat-intervals.csv',seconds)
    (OUT/'summary.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result['endpoints'],indent=2))


if __name__=='__main__':
    main()
