"""Analyze decoded run3 bounds; independently decode legacy run1/run2 logs.

Run from any directory: MPLCONFIGDIR=/tmp/mpl-cache python3 <this file>
First generate bins.csv using extract.rs and the decoder at commit 3dfcac1.
"""
from pathlib import Path
import collections
import csv
import hashlib
import json
import runpy
import numpy as np
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

OUT = Path(__file__).resolve().parent
ROOT = OUT.parents[3]
rows = list(csv.DictReader((OUT / 'bins.csv').open()))
assert len(rows) == 200
assert {(r['switch'], r['port']) for r in rows} == {('2', '103')}
bins = {}
for r in rows:
    tick = int(r['tick'])
    assert tick not in bins, 'Duplicate history bin'
    assert r['lower'] and r['upper'], 'Missing observation'
    bins[tick] = (int(r['lower']), int(r['upper']))
assert set(bins) == set(range(200))
lo = np.array([bins[i][0] for i in range(200)])
hi = np.array([bins[i][1] for i in range(200)])
assert np.all(lo <= hi)
sec_lo, sec_hi = lo.reshape(20, 10).sum(1), hi.reshape(20, 10).sum(1)
cycles = []
for start in range(0, 200, 50):
    z = lo[start:start+50] == 0
    assert np.all(z[:11]) and not np.any(z[11:])
    assert np.all(hi[start:start+11] == 0)
    cycles.append(dict(start_seconds=start/10,
        zero_bin_interval=[start/10, (start+11)/10],
        first_active_bin=list(bins[start+11]), peak_bin=list(bins[start+12]),
        cycle_packets=[int(lo[start:start+50].sum()), int(hi[start:start+50].sum())]))
normal = np.array([bins[i][0] for i in range(200) if i % 50 >= 13])
assert all(bins[i][0] == bins[i][1] for i in range(200) if i % 50 >= 13)

decoder = runpy.run_path(str(ROOT / 'scripts/stress-check.py'))
legacy = {}
for run in (1, 2):
    path = ROOT / f'runs/submit/run{run}/team.log'
    data = path.read_bytes()
    raw, consumed, _ = decoder['decode'](data)
    assert consumed == len(data)
    coverage = {h[1] for tag, h, _ in raw if tag in (4, 18) and h[0] == 2}
    assert coverage >= set(range(39))
    customers = next(cs for tag, h, cs in raw if tag == 3)
    # Exact /32 lookup, independently of the current name table.
    target = (int.from_bytes(bytes([10,42,152,200]), 'big'), 32)
    cid = customers.index(target) + 1 if target in customers else None
    values = [0] * 39
    for tag, h, cells in decoder['filled'](raw):
        if tag not in (4,18) or h[0] != 2 or h[1] not in range(39):
            continue
        for c, cls, packets, size in cells:
            if (cls & 63) == 2 and not (cls & 64) and (cid is None or c == cid):
                values[h[1]] += packets
    legacy[run] = dict(bytes=len(data), decoded=consumed,
        sha256=hashlib.sha256(data).hexdigest(), customer=cid,
        scope='S2 aggregate UDP ingress' if cid is None else 'Fortnite player /32 UDP ingress',
        packets_per_second=values)

with (OUT / 'seconds.csv').open('w') as f:
    w = csv.writer(f)
    w.writerow(['second','run1_S2_aggregate','run2_player','run3_lower','run3_upper'])
    for i in range(20):
        w.writerow([i,legacy[1]['packets_per_second'][i],legacy[2]['packets_per_second'][i],sec_lo[i],sec_hi[i]])
summary = dict(run3_sha256=hashlib.sha256((OUT.parent/'team.log').read_bytes()).hexdigest(),
    covered_bins=200, missing_bins=0, duplicate_bins=0,
    history_seconds=[0,20], cycles=cycles,
    normal_bin_histogram=dict(collections.Counter(map(int,normal))),
    normal_mean_packets_per_second=float(normal.mean()*10),
    legacy=legacy)
