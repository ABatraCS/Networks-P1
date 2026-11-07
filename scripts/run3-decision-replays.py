#!/usr/bin/env python3
"""Focused decision experiments using the unchanged run3 WASM and normal auditor.

These isolate Vault-like TCP on the existing 15-switch topology. They are
mechanism controls, not replicas of hidden truth worlds. Pass normal
run3-validation.py arguments, e.g. --run all --output runs/local-run3/decisions.
"""
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('audit', ROOT/'scripts/run3-validation.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


def variants(base):
    blocks=[]
    for b in audit.truth.sections(base):
        if b.startswith('[[plant]]') or b.startswith('[[harness.queue]]'):
            continue
        if b.startswith('[[app]]'):
            if '\nid = 117\n' in b:
                b=audit.truth.field(b,'rate_mbps',0.528)  # 132 x 500-byte packets/s
            else:
                b=re.sub(r'^(preset|proto|rate_mbps|size_bytes|on_ms|off_ms|start_ms|law|echo) = .*\n','',b,flags=re.M)
        blocks.append(b)
    plain=''.join(blocks)
    echo=audit.truth.change(plain,'app',lambda b:'\nid = 117\n' in b,
                            lambda b:audit.truth.field(b,'echo','true'))
    loss='\n[[plant]]\nkind = "wire_loss"\na = 3\nb = 2\nloss_pct = 30.0\n'
    delayed='\n[[plant]]\nkind = "link_delay"\na = 3\nb = 2\na_to_b_us = 500\nb_to_a_us = 150000\n'
    return {
        'vault-plain':(plain,'Single TCP sender, 132 packets/s, normal ACKs.'),
        'vault-echo':(echo,'Same TCP source; app echo on every send, including any retry.'),
        'vault-loss':(plain+loss,'No echo; 30% bidirectional wire loss on source uplink.'),
        'vault-delayed-acks':(plain+delayed,'No echo; 150ms reverse delay exceeds initial100ms retry timeout.'),
        'vault-echo-loss':(echo+loss,'Echo plus 30% bidirectional loss; repeats include both mechanisms.'),
        'vault-heavy-loss':(plain+loss.replace('30.0','60.0'),'No echo; 60% loss challenges any fixed repeat-fraction cutoff.'),
        'vault-slow-loss':(audit.truth.change(plain,'app',lambda b:'\nid = 117\n' in b,
            lambda b:audit.truth.field(b,'rate_mbps',0.02))+loss,'No echo; 5 packets/s with30%loss challenges last-sequence retry ambiguity.'),
        'vault-echo-delayed-acks':(echo+delayed,'Echo with150ms reverse delay challenges a minimum equal-repeat threshold.'),
    }


if __name__=='__main__':
    audit.variants=variants
    result=audit.main()
    if '--output' in sys.argv:
        output=Path(sys.argv[sys.argv.index('--output')+1])
        provenance={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in
            [Path(__file__), ROOT/'scripts/run3-validation.py', ROOT/'src/flow.rs', ROOT/'src/app.rs']}
        (output/'decision-driver-hashes.json').write_text(json.dumps(provenance,indent=2)+'\n')
    sys.exit(result)
