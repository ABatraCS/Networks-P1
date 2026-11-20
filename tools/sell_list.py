#!/usr/bin/env python3
"""What to offer each neighbour in each world: peering, transit, cache access.

Reads the saved read-API state (runs/state.json; refresh it with
`python3 tools/money/fetch.py --out runs`). It prints a list for a person to
act on by hand on the website. It sends nothing and opens no website page.

    python3 tools/sell_list.py [--state runs/state.json] [--out FILE.md]
        [--far-price 0.85] [--near-price 0.85] [--cache-price 0.75]
        [--resell 2:123455] [--round-seconds 10]

Rules applied to every neighbour, in this order:

1. Peering: offer it when no agreement with them covers the next round.
2. Transit, us as provider: only to adjacent-sector teams (team rule: never
   to sector-mates), never to a team we buy transit from. "Far" when we hold
   a cross-ring provider named in --resell (its owner must have agreed to
   resale); otherwise "near" (our sector and the opposite adjacent sector).
3. Cache access: only to parties of a signed shared-cache joint bid who sit
   at that cache's IXP. Nobody else can be served by the cache.

Money columns are estimates from rules.json traffic rates, not measurements.
"""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def relations(state, wid, me, next_round):
    """Per team: links with us that cover next_round, renew into it, or are open offers."""
    out = {}

    def add(team, row):
        out.setdefault(team, []).append(row)

    for a in state.get('agreements', []):  # old form (template offers)
        if str(a['world']) != str(wid) or me not in (a['a'], a['b']):
            continue
        first, last = a['rounds']
        if last < next_round:  # an old-form agreement ends with its term; it never renews (file system, Round 3 update)
            continue
        other = a['b'] if a['a'] == me else a['a']
        role = a['kind'] if a['kind'] != 'transit' else ('we buy' if a['a'] == me else 'we sell')
        add(other, dict(id=a['id'], role=role, price=(a.get('terms') or {}).get('price'), until=last,
                        state='in term, old-form offer id'))
    for f in state.get('agreement_files', []):
        if str(f['world']) != str(wid) or f['status'] not in ('signed', 'open'):
            continue
        alias = dict(zip(f.get('parties_as_written', []), [p['team'] for p in f['parties']]))
        term = f.get('in_force')
        if f['status'] == 'signed':
            if not term or term[1] < next_round - 1:
                continue
            if term[1] >= next_round and term[0] <= next_round:
                status = 'in term'
            elif f.get('renewal_declined_by'):
                continue
            else:
                status = 'renews'
        else:
            unsigned = [p['team'] for p in f['parties'] if not p['signed']]
            status = 'open, waiting on ' + ', '.join(unsigned)
        price = next((float(t[2]) for t in f.get('terms', []) if t[0] == 'price'), None)
        for buyer, seller, kind in f.get('links') or []:
            buyer, seller = alias.get(buyer, buyer), alias.get(seller, seller)
            if me not in (buyer, seller):
                continue
            other = seller if buyer == me else buyer
            role = kind if kind not in ('transit', 'backup') else \
                (f'we buy {kind}' if buyer == me else f'we sell {kind}')
            role = role.replace(' transit', '') if kind == 'transit' else role
            add(other, dict(id=f['id'], role=role, state=status, price=price, until=term[1] if term else None))
    return out


def caches(state, wid, me, world, n_ixps):
    """IXP -> parties of signed shared-cache bids who sit at that IXP."""
    sector_of = {m['team']: m['sector'] for m in world['map']}
    ixps = []
    for h in world.get('hardware', []):
        m = re.search(r'IXP (\d+)', h.get('state', ''))
        if h['key'] == 'shared_cache' and m:
            ixps.append(int(m.group(1)))
    parties = set()
    for f in state.get('agreement_files', []):
        if str(f['world']) == str(wid) and f['status'] == 'signed' and \
                any(t[0] == 'bid' and t[1] == 'shared_cache' for t in f.get('terms', [])):
            teams = [p['team'] for p in f['parties']]
            if teams and teams[0] == me:
                parties.update(teams[1:])
    return {ixp: sorted(t for t in parties if sector_of.get(t) in (ixp, (ixp - 1) % n_ixps)) for ixp in ixps}


