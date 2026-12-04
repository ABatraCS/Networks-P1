"""W1 R7 sell sweep: cfsim runs that keep our AS's replay on every seed, then microwave link load.

Usage (from the repo root):
  JOBS=5 python3 tools/cfsim/sell_sweep.py 1,2,3 tools/cfsim/overlays/w1r7-sell-*.json   # runs + money
  python3 tools/cfsim/sell_sweep.py --parse                                              # microwave load

Per overlay label it writes target/cfsim-runs/w1r7-sell/<label>.json (per seed: cfsim money lines,
Mb per neighbour from the readings [us->x bytes, on time, x->us bytes, on time]) and, per run,
seedN/mw.json from as-5.simlog: Mb each way on our microwave link (hub 52 <-> switch 55;
replay bytes x 1/mb_scale = real Mb), share of 100 ms bins at >= 95% of capacity, queue-full drops
at switches 55 (inbound) and 52 (outbound upper bound), and Mb per src>dst AS. Other ASes' replays are deleted after each run.
Variant wasms: tools/cfsim/wasm/r7-sell-*.wasm, built from the R7 snapshot with A4_SIGNED_LIST
(see a4-notes/counterfactual-sim.md, "W1 Round 7 sales").
"""
import sys, json, os, subprocess, glob, concurrent.futures as cf
from collections import defaultdict
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, ROOT + '/tools/cfsim')
import cfsim

TR=ROOT+'/tools/a4_replay/target/release/a4_traffic'
SCALE=10.0  # 1/mb_scale
OUTROOT = ROOT + '/target/cfsim-runs/w1r7-sell'
US = 5

def one(a, seed, tag):
    d = f'{cfsim.OUT}/{tag}/seed{seed}'
    if os.path.exists(f'{d}/done.json'):
        return json.load(open(f'{d}/done.json'))
    r = cfsim.run_once(a, seed, tag, team_logs=True)
    r['money'] = cfsim.money(a, r)
    for p in glob.glob(f'{r["dir"]}/logs/as-*'):
        if not p.endswith(f'as-{US}.simlog') and not p.endswith(f'as-{US}.log'):
            os.remove(p)
    out = {'seed': seed, 'money': r['money'], 'readings_pairs': {}}
    # Mb (bytes, on_time) per neighbour, both directions
    t = defaultdict(lambda: [0, 0, 0, 0])
    for x in r['readings']:
        if x['from'] == US: t[x['to']][0] += x['bytes']; t[x['to']][1] += x['on_time']
        elif x['to'] == US: t[x['from']][2] += x['bytes']; t[x['from']][3] += x['on_time']
    out['readings_pairs'] = {k: [v / cfsim.BYTES_PER_MB for v in vs] for k, vs in t.items()}
    json.dump(out, open(f'{d}/done.json', 'w'))
    return out

def parse(d):
    out=f'{d}/mw.json'
    if os.path.exists(out): return json.load(open(out))
    jl=f'{d}/as5-traffic.jsonl'
    subprocess.run([TR,'--replay',f'{d}/logs/as-5.simlog','--out',jl],check=True,capture_output=True)
    links={}; pk={}; eg=[]; dap=[]
    for line in open(jl):
        f=json.loads(line); ev=f.get('event')
        if not isinstance(ev,dict): continue
        (k,v),=ev.items()
        if k=='LinkAdded': links[v['id']]=v
        elif k=='PacketIngress':
            p=v['packet']; pk.setdefault(p['id'],(p['ip_src']>>16&255,p['ip_dst']>>16&255))
        elif k=='PacketEgress': eg.append((f['at_ns'],v['switch'],v['link'],v['packet_id'],v['size_bytes']))
        elif k=='PacketDropped' and v.get('reason')=='QueueFull' and isinstance(v.get('at'),dict) and v['at'].get('Switch') in (52,55):
            dap.append((v['at']['Switch'],v['packet_id']))
    ep=lambda e: e.get('Switch') if isinstance(e,dict) else e
    L=[i for i,l in links.items() if {ep(l['a']),ep(l['b'])}=={52,55}][0]; l=links[L]
    port={ep(l['a']):l['a_port'], ep(l['b']):l['b_port']}
    cap=l['config']['bandwidth_bps']/8
    tot={52:0,55:0}; pairs=defaultdict(float); bins=defaultdict(lambda:[0,0])
    for t,sw,link,pid,sz in eg:
        if link!=L: continue
        tot[sw]+=sz; bins[t//100_000_000][0 if sw==52 else 1]+=sz
        s=pk.get(pid,('?','?')); pairs[f'{s[0]}>{s[1]}']+=sz*SCALE/125000
    # Queue-full drops at the microwave's two ends. Switch 55's other ports are the far ports (4x the
    # microwave's capacity), so its drops are the inbound microwave queue; switch 52 also queues for the
    # crossing, the IXP and access links, so its count is an upper bound for the outbound queue.
    drops={'out':0,'in':0}; dpairs=defaultdict(float)
    for sw,pid in dap:
        drops['out' if sw==52 else 'in']+=1
        s_=pk.get(pid,('?','?')); dpairs[f'{s_[0]}>{s_[1]}@{sw}']+=SCALE*1000/125000
    ut={dn:sorted(b[i]/(cap*0.1) for b in bins.values()) for i,dn in ((0,'out'),(1,'in'))}
    r={'mb_out':tot[52]*SCALE/125000,'mb_in':tot[55]*SCALE/125000,
       'util_mean_out':tot[52]/10/cap,'util_mean_in':tot[55]/10/cap,
       'bins_ge95_out':sum(x>=.95 for x in ut['out']),'bins_ge95_in':sum(x>=.95 for x in ut['in']),'nbins':len(bins),
       'drops_pkts_out':drops['out'],'drops_pkts_in':drops['in'],'drops_mb_out':drops['out']*SCALE*1000/125000,'drops_mb_in':drops['in']*SCALE*1000/125000,'drop_pairs':dict(sorted(dpairs.items(),key=lambda kv:-kv[1])[:10]),
       'pairs_mb':dict(sorted(pairs.items(),key=lambda kv:-kv[1]))}
    os.remove(jl); json.dump(r,open(out,'w')); return r
def parse_all():
    import concurrent.futures as cf
    ds=sorted(glob.glob(ROOT+'/target/cfsim-runs/w1r7-sell/*/seed*'))
    with cf.ThreadPoolExecutor(6) as ex: list(ex.map(parse,ds))
    print(len(ds))


def main():
    if sys.argv[1:] == ['--parse']:
        return parse_all()
    base = json.load(open(ROOT + '/tools/cfsim/assumptions/w1-r7.json'))
    seeds = [int(s) for s in sys.argv[1].split(',')]
    jobs = int(os.environ.get('JOBS', '4'))
    tasks = []
    for ovp in sys.argv[2:]:
        o = json.load(open(ovp))
        a = cfsim.apply_overlay(base, o)
        tag = 'w1r7-sell/' + o['label']
        for s in seeds:
            tasks.append((o['label'], a, s, tag))
    res = defaultdict(list)
    with cf.ThreadPoolExecutor(max_workers=jobs) as ex:
        futs = {ex.submit(one, a, s, tag): lab for lab, a, s, tag in tasks}
        for f in cf.as_completed(futs):
            res[futs[f]].append(f.result())
            print('done', futs[f], file=sys.stderr, flush=True)
    os.makedirs(OUTROOT, exist_ok=True)
    for lab, rs in res.items():
        rs.sort(key=lambda r: r['seed'])
        json.dump(rs, open(f'{OUTROOT}/{lab}.json', 'w'), indent=1)

if __name__ == '__main__':
    main()
