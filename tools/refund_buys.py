"""Build the switch's compact refund-buy price table from a saved read-API state."""
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
US = 'JalebiStreet'
# These in-force contracts bill the signed unit price on successful delivery.
# Other payment shapes need review before their price can enter route comparisons.
OTHER_BUYS = {
    (1, 1139): '6d9e000a8a692fb9f2d6d59f6be44d1d8635df290911582623e4670172d42dd7',
    (2, 434): '8c468adf4d27958557f25cda6325ab0cdd7bfc96f7e65cddb34f49566227499e',
    (2, 498): '141baed238ea70ee839a22cf9b572ce57efc0d3fca47457ff7c67c48dd811f5f',
    (2, 2014): '5043ebed892b5dd1008e403d0bf1e509f7fa157b1e93416f9d908ba04a653aa8',
    (3, 1805): '3b747879022e8bdc90c1a89d81588a7df696cf9db62645ef16278caf4dd7b467',
    (3, 2021): '396406f7d9fb86f8e17f9bda5c43920e8c92a522a79cbca49b2262e92bf9908b',
    (4, 1438): '85ff8977268e3124b8d02f28d3d9bf87a0a05824d5fb75c2617c7762c59f5909',
    (4, 2105): '8faacb1211f75aa21c22a979c2cd45ba7e150a43e8b3cd6da68af5654ce13643',
}


def verified_terms(f, root=ROOT):
    """Return agreed numeric terms for the seven reviewed buys; callers check signatures and term."""
    sums = root / 'submission/buy-r9/SHA256SUMS'
    if not sums.exists():
        return None
    known = dict(line.split() for line in sums.read_text().splitlines() if line.strip())
    filename = known.get(f.get('sha256'))
    if not filename or '/' in filename:
        return None
    parties = [p['team'] for p in f['parties']]
    if len(parties) != 2 or parties[0] != US:
        return None
    seller = parties[1]
    expected_name = f'w{f["world"]}_jal_buys_from_{seller.lower().replace(" ", "_")}.wasm'
    if filename != expected_name or f.get('links') != [[US, seller, 'transit']]:
        return None
    fields = f.get('terms') or []
    if any(len(t) != 4 for t in fields):
        return None
    terms = {t[0]: t[3] for t in fields}
    if len(terms) != len(fields):
        return None
    if not {'price', 'refund', 'free'} <= terms.keys() or not all(type(v) is int and v >= 0 for v in terms.values()):
        return None
    if terms['refund'] == 0 or (f.get('cap') or 0) <= 0:
        return None
    return terms


def pair_relations(f):
    aliases = {a: p['team'] for a, p in zip(f.get('parties_as_written', []), f['parties'])}
    for a, b, kind in f.get('links', []):
        a, b = aliases.get(a, a), aliases.get(b, b)
        if US not in (a, b) or kind not in ('transit', 'peer'):
            continue
        # PolicyRouteW relationship from our perspective.
        yield b if a == US else a, 2 if kind == 'peer' else 3 if a == US else 1


def world_maps(state):
    """A missing shared world or map must never prove a route unique."""
    worlds = state.get('worlds', {})
    seats = {1: 5, 2: 29, 3: 13, 4: 13}
    if (state.get('team') != US or set(worlds) != {str(w) for w in seats}
            or not state.get('as_of') or not isinstance(state.get('agreements'), list)
            or not state.get('agreement_files')):
        raise ValueError('refund buys require the complete team state, including all four worlds and both agreement lists')
    teams = {}
    for w, our_as in seats.items():
        world = worlds[str(w)]
        teams[w] = {r['team']: r['as_id'] for r in world.get('map', [])}
        if (world.get('seat', {}).get('as_id') != our_as or teams[w].get(US) != our_as
                or len(teams[w]) != 32 or set(teams[w].values()) != set(range(1, 33))):
            raise ValueError(f'incomplete or mismatched seat map for world {w}')
    return seats, teams


def agreement_inputs(state, root):
    # Import lazily: sync_sales uses verified_terms when updating cache permissions.
    if __package__:
        from .sync_sales import signed_for
    else:
        from sync_sales import signed_for
    n = state['next_round']['n']
    seats, teams = world_maps(state)
    links = defaultdict(list)
    candidates = defaultdict(list)
    for f in state['agreement_files']:
        if f.get('status') != 'signed':
            continue
        required = {'world', 'id', 'parties', 'parties_as_written', 'links', 'in_force', 'renewal_declined_by'}
        if (not required <= f.keys() or not f['parties'] or len(f['parties_as_written']) != len(f['parties'])
                or any(p.get('team') not in teams.get(f['world'], {}) for p in f['parties'])
                or any(len(link) != 3 or link[0] not in f['parties_as_written'] or link[1] not in f['parties_as_written']
                       for link in f['links'])):
            raise ValueError(f'incomplete identity or coverage for signed file #{f.get("id")}')
        if not signed_for(f, n):
            continue
        w = f['world']
        for team, rel in pair_relations(f):
            border = (w, teams[w][team])
            links[border].append((f['id'], rel))
            if rel != 3:
                continue
            terms = verified_terms(f, root)
            if terms:
                candidates[border].append((f['id'], terms['price'], True))
            elif f.get('sha256') and OTHER_BUYS.get((w, f['id'])) == f['sha256']:
                price = next(t[3] for t in f['terms'] if t[0] == 'price')
                candidates[border].append((f['id'], price, False))
    # Old-form deals ended with their explicit term. Round 3 required re-signing
    # them as agreement files (Round-3-update-agent-pickup.md, checklist).
    for a in state['agreements']:
        first, last = a['rounds']
        if not first <= n <= last or (a.get('ends_before') is not None and n >= a['ends_before']):
            continue
        for team, rel in pair_relations({'links': [[a['a'], a['b'], a['kind']]], 'parties': []}):
            links[(a['world'], teams[a['world']][team])].append((a['id'], rel))

    return n, seats, teams, links, candidates


def render(state, root=ROOT):
    n, seats, _, links, candidates = agreement_inputs(state, root)
    rows = []
    for (w, seller), contracts in sorted(candidates.items()):
        border = links[(w, seller)]
        # Charging two transit contracts is materially different from the reviewed price.
        if len(contracts) != 1 or sum(rel == 3 for _, rel in border) != 1:
            continue
        file_id, price, refund = contracts[0]
        # Lowest-numbered active ordinary agreement sets the relation returned by rank.
        rel = min(border)[1]
        # Policy calls contain no world id. Suppress a tuple the same seat and
        # relationship could also match in another world.
        if refund and any(our_as == seats[w] and other != w and
               any(r == rel for _, r in links[(other, seller)]) for other, our_as in seats.items()):
            continue
        rows.append((w, seats[w], seller, rel, price, refund, file_id))
    active = {w for w, _, _, _, _, refund, _ in rows if refund}
    lines = [f'    ({w}, {us}, {seller}, {rel}, {price}, {str(refund).lower()}), // #{file_id}'
             for w, us, seller, rel, price, refund, file_id in rows if w in active]
    return '\n'.join([f'// Generated for round {n}, state as_of {state["as_of"]}.',
                      '&[', *lines, ']', ''])
