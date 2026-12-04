import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.money.inputs import Reading
from tools.site import trading
from tools.site.test_server import running_server, fetch

RULES = json.loads((trading.ROOT / 'rules.json').read_text())


def frame(kind, **values):
    return {'at_ns': 0, 'event': {kind: values}}


def packet(pid, src=1, dst=5):
    ip = lambda a: (10 << 24) | (a << 16) | (32 << 8) | 1
    return frame('PacketIngress', switch=11, port=0,
                 packet={'id': pid, 'kind': 0, 'ip_proto': 0, 'size_bytes': 1000,
                         'ip_src': ip(src), 'ip_dst': ip(dst)})


def sent(pid, at=1, peer=5):
    return frame('PacketEgress', switch=11, link=peer, packet_id=pid,
                 size_bytes=1000, arrive_at_ns=at)


def fixture(events):
    return [frame('SwitchAdded', id=11, owner=1), frame('SwitchAdded', id=51, owner=5),
            frame('SwitchAdded', id=1001, owner=100),
            frame('AppAdded', ip=(10 << 24) | (1 << 16) | (32 << 8) | 1),
            frame('LinkAdded', id=5, a={'Switch': 11}, b={'Switch': 51}, config={'bandwidth_bps': 20e6}),
            frame('LinkAdded', id=100, a={'Switch': 11}, b={'Switch': 1001}, config={'bandwidth_bps': 4e6}),
            *events, {'summary': {}}]


def meter(total, on, epoch=0, peer=5):
    return Reading(1, 'Us', peer, 'Peer', epoch, 'Trading', total, on, 0, total-on, 0)


