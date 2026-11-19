"""Which agreements with a team run in a given round, read from saved state."""


def team_at(state, world, as_id):
    for seat in state['worlds'][str(world)]['map']:
        if seat['as_id'] == as_id: return seat.get('team')
    return None


def _file_runs_in(entry, round_n):
    first_last = entry.get('in_force')
    if entry.get('status') != 'signed' or not first_last: return False
    first, last = first_last
    return first <= round_n and (round_n <= last or entry.get('renewal_declined_by') is None)


def _file_links(entry):
    team_by_written = {w: p['team'] for w, p in zip(entry['parties_as_written'], entry['parties'])}
    return [(team_by_written.get(a, a), team_by_written.get(b, b), label) for a, b, label in entry['links']]


def _old_runs_in(entry, round_n):
    first, last = entry['rounds']
    ends_before = entry.get('ends_before')
    return first <= round_n <= last and (ends_before is None or round_n < ends_before)


def _links_us_with(team, ours, a, b):
    return {a, b} == {team, ours}


def in_force(state, world, team, round_n, label=None):
    """Ids of agreements between our team and `team` in `world` that run in `round_n`."""
    ours = state['team']
    ids = []
    for entry in state.get('agreement_files', []):
        if str(entry['world']) != str(world) or not _file_runs_in(entry, round_n): continue
        if any(_links_us_with(team, ours, a, b) and label in (None, kind) for a, b, kind in _file_links(entry)):
            ids.append(entry['id'])
    for entry in state.get('agreements', []):
        if str(entry['world']) != str(world) or not _old_runs_in(entry, round_n): continue
        if _links_us_with(team, ours, entry['a'], entry['b']) and label in (None, entry['kind']):
            ids.append(entry['id'])
    return ids
