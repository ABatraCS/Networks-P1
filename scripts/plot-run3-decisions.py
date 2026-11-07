#!/usr/bin/env python3
"""Plot measured decision evidence; no hidden-egg labels are inferred."""
import json
import os
from pathlib import Path
os.environ.setdefault('MPLCONFIGDIR','/tmp/run3-decision-matplotlib')
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

ROOT=Path(__file__).resolve().parents[1]
data=json.loads((ROOT/'worlds/run3-validation/results/2026-11-07-decision-evidence.json').read_text())
fig,axes=plt.subplots(2,2,figsize=(13,8.6))
fig.suptitle('Run3 recording decisions: measured evidence',fontsize=17,y=.985)
ax=axes[0,0]
keys=['vault-plain','vault-echo','vault-loss','vault-delayed-acks','vault-echo-loss','vault-heavy-loss','vault-slow-loss','vault-echo-delayed-acks']
labels=['Healthy','Echo','30% loss','Delayed\nACK','Echo +\nloss','60% loss','Slow +\nloss','Echo +\ndelay']
equal=[];below=[]
for key in keys:
    d=data['vault'][key]['collector'];n=d['packets']-1
    equal.append(100*d['equal']/n);below.append(100*d['below']/n)
ax.bar(labels,equal,label='Equal to highest',color='#2769a0')
ax.bar(labels,below,bottom=equal,label='Below highest',color='#d39031')
for x,y in enumerate(equal):ax.text(x,y/2+.7,f'{y:.1f}%',ha='center',fontsize=8,color='white' if y>10 else '#222')
ax.set(title='TCP controls: keep the two repeat counters separate',ylabel='% of source data sends',ylim=(0,100))
ax.legend(fontsize=9,loc='upper left');ax.tick_params(axis='x',labelsize=8)
ax=axes[0,1]
y=data['truth']['2']['fortnite'][0]['bins'][:20]
ax.step(range(20),y,where='post',label='Truth2 reconstructed counts',color='#2769a0',linewidth=2)
ax.step(range(20),([0,47,47,47,47]*4),where='post',label='Actual engine: ordinary on/off',color='#d39031',linestyle='--')
ax.set(title='Fortnite: silence plus recovered volume',xlabel='Recorded second',ylabel='Packets / second',xlim=(0,19),ylim=(0,110))
ax.text(.98,.94,'20 s: truth 937; steady baseline 940; on/off 752',transform=ax.transAxes,ha='right',va='top',fontsize=9)
ax.legend(fontsize=9,loc='upper right',bbox_to_anchor=(1,.85))
ax=axes[1,0]
for run,color in [('1','#2769a0'),('2','#b84545')]:
    drops=data['truth'][run]['camera_drop_series']
    ax.plot(range(19),[drops[str(t)] for t in range(19)],color=color,label=f'Truth{run}: seconds 0–18')
    ax.plot(range(19),[drops[str(t+19)] for t in range(19)],color=color,linestyle='none',marker='o',fillstyle='none',markersize=6,label=f'Truth{run}: seconds 19–37')
ax.set(title='Camera link: 19 s repetition already visible in both truths',xlabel='Second within compared 19 s segment',ylabel='S6 p2 customer drops')
ax.legend(fontsize=8)
ax=axes[1,1]
extra=[0,16,32,48,64,80,96];sizes=[3841+3*n for n in extra]
ax.bar([str(n) for n in extra],sizes,color=['#2769a0' if n<=4096 else '#b84545' for n in sizes])
ax.axhline(4096,color='#b84545',linestyle='--',label='4,096-byte input cap')
for x,y in enumerate(sizes):ax.text(x,y+8,str(y),ha='center',fontsize=9)
ax.set(title='Serialization probe: hypothetical extra packet counters',xlabel='Additional counters (21-bit stress values)',ylabel='Serialized timer bytes',ylim=(3750,4190))
ax.legend(fontsize=8,loc='upper left')
for ax in axes.flat:
    ax.spines[['top','right']].set_visible(False)
    ax.grid(axis='y',alpha=.15);ax.set_axisbelow(True)
fig.text(.02,.012,'TCP bars: actual unchanged WASM, isolated public-simulator controls. Truth traffic is held reconstruction; camera DROPS are raw. Budget probe excludes instruction/stage feasibility.',fontsize=8)
fig.tight_layout(rect=(0,.04,1,.95))
fig.savefig(ROOT/'worlds/run3-validation/decision-evidence/decisions.svg')
fig.savefig(ROOT/'runs/local-run3/decision-vault/decisions.png',dpi=130)
