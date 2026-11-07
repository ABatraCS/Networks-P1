#!/usr/bin/env python3
"""Summarize simulator loss events separately from run3 recording coverage.

Usage: python3 scripts/run3-loss-summary.py runs/local-run3/load2-review
Reads completed *.audit.json and their corresponding oracle streams.
"""
import hashlib
import json
import sys
from collections import Counter
from pathlib import Path


def summarize(audit_path):
    audit = json.loads(audit_path.read_text())
    oracle_path = audit_path.with_name(audit_path.name.removesuffix('.audit.json') + '.oracle.jsonl')
    counts = Counter()
    buckets = Counter()
    spans = {}
    cap_names = {0: 'controller_event_limit', 1: 'export_byte_budget', 2: 'report_size_limit'}
    with oracle_path.open() as source:
        for line in source:
            if not any('"' + kind + '"' in line for kind in
                       ('ObservationDropped', 'TeamLogRefused', 'PacketDropped')):
                continue
            frame = json.loads(line)
            kind, event = next(iter(frame['event'].items()))
            if kind == 'ObservationDropped':
                category = cap_names.get(event['cap'], 'unknown_cap_' + str(event['cap']))
                key = f"{category}/S{event['switch']}"
            elif kind == 'TeamLogRefused':
                key = f"team_log_refused/reason{event['why']}/S{event['switch']}"
            elif kind == 'PacketDropped':
                # The simulator reserves bit 63 for controller-injected packets.
                traffic = 'controller_packet' if event['packet_id'] & (1 << 63) else 'non_controller_packet'
                key = f"{traffic}/{event['reason']}"
            else:
                continue
            counts[key] += 1
            ns = frame['at_ns']
            buckets[key, ns // 1_000_000_000] += 1
            if key not in spans:
                spans[key] = [ns, ns]
            spans[key][1] = ns
    return {
        'audit_file': audit_path.name,
        'audit_sha256': hashlib.sha256(audit_path.read_bytes()).hexdigest(),
        'status': audit['status'],
        'log_bytes': audit.get('log_bytes'),
        'program_sha256': audit['program_sha256'],
        'load': audit['load'],
        'events': {key: {
            'count': count,
            'first_seconds': spans[key][0] / 1e9,
            'last_seconds': spans[key][1] / 1e9,
            'per_second': {str(sec): n for (k, sec), n in sorted(buckets.items()) if k == key},
        } for key, count in sorted(counts.items())},
        'integrity_errors': audit.get('integrity_errors'),
        'feature_errors': audit.get('features', {}).get('errors'),
        'pending': audit.get('features', {}).get('pending'),
        'coverage': audit.get('coverage'),
    }


if __name__ == '__main__':
    directory = Path(sys.argv[1])
    print(json.dumps({p.name: summarize(p) for p in sorted(directory.glob('*.audit.json'))}, indent=2))
