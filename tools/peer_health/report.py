#!/usr/bin/env python3
"""Offline cross-round evidence ledger; never infer intent or dollars lost from silence."""
import argparse
import csv
import hashlib
import json
from pathlib import Path


def report(manifest_path):
    manifest_path = Path(manifest_path).resolve()
    cases = json.loads(manifest_path.read_text())
    results = []
    identities = set()
    for case in cases:
        identity = (case['world'], case['round'], case['as_id'])
        if identity in identities:
            raise ValueError(f'duplicate world/round/AS: {identity}')
        identities.add(identity)
        provenance = {}

        def read(relative, table=False):
            path = (manifest_path.parent / relative).resolve()
            data = path.read_bytes()
            provenance[str(path)] = hashlib.sha256(data).hexdigest()
            text = data.decode('utf-8')
            return list(csv.DictReader(text.splitlines())) if table else json.loads(text)

        diary = Path(case['diary'])
        hb = read(diary / 'peer_heartbeats.csv', True)
        evidence = read(diary / 'peer_evidence.csv', True)
        events = read(diary / 'diary.csv', True)
        coverage = read(diary / 'coverage.csv', True)
        statement = read(case['statement'])
        readings = read(case['readings'], True)
        own = int(case['as_id'])
        if statement['as_id'] != own:
            raise ValueError('statement AS does not match manifest')
        peers = {}

        def peer(number):
            return peers.setdefault(str(number), {'ports': {}, 'meter_epochs': [], 'probe_and_decision_observations': [],
                'settlements_received': statement.get('paid_by', {}).get(str(number), 0),
                'settlements_paid': statement.get('paid_to', {}).get(str(number), 0)})

        for row in sorted(hb, key=lambda r: int(r['t_ms'])):
            entry = peer(int(row['peer_as']))
            entry['ports'][f"{row['switch']}:{row['port']}"] = row
        for entry in peers.values():
            entry['probe_and_decision_observations'] = [r for r in evidence
                if f"{r['switch']}:{r['port']}" in entry['ports']]
        for row in readings:
            source, dest = int(row['from']), int(row['to'])
            if source != own and dest != own:
                raise ValueError('meter input contains a row unrelated to our AS')
            other = dest if source == own else source
            # Keep epochs and directions separate, including returned traffic.
            peer(other)['meter_epochs'].append(dict(row, direction='outbound' if source == own else 'inbound'))
        for entry in peers.values():
            entry['peer_caused_loss_dollars'] = None
        results.append({
            'world': case['world'], 'round': case['round'], 'as_id': own,
            'as_of': case.get('as_of'), 'artifact_sha256': case.get('artifact_sha256'),
            'source_sha256': provenance,
            'build_headers': [r for r in events if r['record'] == 'header'],
            'logging_limits': [r for r in events if r['record'] in ('full', 'log_full', 'cut')],
            'omitted_records': coverage,
            'last_evidence_ms': max((int(r['t_ms']) for r in evidence + hb), default=None),
            'official_totals': {k: statement.get(k) for k in ('utility', 'value', 'tier1_fee', 'paid_by', 'paid_to')},
            'peers': peers,
        })
    return {'schema': 1, 'limitations': [
        'Heartbeats prove protocol participation, not service quality or intent.',
        'Receive counts include controller-admitted packets only; pre-punt rejects are not counted.',
        'Local injection admission is not proof of wire delivery.',
        'Snapshots and logging stops limit coverage; absence of an event does not prove no failure.',
        'Meter readings are official outcomes, not counterfactual peer-caused dollar losses.',
        'Company income is competitive and nonlinear; do not price lost bytes as company losses.',
        'Use evidence for manual agreement renewal/refund review; this report changes no policy or agreement.',
    ], 'rounds': results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--manifest', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    result = report(args.manifest)
    args.out.write_text(json.dumps(result, indent=2) + '\n')


if __name__ == '__main__':
    main()
