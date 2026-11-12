"""Source selection regressions for manually saved world pages; no network."""
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import world_snapshots as snapshots


class SnapshotSelectionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.root_patch = patch.object(snapshots, 'ROOT', self.root)
        self.root_patch.start()
        self.addCleanup(self.root_patch.stop)

    def page(self, name, world, when=100, agreement=None, wrapper=''):
        data = dict(world=world, me=10,
                    seats=[dict(as_id=i, team=i) for i in range(1, 33)],
                    agreements=[] if agreement is None else [agreement])
        path = self.root / name
        path.write_text(wrapper + '<script id="mapdata" type="application/json">' +
                        json.dumps(data) + '</script>')
        os.utime(path, (when, when))
        return path

    def worlds(self):
        return [self.page(f'Worlds{w}.html', w) for w in range(1, 5)]

    def test_equivalent_payloads_keep_both_sources_and_latest_proxy(self):
        paths = self.worlds()
        paths.append(self.page('Worlds.html', 3, when=99, wrapper='<title>Another save</title>'))
        selected = snapshots.select_maps(reversed(paths))
        self.assertEqual(selected[3]['source']['path'], 'Worlds3.html')
        alternate = selected[3]['source']['equivalent_sources'][0]
        self.assertEqual(alternate['path'], 'Worlds.html')
        self.assertNotEqual(alternate['sha256'], selected[3]['source']['sha256'])
        self.assertEqual(selected[3]['agreements'], [])

    def test_conflicting_payloads_require_explicit_selection(self):
        paths = self.worlds()
        alternate = self.page('Worlds.html', 3, when=101,
                              agreement=dict(team=19, kind='transit'))
        with self.assertRaisesRegex(ValueError, 'conflicting snapshots for world 3.*--snapshot'):
            snapshots.select_maps(paths + [alternate])
        # Supplying the four selected files succeeds; the newer conflicting
        # wrapper does not silently replace a chosen observation.
        self.assertEqual(snapshots.select_maps(paths)[3]['agreements'], [])

    def test_world_identity_is_read_from_payload_not_filename(self):
        paths = [self.page(f'Worlds{5-w}.html', w) for w in range(1, 5)]
        selected = snapshots.select_maps(paths)
        self.assertEqual(selected[1]['source']['path'], 'Worlds4.html')
        with self.assertRaisesRegex(ValueError, 'expected all four'):
            snapshots.select_maps(paths[:-1])

    def test_archived_timestamp_is_reused_only_for_matching_bytes(self):
        path = self.page('Worlds1.html', 1)
        original = snapshots.read_map(path)
        archive = self.root / 'runs/artifact-sha256.json'
        archive.parent.mkdir()
        timestamp = '2026-11-11T23:37:47-06:00'
        archive.write_text(json.dumps({path.name: {
            'sha256': original['source']['sha256'],
            'local_file_modified_at': timestamp,
        }}))
        self.assertEqual(snapshots.read_map(path)['source']['local_file_modified_at'], timestamp)
        path.write_text(path.read_text() + '<!-- new save -->')
        self.assertNotEqual(snapshots.read_map(path)['source']['local_file_modified_at'], timestamp)

    def test_unidentified_cancellation_preserves_both_parallel_contracts(self):
        data = dict(world=1, sectors=8, me=10, agreements=[], hardware=[],
                    source=dict(path='fixture.html'), seats=[
                        dict(team=10, as_id=5, sector=1, name='JalebiStreet'),
                        dict(team=13, as_id=14, sector=3, name='Rapid Otters'),
                        dict(team=14, as_id=28, sector=6, name='bevo_baddies')])
        signed = dict(world=1, event_kind='signed', party_a='Rapid Otters',
                      party_b='bevo_baddies', page=3, row=1,
                      round_start=2, round_end=2, terms={}, max_dollars=0)
        cancellation = dict(world=1, event_kind='cancelled',
                            party_a='bevo_baddies', party_b='Rapid Otters',
                            page=1, row=3, template=None)
        ledger = dict(source=dict(pages=35), events=[
            dict(signed, template='peering'),
            dict(signed, template='transit', row=2), cancellation])
        rows = snapshots.merged_links({1: data}, ledger)
        self.assertEqual([r['kind'] for r in rows], ['peering', 'transit'])
        self.assertTrue(all(r['activity_uncertain'] for r in rows))
        self.assertTrue(all(r['cancellation_evidence'] == [cancellation] for r in rows))
        other_world = dict(signed, world=2)
        self.assertEqual(snapshots.cancellations_for(other_world, ledger), [])


if __name__ == '__main__':
    unittest.main()
