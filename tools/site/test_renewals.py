import json
import tempfile
import unittest
from pathlib import Path

import io
from contextlib import redirect_stdout

from tools.site.renewals import cutoff_text, main, notices, renewals, rule_dependencies

RULES_PATH = Path(__file__).resolve().parents[2] / 'rules.json'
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


def state_with(files=(), old=(), next_round=(4, '2026-11-20T04:00:00Z'), race_control=()):
    return {'team': 'JalebiStreet', 'as_of': '2026-11-18T20:27:06Z', 'race_control': list(race_control),
            'next_round': {'n': next_round[0], 'cutoff': next_round[1]},
            'agreement_files': list(files), 'agreements': list(old)}


class CutoffTextTest(unittest.TestCase):
    def test_next_round_uses_state_cutoff_in_utc_and_central(self):
        self.assertEqual(cutoff_text(4, state_with(), RULES), '2026-11-20 04:00Z (2026-11-19 22:00 CT)')

    def test_other_round_uses_rules_json_date_with_the_next_cutoffs_central_time(self):
        rules = {'schedule': {'timezone': 'America/Chicago', 'round_cutoffs': ['2026-11-20T10:00'] * 4 + ['2026-12-02T10:00']}}
        self.assertEqual(cutoff_text(5, state_with(), rules),
                         '2026-12-03 04:00Z (2026-12-02 22:00 CT) (rules.json date, 22:00 CT per next cutoff)')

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
        self.assertIn('2026-11-30 22:00 CT', row.decide_by)
        self.assertIn('(rules.json date', row.decide_by)

    def test_renewing_file_whose_term_is_past_rolls_forward_by_its_length(self):
        [row] = renewals(state_with([agreement_file(7, (1, 2), rounds=2)]), RULES)
        self.assertEqual((row.outcome, row.first, row.last), ('renews', 3, 4))
        self.assertIn('2026-11-30', row.decide_by)

    def test_past_declined_is_ended(self):
        [row] = renewals(state_with([agreement_file(5, (1, 2), declined_by='Rapid Otters', rounds=2)]), RULES)
        self.assertEqual((row.outcome, row.last, row.decide_by), ('ended', 2, '—'))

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

    def test_rows_are_sorted_by_world_then_outcome_then_id(self):
        files = [agreement_file(2, (3, 3), world=2), agreement_file(9, (3, 3), world=1), agreement_file(1, (3, 3), world=2),
                 agreement_file(4, (3, 4), world=1, rounds=2), agreement_file(8, (1, 2), declined_by='X', world=1, rounds=2),
                 agreement_file(3, (3, 3), declined_by='X', world=1)]
        rows = renewals(state_with(files, old=[old_agreement(5, (1, 6), world=1)]), RULES)
        self.assertEqual([(r.world, r.id, r.outcome) for r in rows],
                         [(1, 3, 'ends'), (1, 5, 'ends'), (1, 4, 'renews'), (1, 9, 'renews'), (1, 8, 'ended'),
                          (2, 1, 'renews'), (2, 2, 'renews')])

    def test_round_10_cutoff_is_after_season(self):
        [row] = renewals(state_with([agreement_file(3, (8, 9), rounds=2)]), RULES)
        self.assertEqual(row.decide_by, 'after season')


NOTICE_876 = {'n': 1366, 'at': '2026-11-18T19:24:00Z', 'kind': 'site', 'flag': 'y', 'only_you': True,
              'text': 'Rapid Otters declined to renew agreement No. 876 in World 4. '
                      'It ends after Round 3 unless they undo it before that cutoff.'}
NOTICE_PROPOSED = {'n': 1, 'at': '2026-11-18T02:22:36Z', 'kind': 'site', 'flag': 'y', 'only_you': True,
                   'text': 'Rapid Otters proposed agreement No. 876 in World 4 and named you. '
                           'Read it and sign or decline on Agreements; unsigned, it lapses at the Round 3 cutoff.'}
NOTICE_NO_WORLD = {'n': 2, 'at': '2026-11-18T03:00:00Z', 'kind': 'site', 'flag': 'y', 'only_you': True,
                   'text': 'A party took back its decline of an agreement; it renews.'}

FILE_876 = agreement_file(876, (3, 3), declined_by='Rapid Otters', world=4,
                          teams=('Rapid Otters', 'JalebiStreet'), labels=('transit',))
FILE_498 = agreement_file(498, (3, 4), world=2, rounds=2, teams=('JalebiStreet', 'RedBull'), labels=('transit',))


def export_rule(rule_id, world, partner_team, needs_label='transit'):
    return {'id': rule_id, 'world': world, 'partner_as': 1, 'partner_team': partner_team,
            'needs_label': needs_label, 'kind': 'x', 'also_fires_in': [3]}


