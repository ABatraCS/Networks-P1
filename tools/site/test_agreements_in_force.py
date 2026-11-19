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
    return {'worlds': {'1': {'map': list(map_)}}, 'agreement_files': list(files), 'agreements': list(old)}


class TeamAtTest(unittest.TestCase):
    def test_team_at_reads_map_by_as_id(self):
        state = state_with(map_=[{'as_id': 5, 'team': 'Rapid Otters'}])
        self.assertEqual(team_at(state, 1, 5), 'Rapid Otters')
        self.assertIsNone(team_at(state, 1, 6))


class InForceTest(unittest.TestCase):
    def test_declined_file_ends_after_its_last_round(self):
        state = state_with([agreement_file(876, declined_by='Rapid Otters')])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 3), [876])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 4), [])

    def test_undeclined_file_renews(self):
        state = state_with([agreement_file(876)])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 4), [876])

    def test_future_term_not_in_force(self):
        state = state_with([agreement_file(877, span=(5, 7))])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 4), [])

    def test_unsigned_or_unscheduled_file_not_in_force(self):
        state = state_with([agreement_file(1, status='offered'), agreement_file(2, span=None)])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 4), [])

    def test_codes_map_to_teams(self):
        state = state_with([agreement_file(878)])
        self.assertEqual(in_force(state, 1, '123455', 3, label='transit'), [878])
        self.assertEqual(in_force(state, 1, 'JAL', 3), [])

    def test_old_form_agreement_counts(self):
        old = {'id': 634, 'world': 1, 'kind': 'peer', 'a': 'network', 'b': 'JalebiStreet',
               'rounds': [3, 3], 'declined': False, 'ends_before': None}
        state = state_with(old=[old])
        self.assertEqual(in_force(state, 1, 'network', 4), [634])
        self.assertEqual(in_force(state, 1, 'JalebiStreet', 4, label='peer'), [634])

    def test_old_form_respects_decline_and_end(self):
        declined = {'id': 1, 'world': 1, 'kind': 'peer', 'a': 'x', 'b': 'y', 'rounds': [3, 3],
                    'declined': True, 'ends_before': None}
        ended = {'id': 2, 'world': 1, 'kind': 'peer', 'a': 'x', 'b': 'y', 'rounds': [3, 3],
                 'declined': False, 'ends_before': 4}
        state = state_with(old=[declined, ended])
        self.assertEqual(in_force(state, 1, 'x', 3), [1, 2])
        self.assertEqual(in_force(state, 1, 'x', 4), [])

    def test_label_filter_excludes_other_kinds(self):
        state = state_with([agreement_file(879, label='peer')])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 3, label='transit'), [])
        self.assertEqual(in_force(state, 1, 'Jalebi Street', 3, label='peer'), [879])

    def test_other_world_excluded(self):
        other = agreement_file(880)
        other['world'] = 2
        self.assertEqual(in_force(state_with([other]), 1, 'Jalebi Street', 3), [])


if __name__ == '__main__':
    unittest.main()