(OUT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')

plt.rcParams.update({'font.family':'DejaVu Sans','font.size':11,
    'axes.spines.top':False,'axes.spines.right':False})
fig, axes = plt.subplots(3,1,figsize=(12,10),gridspec_kw={'height_ratios':[1,1.1,1.3]})
fig.suptitle('Fortnite: a brief catch-up spike hidden inside the “double” second',
             fontsize=17,fontweight='bold',y=.98)
a=axes[0]
x=np.arange(20)
old=np.array(legacy[2]['packets_per_second'][:20])/47
a.bar(x+.05,old,width=.38,align='edge',color='#8793a0',label='Run2: 1 s counts / 47 packets')
a.bar(x+.48,sec_lo/56,width=.38,align='edge',color='#267db3',label='Run3: 1 s counts / 56 packets')
a.bar(x+.48,(sec_hi-sec_lo)/56,bottom=sec_lo/56,width=.38,align='edge',color='#a7d9f5')
a.set(title='At one second: the familiar zero / double / normal pattern',ylabel='Multiple of ordinary\n1 s packet count',xlim=(0,20),ylim=(0,2.7))
a.set_xticks(range(0,21,5)); a.legend(loc='upper right',fontsize=9,ncol=2,frameon=False)

a=axes[1]; t=np.arange(200)/10
a.bar(t,lo,width=.09,align='edge',color='#267db3')
a.bar(t,hi-lo,bottom=lo,width=.09,align='edge',color='#9dd9f7',label='Count-code uncertainty')
for start in (0,5,10,15): a.axvspan(start,start+1.1,color='#df6c51',alpha=.13)
a.axhline(normal.mean(),color='#52616b',linestyle='--',linewidth=1,label='Ordinary: 5–6 packets / bin')
a.set(title='At 100 ms: four matching quiet intervals and sharp spikes',ylabel='UDP packets / 100 ms',xlim=(0,20),ylim=(0,85))
a.set_xticks(range(0,21,5));a.legend(loc='upper right',fontsize=9,ncol=2,frameon=False)

a=axes[2]; ix=np.arange(45,76)
a.axvspan(5,6.1,color='#df6c51',alpha=.14)
a.bar(t[ix],lo[ix],width=.092,align='edge',color='#267db3')
a.bar(t[ix],hi[ix]-lo[ix],bottom=lo[ix],width=.092,align='edge',color='#9dd9f7')
a.annotate('11 covered zero bins\nnominal 5.0–6.1 s',xy=(5.55,1),xytext=(5.55,35),ha='center',
           arrowprops={'arrowstyle':'->','color':'#a74731'},color='#a74731')
a.annotate('9 packets',xy=(6.15,9),xytext=(5.95,56),ha='center',
           arrowprops={'arrowstyle':'->','color':'#283b4c'})
a.annotate('64–69 packets\nin ONE 100 ms bin',xy=(6.25,69),xytext=(6.65,76),ha='center',
           arrowprops={'arrowstyle':'->','color':'#283b4c'})
a.text(6.48,20,'Then straight back to 5–6 packets/bin',fontsize=10)
a.set(title='One cycle in detail: the one-second rebound is highly concentrated',
      ylabel='UDP packets / 100 ms',xlabel='Nominal simulation time (seconds)',xlim=(4.5,7.6),ylim=(0,94))
for a in axes:a.grid(axis='y',alpha=.18);a.set_axisbelow(True)
fig.text(.08,.016,'Source: run3 S2 app ingress p103, mapped to 10.42.152.200. All 200 bins covered.\n'
    'Bin edges are nominal; recorded S2 sampling offsets are 0–2.095 ms. Bars do not reveal packet spacing within bins.',
    fontsize=9,color='#52616b')
fig.tight_layout(rect=(0,.065,1,.95),h_pad=2)
fig.savefig(OUT/'fortnite-pattern.png',dpi=170)
fig.savefig(OUT/'fortnite-pattern.svg')
print(json.dumps({k:v for k,v in summary.items() if k!='legacy'},indent=2))
print('Run1 aggregate:',legacy[1]['packets_per_second'][:15])
print('Run2 player:',legacy[2]['packets_per_second'][:20])
