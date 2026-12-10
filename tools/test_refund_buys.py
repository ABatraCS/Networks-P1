"""Regression tests for signed refund buys, amended terms and seat collisions."""
import copy
import unittest

from tools.refund_buys import ROOT, render, verified_terms


class RefundBuys(unittest.TestCase):
    def setUp(self):
        self.deal = {
            'world': 3, 'id': 2193, 'status': 'signed', 'cap': 300, 'renewal_declined_by': None,
            'in_force': [9, 9], 'file': 'w3_jal_buys_from_spatulameow.wasm',
            'parties': [{'team': s, 'signed': True} for s in ['JalebiStreet', 'spatulameow']],
            'parties_as_written': ['JalebiStreet', 'spatulameow'],
            'links': [['JalebiStreet', 'spatulameow', 'transit']],
            'terms': [['price', '$/Mb on time', '0.50', 500000], ['free', 'Mb', '140', 140000000],
                      ['refund', '$/Mb late or lost', '0.25', 250000], ['cache_price', '$/Mb', '0.75', 750000],
                      ['cache_mb', 'Mb', '120', 120000000]],
            'sha256': 'deabbcd08e2581c5bdc2ddb5196b19c735793a360169c14cc7049c1ffd666c75',
        }
        self.state = {
            'team': 'JalebiStreet', 'next_round': {'n': 9}, 'as_of': 'fixture', 'agreements': [],
            'worlds': {str(w): {'seat': {'as_id': us}, 'map': [
                {'team': 'JalebiStreet' if i == us else seller if i == 19 else f'Team {i}', 'as_id': i}
                for i in range(1, 33)
            ]} for w, us, seller in [(1, 5, 'A'), (2, 29, 'B'), (3, 13, 'spatulameow'), (4, 13, '123455')]},
            'agreement_files': [self.deal],
        }

    def test_incomplete_collision_and_coverage_data_aborts(self):
        for missing in ('team', 'agreements', 'as_of'):
            with self.assertRaises(ValueError):
                render({k: v for k,v in self.state.items() if k != missing})
        del self.state['worlds']['4']
        with self.assertRaises(ValueError):
            render(self.state)

    def test_actual_terms_and_binary_identity(self):
        self.assertEqual(verified_terms(self.deal, ROOT)['refund'], 250000)
        self.assertIn('(3, 13, 19, 3, 500000, true)', render(self.state))
        for field, value in [('sha256', 'different'), ('world', 4), ('links', [])]:
            self.assertIsNone(verified_terms(dict(self.deal, **{field: value})))

    def test_requires_signatures_coverage_and_single_bill(self):
        for changes in [{'status': 'open'}, {'in_force': [5, 7]}, {'in_force': [8, 8], 'renewal_declined_by': 'us'},
                        {'parties': [self.deal['parties'][0], {'team': 'spatulameow', 'signed': False}]}]:
            state = dict(self.state, agreement_files=[dict(self.deal, **changes)])
            self.assertNotIn('true)', render(state))
        self.state['agreement_files'].append(dict(self.deal, id=4))
        self.assertNotIn('true)', render(self.state))

    def test_world_collision_and_oldest_relationship(self):
        peer = copy.deepcopy(self.deal)
        peer.update(id=632, sha256='peer', links=[['JalebiStreet', 'spatulameow', 'peer']])
        self.state['agreement_files'].append(peer)
        self.assertIn('(3, 13, 19, 2, 500000, true)', render(self.state))
        self.state['agreements'] = [dict(world=4, id=1, a='JalebiStreet', b='123455', kind='peer', rounds=[8,9])]
        self.assertNotIn('true)', render(self.state))
        self.state['agreements'][0].update(kind='transit', a='123455', b='JalebiStreet')
        self.assertIn('(3, 13, 19, 2, 500000, true)', render(self.state))
