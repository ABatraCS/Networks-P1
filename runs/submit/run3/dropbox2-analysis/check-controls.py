"""Run small public-FlowEngine experiments and preserve source/output provenance."""
import csv, hashlib, io, json, subprocess, tempfile
from pathlib import Path
P=Path(__file__).resolve().parent
ROOT=P.parents[3]
source=P/'flow-control.rs'
with tempfile.TemporaryDirectory(prefix='dropbox2-controls-')as tmp:
 binary=Path(tmp)/'control'
 subprocess.run(['rustc','--edition=2024','-O',str(source),'-o',str(binary)],check=True)
 output=subprocess.check_output([str(binary)],text=True)
rows=list(csv.DictReader(io.StringIO(output)))
case={r['case']:[]for r in rows}
for r in rows:case[r['case']].append({k:int(v)for k,v in r.items()if k!='case'})
assert len(case)==10 and len(rows)==90
for name,rs in case.items():
 assert len(rs)==9
 if name!='aimd_loss20_rtt20':assert [r['attempts']for r in rs]==[210,0,210,210,0,210,210,0,210],name
 for r in rs:assert r['first_deliveries']<=r['delivered'] and r['true_retransmits']<=r['attempts']
assert all(r['true_retransmits']==0 for r in case['fixed_clean'])
assert all(r['forward_drops']==0 for r in case['fixed_delay80'])
assert case['fixed_delay80'][5]['true_retransmits']==186
assert all(r['true_retransmits']==0 for r in case['fixed_delay80_rto200'])
assert all(r['true_retransmits']==0 for r in case['fixed_constant80'])
assert case['fixed_delay80_loss20'][5]['true_retransmits']==189
assert case['aimd_loss20_rtt20'][5]['attempts']==105
assert case['fixed_delay80_base20'][5]['below']==86
(P/'flow-controls.csv').write_text(output)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
result=dict(status='passed',mechanism_cases=10,windows=90,scope='Public sender engine with prescribed delivery delay/loss; not hidden worlds or a network simulation.',rustc=subprocess.check_output(['rustc','--version'],text=True).strip(),sha256={str(p.relative_to(ROOT)):sha(p)for p in[source,Path(__file__),ROOT/'src/flow.rs',P/'flow-controls.csv']})
(P/'CONTROL_CHECK.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
