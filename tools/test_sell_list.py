import json
import unittest
from pathlib import Path

from tools import sell_list

RULES = json.loads((Path(__file__).resolve().parents[1] / 'rules.json').read_text())


def state(files, hardware=()):
    teams = [('Us', 29, 7), ('Mate', 30, 7), ('East', 1, 0), ('West', 25, 6), ('Far', 19, 4), ('Bot', 2, 0)]
    world = {'seat': {'as_id': 29, 'sector': 7, 'slot': 0}, 'hardware': list(hardware),
             'map': [{'as_id': a, 'sector': s, 'team': t, 'ai': t == 'Bot'} for t, a, s in teams],
             'neighbours': [{'as_id': a, 'sector': s, 'team': t} for t, a, s in teams[1:]]}
    return {'team': 'Us', 'as_of': 'now', 'next_round': {'n': 4, 'cutoff': 'soon'}, 'worlds': {'2': world},
            'agreements': [], 'agreement_files': files}


def file(i, a, b, kind, term, status='signed', price=None, terms=None, declined=None):
    return {'id': i, 'world': 2, 'status': status, 'parties': [{'team': a, 'signed': True}, {'team': b, 'signed': status == 'signed'}],
            'links': [[a, b, kind]] if kind else [], 'in_force': term, 'renewal_declined_by': declined,
            'terms': terms or ([['price', '$/Mb', str(price)]] if price else [])}


def offers(report, team):
    return {kind: (terms, why) for r in report['worlds'][0]['rows'] if r['team'] == team for kind, terms, why in r['offers']}


class SellList(unittest.TestCase):
    def test_rules(self):
        files = [file(1, 'Us', 'Far', 'transit', [3, 3], price=0.85),      # we buy; renews
                 file(2, 'Us', 'Mate', 'peer', [3, 5]),
                 file(3, 'West', 'Us', 'transit', [3, 3], price=0.5),      # they buy below our cost
                 file(4, 'East', 'Us', 'peer', [3, 3], declined='East'),   # ends
                 file(5, 'Us', 'Mate', None, [4, 9], terms=[['bid', 'shared_cache', '50']])]
        hw = [{'key': 'shared_cache', 'state': 'from Round 4: At IXP 7 · serves your joint-bid partners there'}]
        r = sell_list.build(state(files, hw), RULES, resell={2: ['Far']})
        self.assertEqual(r['worlds'][0]['far_sellers'], ['Far'])
        self.assertEqual(set(offers(r, 'Mate')), {'Peering + cache access (to negotiate)'})          # never transit to a sector-mate
        self.assertEqual(set(offers(r, 'East')), {'Peering', 'Transit, far routes'})  # declined peer no longer counts
        self.assertIn('Reprice transit before far routes go out', offers(r, 'West'))
        self.assertEqual(offers(r, 'Far'), {})                                         # never sell to our provider
        self.assertIn('AI: offer only', sell_list.render(r))
        self.assertTrue(all('next round' in why for _, why in offers(r, 'Bot').values()))

    def test_no_far_provider_and_open_file(self):
        r = sell_list.build(state([file(9, 'East', 'Us', 'peer', None, status='open')]), RULES)
        self.assertIn('Decide on open file', offers(r, 'East'))
        self.assertIn('Transit, near routes', offers(r, 'West'))
        self.assertNotIn('Peering + cache access (to negotiate)', offers(r, 'Mate'))


if __name__ == '__main__':
    unittest.main()
