"""Renewal rows: when each agreement renews or ends, and the cutoff to decide by (R19)."""
import argparse
import json
import re
import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from zoneinfo import ZoneInfo

from tools.site.agreements_in_force import in_force
from tools.site.rule_audit import load_rules

REPO_ROOT = Path(__file__).resolve().parents[2]
NOTICE_WORDS = ('renew', 'declined', 'withdraw')

NO_DECISION = '—'
OUTCOME_ORDER = {'ends': 0, 'renews': 1, 'ended': 2}


@dataclass(frozen=True)
class Renewal:
    world: int
    id: int
    form: str  # "file" | "old"
    teams: list
    labels: list
    first: int
    last: int
    outcome: str  # "renews" | "ends" | "ended"
    decide_by: str
    declined_by: str | None


def _format(moment_utc):
    central = moment_utc.astimezone(ZoneInfo('America/Chicago'))
    return f"{moment_utc:%Y-%m-%d %H:%MZ} ({central:%Y-%m-%d %H:%M} CT)"


def cutoff_text(round_n, state, rules):
    next_round = state['next_round']
    if round_n == next_round['n']:
        return _format(datetime.fromisoformat(next_round['cutoff'].replace('Z', '+00:00')))
    cutoffs = rules['schedule']['round_cutoffs']
    if not 1 <= round_n <= len(cutoffs): return 'after season'
    zone = ZoneInfo(rules['schedule']['timezone'])
    next_time = datetime.fromisoformat(next_round['cutoff'].replace('Z', '+00:00')).astimezone(zone).time()
    local = datetime.combine(datetime.fromisoformat(cutoffs[round_n - 1]).date(), next_time, tzinfo=zone)
    return _format(local.astimezone(timezone.utc)) + f' (rules.json date, {next_time:%H:%M} CT per next cutoff)'


def _file_row(entry, state, rules):
    first, last = entry['in_force']
    declined_by = entry.get('renewal_declined_by')
    last_ended = state['next_round']['n'] - 1
    if declined_by is None:
        window = last - first + 1
        while last < last_ended: first, last = first + window, last + window
        outcome = 'renews'
    else:
        outcome = 'ends' if last >= last_ended else 'ended'
    labels = list(dict.fromkeys(label for _, _, label in entry['links']))
    return Renewal(int(entry['world']), entry['id'], 'file', [p['team'] for p in entry['parties']], labels,
                   first, last, outcome, NO_DECISION if outcome == 'ended' else cutoff_text(last + 1, state, rules),
                   declined_by)


def _old_row(entry, state):
    first, last = entry['rounds']
    if entry.get('ends_before') is not None: last = min(last, entry['ends_before'] - 1)
    outcome = 'ends' if last >= state['next_round']['n'] - 1 else 'ended'
    return Renewal(int(entry['world']), entry['id'], 'old', [entry['a'], entry['b']], [entry['kind']],
                   first, last, outcome, NO_DECISION, None)


def renewals(state, rules):
    rows = [_file_row(entry, state, rules) for entry in state.get('agreement_files', [])
            if entry.get('status') == 'signed']
    rows += [_old_row(entry, state) for entry in state.get('agreements', [])]
    return sorted(rows, key=lambda row: (row.world, OUTCOME_ORDER[row.outcome], row.id))


def notices(state):
    by_world = {}
    for item in state.get('race_control', []):
        if not any(word in item['text'].lower() for word in NOTICE_WORDS): continue
        found = re.search(r'World (\d+)', item['text'])
        by_world.setdefault(int(found.group(1)) if found else None, []).append(f"{item['at']} {item['text']}")
    return by_world


def rule_dependencies(rules, state, game_rules):
    next_n = state['next_round']['n']
    result = []
    for rule in rules:
        file_ids = in_force({**state, 'agreements': []}, rule['world'], rule['partner_team'], next_n, label=rule['needs_label'])
        old_ids = in_force({**state, 'agreement_files': []}, rule['world'], rule['partner_team'], next_n, label=rule['needs_label'])
        open_ids = {row.id for row in renewals(state, game_rules)
                    if row.form == 'file' and row.outcome == 'renews' and row.last == next_n - 1}
        if not file_ids and not old_ids:
            verdict = f'DELETE BEFORE {cutoff_text(next_n, state, game_rules)}'
        else:
            verdict = 'ok: ' + ', '.join([f'#{i}' for i in file_ids] + [f'old #{i}' for i in old_ids])
            if not old_ids and set(file_ids) <= open_ids:
                verdict += f' (only if it renews; decide by {cutoff_text(next_n, state, game_rules)})'
        result.append((rule['id'], rule['world'], verdict))
    return result


def _table(header, body):
    widths = [max(len(str(line[i])) for line in [header, *body]) for i in range(len(header))]
    return [' | '.join(str(cell).ljust(w) for cell, w in zip(line, widths)).rstrip() for line in [header, *body]]


def _footer(state, world):
    ids_by_status = {}
    for entry in state.get('agreement_files', []):
        if int(entry['world']) == world and entry['status'] != 'signed':
            ids_by_status.setdefault(entry['status'], []).append(entry['id'])
    return 'not signed: ' + (', '.join(f"{len(ids)} {status} ({' '.join(f'#{i}' for i in sorted(ids))})"
                                       for status, ids in sorted(ids_by_status.items())) or 'none')


def _world_section(world, rows, state, notice_lines):
    header = ('id', 'form', 'teams', 'labels', 'rounds', 'outcome', 'decide by', 'declined by')
    body = [(f'old #{r.id}' if r.form == 'old' else f'#{r.id}', r.form, ' / '.join(r.teams), ', '.join(r.labels), f'{r.first}-{r.last}', r.outcome,
             r.decide_by, r.declined_by or '') for r in rows]
    return [f'World {world}', *_table(header, body), *(f'  {line}' for line in notice_lines), _footer(state, world), '']


def format_report(state, game_rules, dependencies):
    rows, by_world_notes = renewals(state, game_rules), notices(state)
    worlds = sorted({r.world for r in rows} | {int(e['world']) for e in state.get('agreement_files', [])}
                    | set(by_world_notes) - {None})
    lines = [f"as_of {state['as_of']}", '']
    for world in worlds:
        lines += _world_section(world, [r for r in rows if r.world == world], state, by_world_notes.get(world, []))
    if None in by_world_notes: lines += ['Notices without a world', *(f'  {n}' for n in by_world_notes[None]), '']
    lines += [f"Rule dependencies for round {state['next_round']['n']}",
              *_table(('rule', 'world', 'status'), [(rule, f'W{world}', verdict) for rule, world, verdict in dependencies])]
    return '\n'.join(lines)


def main(argv=None, load_rules=load_rules):
    parser = argparse.ArgumentParser(description='Show agreement renewals and export-rule dependencies.')
    parser.add_argument('--state', default=str(REPO_ROOT / 'runs/state.json'))
    parser.add_argument('--rules', default=str(REPO_ROOT / 'rules.json'))
    args = parser.parse_args(argv)
    try:
        state = json.loads(Path(args.state).read_text())
        game_rules = json.loads(Path(args.rules).read_text())
    except (OSError, json.JSONDecodeError) as error:
        raise SystemExit(f"cannot read state or rules ({args.state}, {args.rules}): {error}")
    dependencies = rule_dependencies(load_rules(), state, game_rules)
    print(format_report(state, game_rules, dependencies))
    return 1 if any(verdict.startswith('DELETE BEFORE') for _, _, verdict in dependencies) else 0


if __name__ == '__main__':
    sys.exit(main())
