"""Renewal rows: when each agreement renews or ends, and the cutoff to decide by (R19)."""
from dataclasses import dataclass
from datetime import datetime, timezone
from zoneinfo import ZoneInfo

NO_DECISION = '—'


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
    local = datetime.fromisoformat(cutoffs[round_n - 1]).replace(tzinfo=ZoneInfo(rules['schedule']['timezone']))
    return _format(local.astimezone(timezone.utc)) + ' (rules.json)'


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
                   first, last, outcome, cutoff_text(last + 1, state, rules), declined_by)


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
    return sorted(rows, key=lambda row: (row.world, row.id))
