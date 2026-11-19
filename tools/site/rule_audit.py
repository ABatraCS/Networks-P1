"""Audit each export-policy exception rule in every world it fires in.

Rules come from `target/release/a4_export_audit --rules`; teams and agreements from runs/state.json.
Run: make rule-audit (rebuilds the binary first; running the module directly uses whatever is built)
Options: python3 -m tools.site.rule_audit [--state runs/state.json] [--round N]
"""
import argparse
import json
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

from tools.site.agreements_in_force import in_force, team_at

REPO_ROOT = Path(__file__).resolve().parents[2]
AUDIT_BINARY = REPO_ROOT / 'target/release/a4_export_audit'
FAILING_STATUSES = {'TEAM MISMATCH', 'LEAK RISK', 'NO AGREEMENT', 'no state'}
BUILD_HINT = 'build it with: cargo build --locked --release --no-default-features --bin a4_export_audit'


@dataclass(frozen=True)
class AuditRow:
    rule: str
    world: int
    partner_team: str | None
    dest_teams: list
    status: str


def _status(rule, world, state, round_n):
    partner_team = team_at(state, world, rule['partner_as'])
    if world == rule['world']:
        if partner_team != rule['partner_team']: return partner_team, 'TEAM MISMATCH'
        if not in_force(state, world, rule['partner_team'], round_n, label=rule['needs_label']):
            return partner_team, 'NO AGREEMENT'
        return partner_team, 'intended'
    return partner_team, 'LEAK RISK' if in_force(state, world, partner_team, round_n) else 'inert'


def _row(rule, world, state, round_n):
    if str(world) not in state['worlds']: return AuditRow(rule['id'], world, None, [], 'no state')
    partner_team, status = _status(rule, world, state, round_n)
    dests = rule.get('dests', []) if rule['kind'] == 'peer_swap' else []
    return AuditRow(rule['id'], world, partner_team, [team_at(state, world, d) for d in dests], status)


def _worlds_of(rule):
    return [rule['world'], *rule['also_fires_in']]


def audit(rules, state, round_n):
    return [_row(rule, world, state, round_n) for rule in rules for world in _worlds_of(rule)]


def seat_mismatches(rules, state):
    return [f"W{world} seat is AS {state['worlds'][str(world)]['seat']['as_id']} but {rule['id']} expects AS {rule['our_as']}"
            for rule in rules for world in _worlds_of(rule)
            if str(world) in state['worlds'] and state['worlds'][str(world)]['seat']['as_id'] != rule['our_as']]


def exit_code(rows, seat_problems):
    return 1 if seat_problems or any(row.status in FAILING_STATUSES for row in rows) else 0


def format_report(rows, state, round_n):
    header = ('rule', 'world', 'partner team', 'dest teams', 'status')
    body = [(r.rule, f'W{r.world}', r.partner_team or '', ', '.join(t or '?' for t in r.dest_teams), r.status) for r in rows]
    widths = [max(len(line[i]) for line in [header, *body]) for i in range(len(header))]
    table = [' | '.join(cell.ljust(w) for cell, w in zip(line, widths)).rstrip() for line in [header, *body]]
    return '\n'.join([f"state as_of {state['as_of']}", f'auditing round {round_n}', '', *table])


def load_rules():
    if not AUDIT_BINARY.exists():
        raise SystemExit(f'{AUDIT_BINARY} is missing; {BUILD_HINT}')
    result = subprocess.run([AUDIT_BINARY, '--rules'], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if result.returncode != 0:
        raise SystemExit(f'{AUDIT_BINARY} --rules failed ({result.stderr.strip()}); {BUILD_HINT}')
    return json.loads(result.stdout)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--state', default=str(REPO_ROOT / 'runs/state.json'))
    parser.add_argument('--round', type=int, dest='round_n')
    args = parser.parse_args(argv)
    state = json.loads(Path(args.state).read_text())
    round_n = args.round_n if args.round_n is not None else state['next_round']['n']
    rules = load_rules()
    rows = audit(rules, state, round_n)
    print(format_report(rows, state, round_n))
    seat_problems = seat_mismatches(rules, state)
    for problem in seat_problems: print(f'SEAT MISMATCH: {problem}', file=sys.stderr)
    return exit_code(rows, seat_problems)


if __name__ == '__main__':
    sys.exit(main())