class TradingTest(unittest.TestCase):
    def destinations(self, events, meters):
        report = trading.analyze(fixture(events), 1, meters, RULES)
        return {r['as_id']: r for r in report['destinations']}

    def test_sector_comparison_is_rms_not_individual_q(self):
        s = {'q': {'Jane Street': .5}, 'companies': {'Jane Street': 400}}
        c = trading.comparison(s, 800, 3)
        self.assertEqual(c['share'], .5)
        self.assertAlmostEqual(c['rivals_q2'], .25)
        self.assertAlmostEqual(c['rivals_rms_q'], (.25/3)**.5)
        s['q']['Jane Street'] = 0
        self.assertIsNone(trading.comparison(s, 800, 3)['rivals_rms_q'])

    def test_mixed_destinations_and_transit_only_give_bounds(self):
        # Three of four packets succeeded. A has two packets, B one,
        # and the transit packet is not ours: A is guaranteed at least one.
        events = [packet(1), packet(2), packet(3, dst=6), packet(4, src=9, dst=10),
                  sent(1), sent(2), sent(3), sent(4)]
        rows = self.destinations(events, [meter(.32, .24)])
        self.assertEqual(rows[5]['status'], 'reached')
        self.assertAlmostEqual(rows[5]['on_time_low_mb'], .08)
        self.assertAlmostEqual(rows[5]['on_time_high_mb'], .16)
        self.assertEqual(rows[6]['status'], 'unknown')
        self.assertEqual(rows[10]['status'], 'unobserved')

    def test_full_partial_and_zero_are_distinct(self):
        events = [packet(1), packet(2), sent(1), sent(2)]
        for on, status in [(.16, 'full'), (.08, 'partial'), (0, 'none')]:
            with self.subTest(status=status):
                self.assertEqual(self.destinations(events, [meter(.16, on)])[5]['status'], status)

    def test_local_drop_before_border_counts_against_full_reach(self):
        rows = self.destinations([packet(1), packet(2), sent(1),
                                  frame('PacketDropped', packet_id=2)], [meter(.08, .08)])
        self.assertEqual(rows[5]['status'], 'partial')
        self.assertAlmostEqual(rows[5]['local_drop_mb'], .08)

    def test_mismatch_missing_meter_and_repeated_exits_are_unknown(self):
        for events, meters in [([packet(1), sent(1)], [meter(.16, .16)]),
                               ([packet(1), sent(1)], []),
                               ([packet(1), sent(1), sent(1)], [meter(.16, .16)])]:
            with self.subTest(events=events):
                self.assertEqual(self.destinations(events, meters)[5]['status'], 'unknown')

    def test_arrival_epoch_and_probe_exclusion(self):
        probe = packet(2)
        probe['event']['PacketIngress']['packet']['ip_proto'] = 253
        rows = self.destinations([packet(1), sent(1, at=5_000_000_001), probe, sent(2)],
                                 [meter(.08, .08, epoch=1)])
        self.assertEqual(rows[5]['status'], 'full')
        self.assertAlmostEqual(rows[5]['observed_mb'], .08)

    def test_incomplete_export_and_missing_scale_fail(self):
        frames = fixture([packet(1)])
        with self.assertRaisesRegex(ValueError, 'completion'):
            trading.analyze(frames[:-1], 1, [], RULES)
        with self.assertRaisesRegex(ValueError, 'scale'):
            trading.analyze([r for r in frames if r.get('event', {}).get('LinkAdded', {}).get('id') != 100], 1, [], RULES)

    def test_statement_survives_missing_replay_and_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, 'statement-w1-r1.json').write_text(json.dumps({
                'as_id': 1, 'q': {'Jane Street': .3}, 'companies': {'Jane Street': 250}}))
            result = trading.build([Path(tmp)])
        r = result['rounds'][0]
        self.assertEqual(r['q'], .3)
        self.assertEqual(r['reach']['status'], 'unavailable')
        self.assertEqual([m['as_id'] for m in r['sector_mates']], [2, 3, 4])
        self.assertTrue(all(m['q'] is None for m in r['sector_mates']))

    def test_http_route_and_tab(self):
        with patch('tools.site.trading.build', return_value={'rounds': []}) as build:
            with running_server([], replay_roots=[Path('replays')]) as base:
                self.assertEqual(json.loads(fetch(base + '/api/trading')[2]), {'rounds': []})
                self.assertIn(b'Jane Street', fetch(base + '/tab/trading')[2])
            self.assertEqual(build.call_args.kwargs['replay_roots'], [Path('replays')])

    @unittest.skipUnless(shutil.which('node'), 'Node required for UI checks')
    def test_ui_filters_rounds_and_handles_unavailable_data(self):
        page = (trading.ROOT / 'tools/site/trading.html').read_text()
        script = re.search(r'<script>(.*?)</script>', page, re.S)[1].split("fetch('/api/trading')")[0]
        setup = r'''
const assert=require('node:assert/strict');
class Element {
 constructor(){this.children=[];this.textContent='';this.value='';this.style={};}
 append(...c){this.children.push(...c);}
 replaceChildren(...c){this.children=c;}
 setAttribute(){}
}
global.Node=Element;
const elements=new Map();
global.document={createElement:()=>new Element(),getElementById:id=>{
 if(!elements.has(id))elements.set(id,new Element());return elements.get(id);}};
const text=n=>typeof n==='object'?[n.textContent,...n.children.map(text)].join(' '):String(n);
'''
        r = {'world': 1, 'round': 3, 'as_id': 1, 'q': .5, 'earned': 400, 'contract': 800,
             'share': .5, 'equal_share': .25, 'rivals_rms_q': .2887, 'sector_mates': [{'as_id': 2, 'team': '<test>'}],
             'statement_source': 'saved', 'reach': {'status': 'ok', 'counts': {'full': 1},
             'matched_cohorts': 1, 'total_cohorts': 1, 'repeated_exit_packets': 0,
             'destinations': [{'as_id': 5, 'team': 'Peer', 'status': 'full', 'observed_mb': .48,
              'forwarded_mb': .48, 'on_time_low_mb': .48, 'on_time_high_mb': .48, 'local_drop_mb': 0, 'via': [5]}]}}
        checks = r'''
$('world').value='1';$('round').value='3';$('status').value='all';render();
assert.ok(text($('cards')).includes('50.0%'));
assert.ok(text($('comparison')).includes('Not exposed'));
assert.ok(text($('destinations')).includes('Fully reached'));
$('status').value='partial';render();
assert.ok(text($('destinations')).includes('No destinations'));
data.rounds[0].reach={status:'unavailable',error:'Missing saved replay'};render();
assert.ok(text($('destinations')).includes('Missing saved replay'));
assert.ok(!text($('cards')).includes('NaN'));
'''
        result = subprocess.run(['node', '-e', setup + script + '\ndata=' + json.dumps({'rounds': [r], 'target_ms': 30}) + ';' + checks], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == '__main__':
    unittest.main()