class NoticesTest(unittest.TestCase):
    def test_notice_for_876_lands_in_world_4(self):
        state = state_with(race_control=[NOTICE_876, NOTICE_PROPOSED])
        self.assertEqual(notices(state), {4: ['2026-11-18T19:24:00Z ' + NOTICE_876['text']]})

    def test_taking_back_a_decline_is_kept(self):
        undone = dict(NOTICE_876, text='Rapid Otters took back its decline of agreement No. 876 in World 4; it renews.')
        self.assertEqual(list(notices(state_with(race_control=[undone]))), [4])

    def test_notice_without_a_world_is_keyed_none(self):
        self.assertEqual(list(notices(state_with(race_control=[NOTICE_NO_WORLD]))), [None])

    def test_matching_is_case_insensitive(self):
        shouting = dict(NOTICE_876, text='DECLINED in World 2.')
        self.assertEqual(list(notices(state_with(race_control=[shouting]))), [2])


class RuleDependenciesTest(unittest.TestCase):
    def test_w4_export_rules_must_go_when_876_declined(self):
        rules = [export_rule('W4-EXPORT-001', 4, 'Rapid Otters'), export_rule('W4-EXPORT-002', 4, 'Rapid Otters')]
        result = rule_dependencies(rules, state_with([FILE_876]), RULES)
        self.assertEqual([(rule, world) for rule, world, _ in result], [('W4-EXPORT-001', 4), ('W4-EXPORT-002', 4)])
        for _, _, verdict in result:
            self.assertTrue(verdict.startswith('DELETE BEFORE 2026-11-20 04:00Z'), verdict)

    def test_w2_export_002_ok_while_498_in_force(self):
        result = rule_dependencies([export_rule('W2-EXPORT-002', 2, 'RedBull')], state_with([FILE_498]), RULES)
        self.assertEqual(result, [('W2-EXPORT-002', 2, 'ok: #498')])

    def test_ok_says_when_the_only_support_is_a_renewal_still_open_at_the_cutoff(self):
        open_renewal = agreement_file(434, (3, 3), world=2, teams=('JalebiStreet', 'RedBull'), labels=('transit',))
        result = rule_dependencies([export_rule('W2-EXPORT-001', 2, 'RedBull')], state_with([open_renewal]), RULES)
        self.assertEqual(result, [('W2-EXPORT-001', 2, 'ok: #434 (only if it renews; decide by '
                                   '2026-11-20 04:00Z (2026-11-19 22:00 CT))')])

    def test_old_form_support_is_named_old_and_never_open(self):
        old = dict(old_agreement(613, (1, 6), world=2), a='JalebiStreet', b='RedBull', kind='transit')
        result = rule_dependencies([export_rule('W2-EXPORT-001', 2, 'RedBull')], state_with(old=[old]), RULES)
        self.assertEqual(result, [('W2-EXPORT-001', 2, 'ok: old #613')])

    def test_agreement_in_another_world_does_not_count(self):
        result = rule_dependencies([export_rule('W3-EXPORT-001', 3, 'RedBull')], state_with([FILE_498]), RULES)
        self.assertTrue(result[0][2].startswith('DELETE BEFORE'))


class CliTest(unittest.TestCase):
    def run_cli(self, state, rules):
        state_path = Path(self.enterContext(tempfile.TemporaryDirectory())) / 'state.json'
        state_path.write_text(json.dumps(state))
        out = io.StringIO()
        with redirect_stdout(out):
            code = main(['--state', str(state_path), '--rules', str(RULES_PATH)], load_rules=lambda: rules)
        return code, out.getvalue()

    def test_cli_exits_1_when_a_rule_must_go(self):
        code, _ = self.run_cli(state_with([FILE_876], race_control=[NOTICE_876]),
                               [export_rule('W4-EXPORT-001', 4, 'Rapid Otters')])
        self.assertEqual(code, 1)

    def test_cli_exits_0_when_every_rule_is_covered(self):
        code, _ = self.run_cli(state_with([FILE_498]), [export_rule('W2-EXPORT-002', 2, 'RedBull')])
        self.assertEqual(code, 0)

    def test_cli_first_line_is_as_of(self):
        _, output = self.run_cli(state_with([FILE_498]), [])
        self.assertEqual(output.splitlines()[0], 'as_of 2026-11-18T20:27:06Z')

    def test_cli_shows_notice_for_world_with_no_agreement_files(self):
        world_3 = dict(NOTICE_876, text='Someone declined to renew agreement No. 5 in World 3.')
        _, output = self.run_cli(state_with([FILE_498], race_control=[world_3]), [])
        self.assertIn('declined to renew agreement No. 5 in World 3', output)

    def test_cli_footer_names_the_ids_of_unsigned_files(self):
        files = [agreement_file(806, None, status='withdrawn'), agreement_file(811, None, status='withdrawn'),
                 agreement_file(904, None, status='lapsed'), agreement_file(5, (3, 3))]
        _, output = self.run_cli(state_with(files), [])
        self.assertIn('not signed: 1 lapsed (#904), 2 withdrawn (#806 #811)', output)

    def test_cli_marks_old_form_rows_in_the_id_column(self):
        _, output = self.run_cli(state_with(old=[old_agreement(613, (1, 6))]), [])
        self.assertIn('old #613', output)

    def test_cli_prints_notice_and_rule_table(self):
        _, output = self.run_cli(state_with([FILE_876], race_control=[NOTICE_876]),
                                 [export_rule('W4-EXPORT-001', 4, 'Rapid Otters')])
        self.assertIn('declined to renew agreement No. 876', output)
        self.assertIn('W4-EXPORT-001', output)


if __name__ == '__main__':
    unittest.main()
