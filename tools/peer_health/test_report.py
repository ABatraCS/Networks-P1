import csv
import json
from pathlib import Path
import tempfile
import unittest
from .report import report


class ReportTest(unittest.TestCase):
    def test_directions_and_rounds_stay_separate_and_loss_is_unknown(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def table(name, fields, rows):
                with (root / name).open('w') as f:
                    w = csv.DictWriter(f, fieldnames=fields)
                    w.writeheader()
                    w.writerows(rows)
            table('peer_heartbeats.csv', ['t_ms', 'switch', 'port', 'peer_as'],
                  [dict(t_ms=1000, switch=11, port=3, peer_as=2)])
            table('peer_evidence.csv', ['t_ms', 'switch', 'port'], [])
            table('diary.csv', ['record', 'detail'], [dict(record='full', detail='evidence')])
            table('coverage.csv', ['record'], [])
            table('readings.csv', ['from', 'to', 'bytes', 'epoch'],
                  [{'from': 1, 'to': 2, 'bytes': 1000, 'epoch': 0},
                   {'from': 2, 'to': 1, 'bytes': 800, 'epoch': 0}])
            (root / 'statement.json').write_text(json.dumps({'as_id': 1, 'utility': 42, 'paid_to': {'2': 5}}))
            case = dict(world=1, round=1, as_id=1, diary='.', statement='statement.json', readings='readings.csv')
            path = root / 'manifest.json'
            path.write_text(json.dumps([case, dict(case, round=2)]))
            r = report(path)
            self.assertEqual(len(r['rounds']), 2)
            p = r['rounds'][0]['peers']['2']
            self.assertEqual([e['direction'] for e in p['meter_epochs']], ['outbound', 'inbound'])
            self.assertIsNone(p['peer_caused_loss_dollars'])
            self.assertEqual(p['settlements_paid'], 5)
            self.assertEqual(len(r['rounds'][0]['source_sha256']), 6)
            self.assertTrue(r['rounds'][0]['logging_limits'])
            path.write_text(json.dumps([case, case]))
            with self.assertRaises(ValueError):
                report(path)
            path.write_text(json.dumps([dict(case, as_id=3)]))
            with self.assertRaises(ValueError):
                report(path)


if __name__ == '__main__':
    unittest.main()