def build(state, rules, far_price=1.0, near_price=0.5, cache_price=0.9, resell=None, round_s=10):
    resell = resell or {}
    me, nxt = state['team'], state['next_round']['n']
    n_ixps = rules['world']['ixps']
    t = rules['traffic']
    # Real Mb per round between us and one team, both directions together.
    homes = sum(t['homes_to_other_sectors'].values()) * round_s  # one way, to all other sectors
    per_adjacent = homes / 2 / (2 * rules['world']['ases_per_sector']) * 2
    per_far = homes / 2 / ((n_ixps - 3) * rules['world']['ases_per_sector']) * 2
    share = rules['hardware']['shared_cache']['share']
    cache_mb = sum(t['external'].values()) * round_s * share
    worlds = []
    for wid, world in sorted(state['worlds'].items(), key=lambda kv: int(kv[0])):
        s = world['seat']['sector']
        ai = {m['team'] for m in world['map'] if m.get('ai')}
        rel = relations(state, wid, me, nxt)
        cache = caches(state, wid, me, world, n_ixps)
        providers = [team for team, rows in rel.items()
                     if any(r['role'] == 'we buy' and not r['state'].startswith('open') for r in rows)]
        far_sellers = [p for p in providers if p in resell.get(int(wid), [])]
        cost = {p: next(r['price'] for r in rel[p] if r['role'] == 'we buy') for p in far_sellers}
        rows = []
        for nb in world['neighbours']:
            team, sec = nb['team'], nb['sector']
            where = 'sector-mate' if sec == s else 'adjacent' if sec in ((s - 1) % n_ixps, (s + 1) % n_ixps) else 'cross-ring'
            ixp_list = [s, (s + 1) % n_ixps] if sec == s else [s] if sec == (s - 1) % n_ixps else \
                [(s + 1) % n_ixps] if sec == (s + 1) % n_ixps else []
            have = rel.get(team, [])
            live = [r for r in have if not r['state'].startswith('open')]
            offers = []
            # 1. peering
            if not live:
                if have:
                    offers.append(('Decide on open file', f"#{have[0]['id']}: {have[0]['role']}"
                                   + (f" at ${have[0]['price']:.2f}/Mb" if have[0]['price'] else ''),
                                   'nothing with them covers the next round; ' + have[0]['state']))
                else:
                    offers.append(('Peering', 'offer free peering', 'nothing with them covers the next round'))
            # 2. transit
            if where == 'adjacent' and not any(r['role'].startswith('we buy') and 'backup' not in r['role'] for r in live):
                selling = [r for r in live if r['role'] == 'we sell']
                local = per_adjacent
                pay = max(cost.values(), default=0) or 0
                if selling and far_sellers and (selling[0]['price'] or 0) < pay:
                    offers.append(('Reprice transit before far routes go out',
                                   f"${far_price:.2f}/Mb via {', '.join(far_sellers)}",
                                   f"they already buy at ${selling[0]['price']:.2f} (#{selling[0]['id']}, {selling[0]['state']}), "
                                   f"below our ${pay:.2f} cost: every resold Mb would lose money"))
                elif selling:
                    offers.append(('Keep transit', f"${selling[0]['price']:.2f}/Mb (#{selling[0]['id']})",
                                   f"already buying; {selling[0]['state']}"))
                elif far_sellers:
                    far = per_far * rules['world']['ases_per_sector'] * 1.5  # about six far ASes per cross-ring provider
                    net = far_price * (local + far) - pay * far
                    offers.append(('Transit, far routes', f'${far_price:.2f}/Mb via {", ".join(far_sellers)}',
                                   f'est. +${net:.0f}/round ({local:.0f} Mb local, {far:.0f} Mb resold at ${pay:.2f} cost)'
                               + '; less if they already reach some of those ASes themselves'))
                else:
                    offers.append(('Transit, near routes', f'${near_price:.2f}/Mb (last round\'s price, not a recommendation)',
                                   f'est. +${near_price * local:.0f}/round on {local:.0f} Mb local, more if they reach the other adjacent sector through us'))
            # 3. cache access
            served = [i for i in ixp_list if team in cache.get(i, [])]
            if served:
                mb = cache_mb if len(served) == 1 else cache_mb * (2 - share)  # a second cache serves the same share of what is left
                offers.append(('Peering + cache access (to negotiate)',
                               f'${cache_price:.2f}/Mb of cache traffic at IXP {", ".join(map(str, served))}',
                               f'about {mb:.0f} Mb/round served, worth ${cache_price * mb:.0f} at this price against ${rules["tier1_fee_per_mb"] * mb:.0f} '
                               'of Tier-1 fee saved. Needs a custom file: no template bills cache traffic, and the joint bid set no fee'))
            if team in ai:  # R2: AI seats act after results and 8:00-9:00 CT, so not before tonight's cutoff
                offers = [(k, tm, 'next round at the earliest (AI seat). ' + why) for k, tm, why in offers]
            rows.append(dict(team=team, as_id=nb['as_id'], where=where, ai=team in ai,
                             have=[f"{r['role']} #{r['id']} ({r['state']})" for r in have], offers=offers))
        worlds.append(dict(world=int(wid), seat=world['seat'], cache=cache, far_sellers=far_sellers, rows=rows))
    return dict(team=me, as_of=state.get('as_of'), next_round=state['next_round'], worlds=worlds)


