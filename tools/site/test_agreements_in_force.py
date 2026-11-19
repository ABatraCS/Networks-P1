import unittest

from tools.site.agreements_in_force import in_force, team_at


def agreement_file(file_id, label='transit', span=(3, 3), declined_by=None, status='signed',
                   written=('123', 'JAL'), teams=('123455', 'Jalebi Street')):
    entry = {'id': file_id, 'world': 1, 'status': status,
             'parties': [{'team': t, 'signed': True} for t in teams],
             'parties_as_written': list(written),
             'links': [[written[0], written[1], label]],
             'renewal_declined_by': declined_by}
    if span is not None: entry['in_force'] = list(span)
    return entry


def state_with(files=(), old=(), map_=()):
    return {'team': 'Jalebi Street', 'worlds': {'1': {'map': list(map_)}}, 'agreement_files': list(files), 'agreements': list(old)}


class TeamAtTest(unittest.TestCase):
    def test_team_at_reads_map_by_as_id(self):
        state = state_with(map_=[{'as_id': 5, 'team': 'Rapid Otters'}])
        self.assertEqual(team_at(state, 1, 5), 'Rapid Otters')
        self.assertIsNone(team_at(state, 1, 6))


class InForceTest(unittest.TestCase):
    def test_declined_file_ends_after_its_last_round(self):
        state = state_with([agreement_file(876, declined_by='Rapid Otters')])
        self.assertEqual(in_force(state, 1, '123455', 3), [876])
        self.assertEqual(in_force(state, 1, '123455', 4), [])

    def test_undeclined_file_renews(self):
        state = state_with([agreement_file(876)])
        self.assertEqual(in_force(state, 1, '123455', 4), [876])

    def test_future_term_not_in_force(self):
        state = state_with([agreement_file(877, span=(5, 7))])
        self.assertEqual(in_force(state, 1, '123455', 4), [])

    def test_unsigned_or_unscheduled_file_not_in_force(self):
        state = state_with([agreement_file(1, status='offered'), agreement_file(2, span=None)])
        self.assertEqual(in_force(state, 1, '123455', 4), [])

    def test_codes_map_to_teams(self):
        state = state_with([agreement_file(878)])
        self.assertEqual(in_force(state, 1, '123455', 3, label='transit'), [878])
        self.assertEqual(in_force(state, 1, 'JAL', 3), [])

    def test_old_form_agreement_counts_in_its_term(self):
        old = {'id': 634, 'world': 1, 'kind': 'peer', 'a': 'network', 'b': 'Jalebi Street',
               'rounds': [3, 3], 'declined': False, 'ends_before': None}
        state = state_with(old=[old])
        self.assertEqual(in_force(state, 1, 'network', 3), [634])
        self.assertEqual(in_force(state, 1, 'network', 3, label='peer'), [634])

    def test_old_form_agreement_never_renews(self):
        old = {'id': 634, 'world': 1, 'kind': 'peer', 'a': 'network', 'b': 'Jalebi Street',
               'rounds': [3, 3], 'declined': False, 'ends_before': None}
        state = state_with(old=[old])
        self.assertEqual(in_force(state, 1, 'network', 4), [])

    def test_old_form_agreement_not_in_force_before_or_after_its_rounds(self):
        old = {'id': 1, 'world': 1, 'kind': 'peer', 'a': 'x', 'b': 'Jalebi Street',
               'rounds': [1, 2], 'declined': False, 'ends_before': None}
        state = state_with(old=[old])
        self.assertEqual(in_force(state, 1, 'x', 2), [1])
        self.assertEqual(in_force(state, 1, 'x', 3), [])

    def test_old_form_respects_ends_before(self):
        ended = {'id': 2, 'world': 1, 'kind': 'peer', 'a': 'x', 'b': 'Jalebi Street', 'rounds': [3, 5],
                 'declined': False, 'ends_before': 4}
        state = state_with(old=[ended])
        self.assertEqual(in_force(state, 1, 'x', 3), [2])
        self.assertEqual(in_force(state, 1, 'x', 4), [])

    def test_link_between_partner_and_a_third_party_does_not_count(self):
        multi = agreement_file(850, written=('us', 'LC', 'SO'), teams=('Jalebi Street', 'Lucky Comets', 'Stray Otters'))
        multi['links'] = [['SO', 'LC', 'transit']]
        state = state_with([multi])
        self.assertEqual(in_force(state, 1, 'Lucky Comets', 3, label='transit'), [])
        multi['links'] = [['us', 'LC', 'transit']]
        self.assertEqual(in_force(state, 1, 'Lucky Comets', 3, label='transit'), [850])

    def test_label_filter_excludes_other_kinds(self):
        state = state_with([agreement_file(879, label='peer')])
        self.assertEqual(in_force(state, 1, '123455', 3, label='transit'), [])
        self.assertEqual(in_force(state, 1, '123455', 3, label='peer'), [879])

    def test_other_world_excluded(self):
        other = agreement_file(880)
        other['world'] = 2
        self.assertEqual(in_force(state_with([other]), 1, '123455', 3), [])


if __name__ == '__main__':
    unittest.main()
