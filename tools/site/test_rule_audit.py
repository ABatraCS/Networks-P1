import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

from tools.site import rule_audit
from tools.site.rule_audit import audit, exit_code, format_report, seat_mismatches

W4_RULE = {'id': 'W4-EXPORT-001', 'kind': 'peer_swap', 'our_as': 13, 'to': [18], 'dests': [9, 10],
           'world': 4, 'also_fires_in': [3], 'partner_as': 18, 'partner_team': 'Rapid Otters',
           'needs_label': 'transit'}
LOCAL_RULE = {'id': 'W2-EXPORT-001', 'kind': 'local_only', 'our_as': 29, 'neighbour': 19, 'world': 2,
              'also_fires_in': [], 'partner_as': 19, 'partner_team': '123455', 'needs_label': 'transit'}


def seat(as_id, team):
    return {'as_id': as_id, 'team': team}


def file_with(file_id, world, label, team, status='signed', span=(3, 4), declined_by=None):
    return {'id': file_id, 'world': world, 'status': status,
            'parties': [{'team': 'Jalebi Street', 'signed': True}, {'team': team, 'signed': True}],
            'parties_as_written': ['a', 'b'], 'links': [['a', 'b', label]], 'in_force': list(span),
            'renewal_declined_by': declined_by}


def state_with(files=(), w3_team='Lucky Comets', w4_team='Rapid Otters', w3_seat=13):
    return {'team': 'Jalebi Street', 'as_of': '2026-11-18T20:27Z', 'next_round': {'n': 4},
            'worlds': {'3': {'seat': {'as_id': w3_seat}, 'map': [seat(18, w3_team), seat(9, 'Nine')]},
                       '4': {'seat': {'as_id': 13}, 'map': [seat(18, w4_team), seat(9, 'Nine'), seat(10, 'Ten')]}},
            'agreement_files': list(files), 'agreements': []}


def row_for(rows, world):
    return next(row for row in rows if row.world == world)


class AuditTest(unittest.TestCase):
    def test_w4_rule_in_w3_with_lucky_comets_peering_is_leak_risk(self):
        state = state_with([file_with(1, 3, 'peer', 'Lucky Comets')])
        self.assertEqual(row_for(audit([W4_RULE], state, 4), 3).status, 'LEAK RISK')

    def test_w4_rule_in_w3_without_agreement_is_inert(self):
        self.assertEqual(row_for(audit([W4_RULE], state_with(), 4), 3).status, 'inert')

    def test_w4_rule_without_transit_next_round_is_no_agreement(self):
        state = state_with([file_with(876, 4, 'transit', 'Rapid Otters', span=(3, 3), declined_by='Rapid Otters')])
        self.assertEqual(row_for(audit([W4_RULE], state, 4), 4).status, 'NO AGREEMENT')

    def test_w4_rule_with_transit_next_round_is_intended(self):
        state = state_with([file_with(7, 4, 'transit', 'Rapid Otters')])
        self.assertEqual(row_for(audit([W4_RULE], state, 4), 4).status, 'intended')

    def test_different_team_at_partner_seat_is_team_mismatch(self):
        state = state_with(w4_team='Someone Else')
        self.assertEqual(row_for(audit([W4_RULE], state, 4), 4).status, 'TEAM MISMATCH')

    def test_dest_teams_come_from_the_map_for_peer_swap_and_are_empty_for_local_only(self):
        row = row_for(audit([W4_RULE], state_with(), 4), 4)
        self.assertEqual(row.dest_teams, ['Nine', 'Ten'])
        state = {'team': 'Jalebi Street', 'as_of': 'x', 'next_round': {'n': 4}, 'worlds': {'2': {'seat': {'as_id': 29}, 'map': [seat(19, '123455')]}}}
        self.assertEqual(audit([LOCAL_RULE], state, 4)[0].dest_teams, [])

    def test_missing_world_prints_no_state(self):
        state = state_with()
        del state['worlds']['3']
        rows = audit([W4_RULE], state, 4)
        self.assertEqual((row_for(rows, 3).status, row_for(rows, 3).partner_team, row_for(rows, 3).dest_teams),
                         ('no state', None, []))
        self.assertIn('no state', format_report(rows, state, 4))


class ExitAndOutputTest(unittest.TestCase):
    def test_seat_mismatch_exits_1_and_names_world_and_ids(self):
        state = state_with(w3_seat=12)
        problems = seat_mismatches([W4_RULE], state)
        self.assertEqual(exit_code(audit([W4_RULE], state, 4), problems), 1)
        self.assertTrue(any('W3' in p and '12' in p and '13' in p for p in problems))

    def test_inert_and_intended_only_exit_0(self):
        state = state_with([file_with(7, 4, 'transit', 'Rapid Otters')])
        self.assertEqual(exit_code(audit([W4_RULE], state, 4), seat_mismatches([W4_RULE], state)), 0)

    def test_no_state_row_exits_1(self):
        state = state_with([file_with(7, 4, 'transit', 'Rapid Otters')])
        del state['worlds']['3']
        rows = audit([W4_RULE], state, 4)
        self.assertEqual(exit_code(rows, seat_mismatches([W4_RULE], state)), 1)

    def test_output_starts_with_as_of_then_round(self):
        lines = format_report(audit([W4_RULE], state_with(), 4), state_with(), 4).splitlines()
        self.assertIn('2026-11-18T20:27Z', lines[0])
        self.assertIn('round 4', lines[1])


@unittest.skipUnless(rule_audit.AUDIT_BINARY.is_file(), 'Build a4_export_audit first (make rule-audit)')
class MainWithRealBinaryTest(unittest.TestCase):
    def test_main_audits_a_fixture_state_with_the_real_rules(self):
        state = state_with()
        state['worlds'] = {str(w): {'seat': {'as_id': 0}, 'map': []} for w in (1, 2, 3, 4)}
        with tempfile.TemporaryDirectory() as tmp:
            state_path = Path(tmp) / 'state.json'
            state_path.write_text(json.dumps(state))
            with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()):
                code = rule_audit.main(['--state', str(state_path), '--round', '4'])
        self.assertEqual(code, 1)
        self.assertIn('auditing round 4', out.getvalue())
        self.assertIn('EXPORT-001', out.getvalue())


if __name__ == '__main__':
    unittest.main()