def render(report):
    out = [f"# Sell list for Round {report['next_round']['n']}",
           f"State read {report['as_of']}; cutoff {report['next_round']['cutoff']}. "
           "Check each row on the website before clicking. Estimates, not measurements.", '']
    for w in report['worlds']:
        out += [f"## World {w['world']} (AS{w['seat']['as_id']}, sector {w['seat']['sector']})"]
        out += [f"- Shared cache at IXP {i}: serves {', '.join(p) or 'no listed party'}" for i, p in sorted(w['cache'].items())]
        out += [f"- Far routes to resell: {', '.join(w['far_sellers']) or 'none'}", '',
                '| Team | AS | Where | Have now | Offer | Terms | Why / estimate |', '|---|---|---|---|---|---|---|']
        for r in w['rows']:
            name = r['team'] + (' (AI: offer only, no chat)' if r['ai'] else '')
            have = '; '.join(r['have']) or 'nothing'
            if not r['offers']:
                out.append(f"| {name} | {r['as_id']} | {r['where']} | {have} | none | | |")
            for kind, terms, why in r['offers']:
                out.append(f"| {name} | {r['as_id']} | {r['where']} | {have} | {kind} | {terms} | {why} |")
        out.append('')
    return '\n'.join(out)


def main():
    p = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    p.add_argument('--state', type=Path, default=ROOT / 'runs/state.json')
    p.add_argument('--out', type=Path)
    p.add_argument('--far-price', type=float, default=0.85)
    p.add_argument('--near-price', type=float, default=0.85)
    p.add_argument('--cache-price', type=float, default=0.75)
    p.add_argument('--round-seconds', type=float, default=10)
    p.add_argument('--resell', action='append', default=None, metavar='WORLD:TEAM',
                   help='cross-ring provider whose routes we may resell (default 2:123455)')
    a = p.parse_args()
    resell = {}
    for item in a.resell or ['2:123455']:
        w, team = item.split(':', 1)
        resell.setdefault(int(w), []).append(team)
    report = build(json.loads(a.state.read_text()), json.loads((ROOT / 'rules.json').read_text()),
                   a.far_price, a.near_price, a.cache_price, resell, a.round_seconds)
    text = render(report)
    if a.out:
        a.out.write_text(text + '\n')
    print(text)


if __name__ == '__main__':
    main()
