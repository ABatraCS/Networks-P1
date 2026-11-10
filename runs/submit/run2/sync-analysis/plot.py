from pathlib import Path
import importlib.util
import csv
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
ROOT=Path(__file__).resolve().parents[4]
spec=importlib.util.spec_from_file_location('traffic',ROOT/'scripts/traffic-vs-run1.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
raw=(ROOT/'runs/submit/run2/team.log').read_bytes()
r,n,_=m.stress_check().decode(raw)
assert n==len(raw)
r=m.filled(r)
data={13:[0]*39,27:[0]*39}
for tag,h,cells in r:
    if tag!=18 or h[0]!=1: continue
    for cust,cls,packets,nbytes in cells:
        if cust in data and not cls&64 and cls&63<3 and nbytes:
            data[cust][h[1]]+=packets
out=Path(__file__).parent
with (out/'packets.csv').open('w') as f:
    w=csv.writer(f);w.writerow(['second','10.23.92.0/24_data_packets','10.45.163.0/24_data_packets'])
    w.writerows((t,data[13][t],data[27][t]) for t in range(39))
fig,axes=plt.subplots(2,1,figsize=(11,6),sharex=True,sharey=True,layout='constrained')
for ax,c,color in zip(axes,data,['#2166ac','#b35806']):
    label='10.23.92.0/24' if c==13 else '10.45.163.0/24'
    ax.bar(range(39),data[c],width=.9,align='edge',color=color)
    ax.set_title(f'{label} — {sum(data[c])} data packets total',loc='left')
    ax.set_ylabel('Packets / 1 s bin');ax.set_ylim(0,70);ax.set_xlim(0,39)
    ax.spines[['top','right']].set_visible(False)
    ax.grid(axis='y',alpha=.18);ax.set_axisbelow(True)
    for start in [19,23,27,31,35]:
        ax.text(start+1,61,f'{data[c][start]+data[c][start+1]} / burst',ha='center',fontsize=9)
    ax.text(8,29,'No data packets before 19 s',ha='center',fontsize=10)
axes[-1].set_xlabel('Simulation time (s); timestamps are one-second bins')
axes[-1].set_xticks([0,5,10,15,19,23,27,31,35,39])
fig.suptitle('Run 2 · Sync traffic entering S1',fontsize=16)
fig.savefig(out/'sync-traffic.png',dpi=180)
fig.savefig(out/'sync-traffic.svg')
print(out/'sync-traffic.png')
print(data)
