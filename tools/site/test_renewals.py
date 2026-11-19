import unittest

from tools.site.renewals import cutoff_text, renewals

RULES = {'schedule': {'timezone': 'America/Chicago', 'round_cutoffs': [
    '2026-11-%02dT10:00' % day for day in (2, 6, 10, 20, 30)] + ['2026-12-%02dT10:00' % day for day in (4, 8, 12, 16)]}}


def agreement_file(file_id, span, declined_by=None, status='signed', world=1, rounds=1,
                   teams=('Jalebi Street', 'Rapid Otters'), labels=('transit', 'transit')):
    return {'id': file_id, 'world': world, 'status': status, 'file': 'f.json', 'proposer': teams[0],
            'parties': [{'team': t, 'signed': True} for t in teams],
            'parties_as_written': ['1', '2'],
            'links': [['1', '2', label] for label in labels],
            'rounds': rounds, 'in_force': list(span) if span else None, 'renewal_declined_by': declined_by}


def old_agreement(agreement_id, rounds, declined=False, ends_before=None, world=1):
    return {'id': agreement_id, 'world': world, 'kind': 'peer', 'a': 'Jalebi Street', 'b': 'Cold Foxes',
            'rounds': list(rounds), 'declined': declined, 'ends_before': ends_before}


def state_with(files=(), old=(), next_round=(4, '2026-11-20T04:00:00Z')):
    return {'next_round': {'n': next_round[0], 'cutoff': next_round[1]},
            'agreement_files': list(files), 'agreements': list(old)}


class CutoffTextTest(unittest.TestCase):
    def test_next_round_uses_state_cutoff_in_utc_and_central(self):
        self.assertEqual(cutoff_text(4, state_with(), RULES), '2026-11-20 04:00Z (2026-11-19 22:00 CT)')

    def test_other_round_converts_rules_json_central_time_to_utc(self):
        self.assertEqual(cutoff_text(5, state_with(), RULES), '2026-11-30 16:00Z (2026-11-30 10:00 CT) (rules.json)')

    def test_round_beyond_the_season_is_after_season(self):
        self.assertEqual(cutoff_text(10, state_with(), RULES), 'after season')


class RenewalsTest(unittest.TestCase):
    def test_declined_876_ends_after_round_3(self):
        [row] = renewals(state_with([agreement_file(876, (3, 3), declined_by='Rapid Otters')]), RULES)
        self.assertEqual((row.outcome, row.declined_by, row.form), ('ends', 'Rapid Otters', 'file'))
        self.assertTrue(row.decide_by.startswith('2026-11-20 04:00Z'))

    def test_undeclined_498_renews_at_round_5_cutoff(self):
        [row] = renewals(state_with([agreement_file(498, (3, 4), rounds=2)]), RULES)
        self.assertEqual((row.outcome, row.first, row.last), ('renews', 3, 4))
        self.assertIn('2026-11-30', row.decide_by)
        self.assertIn('(rules.json)', row.decide_by)

    def test_renewing_file_whose_term_is_past_rolls_forward_by_its_length(self):
        [row] = renewals(state_with([agreement_file(7, (1, 2), rounds=2)]), RULES)
        self.assertEqual((row.outcome, row.first, row.last), ('renews', 3, 4))
        self.assertIn('2026-11-30', row.decide_by)

    def test_past_declined_is_ended(self):
        [row] = renewals(state_with([agreement_file(5, (1, 2), declined_by='Rapid Otters', rounds=2)]), RULES)
        self.assertEqual((row.outcome, row.last), ('ended', 2))

    def test_file_teams_and_labels_come_from_parties_and_links_deduplicated(self):
        [row] = renewals(state_with([agreement_file(8, (3, 3), labels=('transit', 'transit', 'peer'))]), RULES)
        self.assertEqual((row.teams, row.labels), (['Jalebi Street', 'Rapid Otters'], ['transit', 'peer']))

    def test_only_signed_files_are_listed(self):
        files = [agreement_file(i, (3, 3) if s == 'signed' else None, status=s)
                 for i, s in enumerate(['open', 'withdrawn', 'declined', 'lapsed', 'signed'])]
        self.assertEqual([row.id for row in renewals(state_with(files), RULES)], [4])

    def test_old_form_634_with_ends_before_ends(self):
        [row] = renewals(state_with(old=[old_agreement(634, (1, 6), ends_before=4)]), RULES)
        self.assertEqual((row.outcome, row.form, row.last, row.decide_by, row.declined_by), ('ends', 'old', 3, '—', None))
        self.assertEqual((row.teams, row.labels), (['Jalebi Street', 'Cold Foxes'], ['peer']))

    def test_old_form_past_its_term_is_ended_and_never_renews(self):
        [row] = renewals(state_with(old=[old_agreement(9, (1, 2))]), RULES)
        self.assertEqual(row.outcome, 'ended')

    def test_old_form_running_past_next_round_ends_even_if_not_declined(self):
        [row] = renewals(state_with(old=[old_agreement(10, (1, 6))]), RULES)
        self.assertEqual((row.outcome, row.last), ('ends', 6))

    def test_rows_are_sorted_by_world_then_id(self):
        files = [agreement_file(2, (3, 3), world=2), agreement_file(9, (3, 3), world=1), agreement_file(1, (3, 3), world=2)]
        rows = renewals(state_with(files, old=[old_agreement(5, (1, 6), world=1)]), RULES)
        self.assertEqual([(r.world, r.id) for r in rows], [(1, 5), (1, 9), (2, 1), (2, 2)])

    def test_round_10_cutoff_is_after_season(self):
        [row] = renewals(state_with([agreement_file(3, (8, 9), rounds=2)]), RULES)
        self.assertEqual(row.decide_by, 'after season')


if __name__ == '__main__':
    unittest.main()
