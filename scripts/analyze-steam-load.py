#!/usr/bin/env python3
"""Re-read all three truth logs; route host traffic onto Steam's shared link.

Run1/2 link counters are direct observations. Run3 is a reconstruction using
run2's observed route membership plus run3's exact cumulative host counters.
"""
import argparse,csv,hashlib,importlib.util,ipaddress,json,sys
from collections import defaultdict
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
OUT=ROOT/'runs/submit/run3/steam-load-analysis'

def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path)
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def csv_write(name,rows):
    with (OUT/name).open('w')as f:
        w=csv.DictWriter(f,fieldnames=list(rows[0]),lineterminator='\n');w.writeheader();w.writerows(rows)
def span(values):return dict(min=min(values),max=max(values)) if values else None
def low(sec):return sec%16<12

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--decoder-root',type=Path,required=True);args=ap.parse_args()
    old=module('old',ROOT/'scripts/stress-check.py')
    sys.path.insert(0,str(args.decoder_root/'scripts'))
    decoder=args.decoder_root/'scripts/run3-validation.py';new=module('new',decoder)
    OUT.mkdir(parents=True,exist_ok=True)
    labels=[]
    for line in (ROOT/'runs/submit/run3/customers.txt').read_text().splitlines():
        prefix,name=line.split(None,1);labels.append((ipaddress.ip_network(prefix),name))
    labels.sort(key=lambda n:-n[0].prefixlen)
    def owner(addr):return next(((str(net),name) for net,name in labels if ipaddress.ip_address(addr)in net),('unknown','unknown'))
    summary={'runs':{},'assumptions':['Run3 uses the source/destination membership observed in run2; run3 did not log routes.','Host sums include all observed packet classes. Packet/control overhead and unobserved transit are not added to the run3 estimate.','Four-second averages do not establish every one-second interval or exclude subsecond congestion.']}
    all_links=[];route_evidence=[]
    for run,folder in [(1,ROOT/'submissions/run1'),(2,ROOT/'runs/submit/run2')]:
        raw=(folder/'team.log').read_bytes();records,used,_=old.decode(raw);assert used==len(raw)
        ranges=next(c for t,h,c in records if t==3)
        def cid_for(ip):
            candidates=[(length,i+1) for i,(addr,length)in enumerate(ranges)if ipaddress.ip_address(ip)in ipaddress.ip_network((addr,length))]
            return max(candidates)[1] if candidates else 0
        capacities={(h[0],p):kbps*1000 for t,h,c in records if t==7 for p,kbps in c}
        links={(h[0],p,h[1]):b for t,h,c in records if t==9 for p,b in c}
        faces={(h[0],cell[0]):cell[1] for t,h,c in records if t in (5,12) for cell in c}
        assert faces[7,3]==12 and faces[12,0]==7
        hist=defaultdict(dict)
        for t,h,c in records:
            if t==10:
                for cust,direction,bits in c:hist[h[0],cust,direction][h[1]]=bits
        # Route bits 1..4 encode inter-switch ports 0..3, not bits 0..3.
        selected={cust for (sw,cust,d),histories in hist.items() if sw==7 and d==0 and any(bits&(1<<(3+1)) for bits in histories.values())}
        inbound={cust for (sw,cust,d),histories in hist.items() if sw==12 and d==1 and any(bits&(1<<(0+1)) for bits in histories.values())}
        traffic=defaultdict(int);coverage=defaultdict(set)
        for t,h,c in old.filled(records):
            if t in (4,18):
                coverage[h[0]].add(h[1])
                for cust,cls,n,b in c:
                    if not cls&64 and (cls&63)<=3:traffic[h[0],cust,h[1]]+=b
        peer_ips={dst for t,h,c in records if t==6 for src,dst in c if src!=dst and cid_for(src) in selected and cid_for(src)!=0}
        peer_cids={cid_for(ip) for ip in peer_ips}-{0}
        if run==2:
            assert selected==inbound and len(selected)==3 and 0 not in selected
            selected_prefixes={str(ipaddress.ip_network(ranges[c-1])) for c in selected}
            selected_peer_prefixes={owner(ip)[0]for ip in peer_ips}
            assert len(selected_peer_prefixes)==3
            for (sw,cust,d),histories in sorted(hist.items()):
                if sw in (7,12) and cust in selected:
                    route_evidence.append(dict(switch=sw,customer=cust,prefix=str(ipaddress.ip_network(ranges[cust-1])),name=owner(ranges[cust-1][0])[1],direction=d,entries=[dict(second=s,bits=b)for s,b in sorted(histories.items())]))
        for sec in range(39):
            row=dict(run=run,second=sec,phase='low'if low(sec)else'high')
            for title,sw,port in [('forward',12,0),('reverse',7,3)]:
                b=links.get((sw,port,sec));row[title+'_mbps']=None if b is None else b*8/1e6
            row['all_S7_hosts_mbps']=sum(b for (sw,c,ss),b in traffic.items()if sw==7 and ss==sec)*8/1e6 if sec in coverage[7]else None
            row['all_S12_hosts_mbps']=sum(b for (sw,c,ss),b in traffic.items()if sw==12 and ss==sec)*8/1e6 if sec in coverage[12]else None
            row['selected_S7_sources_mbps']=sum(traffic[7,c,sec]for c in selected)*8/1e6 if run==2 and sec in coverage[7]else None
            row['selected_S12_peers_mbps']=sum(traffic[12,c,sec]for c in peer_cids)*8/1e6 if run==2 and sec in coverage[12]else None
            row['unattributed_S12_hosts_mbps']=traffic[12,0,sec]*8/1e6 if sec in coverage[12]else None
            all_links.append(row)
        these=[r for r in all_links if r['run']==run];lows=[r for r in these if r['phase']=='low']
        summary['runs'][str(run)]=dict(bytes=len(raw),decoded_bytes=used,sha256=hashlib.sha256(raw).hexdigest(),
            forward_low_mbps=span([r['forward_mbps']for r in lows if r['forward_mbps']is not None]),reverse_low_mbps=span([r['reverse_mbps']for r in lows if r['reverse_mbps']is not None]),
            forward_high_mbps=span([r['forward_mbps']for r in these if r['phase']=='high'and r['forward_mbps']is not None]),
            missing_forward_seconds=[r['second']for r in these if r['forward_mbps']is None],missing_reverse_seconds=[r['second']for r in these if r['reverse_mbps']is None],
            path_capacity_bps={f'S{sw}p{p}':capacities[sw,p]for sw,p in [(7,3),(12,0)]},
            reported_path_drops=[dict(switch=h[0],second=h[1],port=p,customer=x,report=y)for t,h,c in records if t==8 for p,x,y in c if(h[0],p)in[(7,3),(12,0)]and(x or y)],
            individual_Steam_rates_available=run==2)
        if run==2:
            summary['runs']['2']['reconstruction_max_abs_error_mbps']={d:max(abs(r[d+'_mbps']-r[model])for r in these if r[d+'_mbps']is not None and r[model]is not None)for d,model in [('forward','selected_S7_sources_mbps'),('reverse','selected_S12_peers_mbps')]}
            summary['runs']['2']['reconstruction_note']='Reverse host reconstruction omits unattributed customer-0 traffic. Use the direct link counter for run2 load; do not assign the residual to a named flow.'
    csv_write('run1-run2-link-seconds.csv',all_links)
    raw=(ROOT/'runs/submit/run3/team.log').read_bytes();records,used,_=new.decode_records(raw);assert used==len(raw);rows=new.normalize_records(records)
    path_ports=[(7,3),(7,107),(12,0),(12,105)]
    capacities={(h[0],p):kbps*1000 for t,h,c in records if t==7 for p,kbps in c}
    assert all(capacities[port]==10_000_000 for port in path_ports)
    mappings=defaultdict(set);basic={};ips=defaultdict(set)
    for r in rows:
        if r['kind']=='source_port':mappings[r['switch'],r['port']].add(owner(r['src']));ips[r['switch'],r['port']].add(r['src'])
        if r['kind']=='basic':
            key=(r['switch'],r['port'],r['direction'],r['cutoff_tick'])
            if key in basic:assert basic[key]==r
            basic[key]=r
    selected_ports={p for (sw,p),owners in mappings.items()if sw==7 and any(net in selected_prefixes for net,n in owners)}
    peer_ports={p for (sw,p),owners in mappings.items()if sw==12 and any(net in selected_peer_prefixes for net,n in owners)}
    assert selected_ports=={104,107,109} and peer_ports=={100,104,105}
    host_rows=[];host_windows={};inventory=[]
    for sw in [7,12]:
        for port in sorted({p for s,p,d,t in basic if s==sw}):
            names='; '.join(sorted(n for net,n in mappings[sw,port]))or'unmapped (zero sent bytes)'
            selected=(sw==7 and port in selected_ports)or(sw==12 and port in peer_ports)
            peers=sorted({owner(dst)[1] for r in rows if r['kind']=='pair' for src,dst in [(r['src'],r['dst'])] if src!=dst and owner(src)in mappings[sw,port]})
            for start in range(0,360,40):
                row=dict(switch=sw,port=port,names=names,start_s=start/10,end_s=(start+40)/10,selected_for_link=selected)
                for direction in ['ingress','egress']:
                    a=basic[sw,port,direction,start];b=basic[sw,port,direction,start+40]
                    delta=b['bytes']-a['bytes'];assert delta>=0
                    # Use actual sample duration, retaining the original cutoff times.
                    row[direction+'_bytes']=delta;row[direction+'_mbps']=delta*8000/(b['cutoff_ns']-a['cutoff_ns'])
                    row[direction+'_start_ns']=a['cutoff_ns'];row[direction+'_end_ns']=b['cutoff_ns']
                host_rows.append(row);host_windows[sw,port,start]=row
            inventory.append(dict(switch=sw,port=port,names=names,selected=selected,observed_peer_names=peers,
                prefix=list(sorted(net for net,n in mappings[sw,port])),bytes_sent=basic[sw,port,'ingress',360]['bytes']))
    csv_write('run3-all-hosts.csv',host_rows)
    windows=[]
    for start in range(0,360,40):
        def total(sw,ports,d):return sum(host_windows[sw,p,start][d+'_mbps']for p in ports)
        a=host_windows[7,107,start];b=host_windows[12,105,start]
        row=dict(start_s=start/10,end_s=(start+40)/10,phase='low'if low(start//10)else'high',
            steam_mbps=a['ingress_mbps'],amazon1_mbps=host_windows[7,104,start]['ingress_mbps'],amazon2_mbps=host_windows[7,109,start]['ingress_mbps'],
            forward_mbps=total(7,selected_ports,'ingress'),forward_far_host_mbps=total(12,peer_ports,'egress'),
            reverse_mbps=total(12,peer_ports,'ingress'),reverse_far_host_mbps=total(7,selected_ports,'egress'),
            all_S7_hosts_mbps=total(7,{p for s,p,d,t in basic if s==7},'ingress'),all_S12_hosts_mbps=total(12,{p for s,p,d,t in basic if s==12},'ingress'),
            steam_host_reverse_mbps=a['egress_mbps'],peer_host_forward_mbps=b['egress_mbps'],peer_host_reverse_mbps=b['ingress_mbps'])
        windows.append(row)
    csv_write('run3-link-windows.csv',windows)
    lows=[w for w in windows if w['phase']=='low']
    # Derive all candidate route members from raw run2 records; no configured worlds.
    summary['route_membership_from_run2']=route_evidence
    summary['run3_host_inventory']=inventory
    summary['runs']['3']=dict(bytes=len(raw),decoded_bytes=used,sha256=hashlib.sha256(raw).hexdigest(),
        path_capacity_bps={f'S{sw}p{p}':capacities[sw,p]for sw,p in path_ports},
        forward_low_mbps=span([w['forward_mbps']for w in lows]),reverse_low_mbps=span([w['reverse_mbps']for w in lows]),
        forward_low_both_end_sums_mbps=span([w[k]for w in lows for k in ['forward_mbps','forward_far_host_mbps']]),
        reverse_low_both_end_sums_mbps=span([w[k]for w in lows for k in ['reverse_mbps','reverse_far_host_mbps']]),
        host_forward_low_mbps=span([w[k]for w in lows for k in ['steam_mbps','peer_host_forward_mbps']]),
        host_reverse_low_mbps=span([w[k]for w in lows for k in ['steam_host_reverse_mbps','peer_host_reverse_mbps']]),
        low_windows_below_70pct=sum(max(w[k]for k in ['forward_mbps','forward_far_host_mbps','reverse_mbps','reverse_far_host_mbps','steam_mbps','steam_host_reverse_mbps','peer_host_forward_mbps','peer_host_reverse_mbps'])<=7 for w in lows),
        forward_model_endpoint_max_abs_error_mbps=max(abs(w['forward_mbps']-w['forward_far_host_mbps'])for w in windows),
        note='Route-based estimate from all 19 host-port counters at S7/S12; seven low four-second windows. Conditional on run2 route membership continuing in run3.')
    summary['provenance']=dict(decoder_path=str(decoder),decoder_sha256=digest(decoder),old_decoder_sha256=digest(ROOT/'scripts/stress-check.py'),script_sha256=digest(Path(__file__)))
    (OUT/'SUMMARY.json').write_text(json.dumps(summary,indent=2)+'\n')
    print(json.dumps(summary['runs'],indent=2))
if __name__=='__main__':main()
