"""Per partner: which routes our switch announces to it and whether our shared cache serves it.

Read-only. Mirrors examples/a4_switch/src/policy.rs (announce_with) over route
classes, using the same inputs the switch build reads: signed.txt and
cache_access.txt (through tools/sync_sales.py's helpers, so "signed for round
n" means the same thing here as in the sync), PAID_PROVIDERS,
PEER_SWAP_EXPORTS and LAST_RESORT_PROVIDERS from src/policy_rules.rs, and
OUR_AS / PARTNERS from src/cache_access.rs. The files are reread on every
call. The platform's label for a partner is not in the state, so it is
derived from the legs that cover the next round (peer + transit was labelled
"peer" in Round 3 logs; see examples/a4_switch/README.md).
"""
import json
import re
from pathlib import Path

from tools import sync_sales as ss

ROOT = Path(__file__).resolve().parents[2]
SWITCH = ROOT / 'examples/a4_switch'
ORDINARY = ('customer', 'peer', 'provider')


def money(micros):
    return f'${micros / 1e6:.2f}' if micros is not None else '?'


def _code(text):
    """Rust source without // comments."""
    return '\n'.join(line.split('//')[0] for line in text.splitlines())


def _block(code, name):
    m = re.search(rf'{name}\s*:[^=]*=\s*&?\[(.*?)\]\s*;', code, re.S)
    return m.group(1) if m else ''


def read_tables(switch=SWITCH, root=ROOT):
    """The switch's tables, parsed from its source and lists."""
    rules = _code((switch / 'src/policy_rules.rs').read_text())
    access = _code((switch / 'src/cache_access.rs').read_text())
    providers = {}
    for m in re.finditer(r'PaidProvider\s*\{\s*our_as:\s*(\d+),\s*neighbour:\s*(\d+),\s*cost_micros:\s*([\d_]+),'
                         r'\s*local_only:\s*(true|false),\s*never_resold:\s*(true|false)\s*\}', _block(rules, 'PAID_PROVIDERS')):
        providers[(int(m[1]), int(m[2]))] = dict(cost=int(m[3].replace('_', '')), local_only=m[4] == 'true',
                                                 never_resold=m[5] == 'true')
    consts = {m[1]: [int(x) for x in re.findall(r'\d+', m[2])]
              for m in re.finditer(r'const\s+(\w+)\s*:\s*&\[u32\]\s*=\s*&\[([^\]]*)\]', rules)}
    nums = lambda s: consts[s.strip()] if s.strip() in consts else [int(x) for x in re.findall(r'\d+', s)]
    swaps = [dict(our_as=int(m[1]), to=nums(m[2]), dests=nums(m[3]))
             for m in re.finditer(r'PeerSwapExport\s*\{\s*our_as:\s*(\d+),\s*to:\s*(&\[[^\]]*\]|\w+),\s*dests:\s*(&\[[^\]]*\]|\w+)\s*\}',
                                  _block(rules, 'PEER_SWAP_EXPORTS'))]
    last_resort = {(int(a), int(b)) for a, b in re.findall(r'\((\d+),\s*(\d+)\)', _block(rules, 'LAST_RESORT_PROVIDERS'))}
    our_as = {int(w): int(a) for w, a in re.findall(r'\((\d+),\s*(\d+)\)', _block(access, 'OUR_AS'))}
    partners = {(int(w), int(a)): t for w, a, t in re.findall(r'\((\d+),\s*(\d+),\s*"([^"]*)"\)', _block(access, 'PARTNERS'))}
    rows, sums = ss.sell_files(root)
    signed_lines = (switch / 'signed.txt').read_text().splitlines()
    buyers, _ = ss.hand_entries(signed_lines, rows)
    signed = {}  # (our_as, their_as) -> entry; W3/W4 entries share AS13 exactly as the build's table does
    for (w, a), (text, price, name) in buyers.items():
        signed.setdefault((our_as[w], a), dict(world=w, their_as=a, price=price, line=text, name=name))
    cache = {}
    for line in (switch / 'cache_access.txt').read_text().splitlines():
        m = ss.CACHE_LINE.match(line)
        if m:
            cache[(int(m['w']), m['team'].strip())] = dict(word=m['word'], line=line.split('#')[0].strip())
    return dict(providers=providers, swaps=swaps, last_resort=last_resort, our_as=our_as, partners=partners,
                signed=signed, cache=cache, sell_rows=rows, sell_sums=sums)


# ------------------------------------------------------------------ policy mirror

def announces(t, me, src, src_rel, to, to_rel):
    """policy::announce_with for a route learned from `src` (label src_rel), announced to `to` (label to_rel).

    Returns (bool, reason). src_rel is own, tier1 or an ordinary label. Peer swaps are destination-specific:
    they are reported as 'direct routes only'.
    """
    if src_rel == 'own':
        return True, 'own blocks'
    if src_rel == 'tier1':
        return False, 'Tier-1 routes are never passed on'
    if src == to:
        return False, 'never back to the neighbour it came from'
    provider = lambda x: t['providers'].get((me, x))
    buyer = lambda x, rel: t['signed'].get((me, x)) if rel in ('customer', 'peer') else None
    to_provider = provider(to)
    to_buyer = buyer(to, to_rel) if not to_provider else None
    from_buyer = buyer(src, src_rel)
    if to_buyer or from_buyer:
        from_provider = provider(src)
        if to_buyer:
            if from_provider:
                return profitable(to_buyer, from_provider)
            if from_buyer:
                return True, 'buyer to buyer'
            if src_rel in ('customer', 'peer'):
                return True, f'signed buyer gets {src_rel} routes'
            return False, 'provider with no PAID_PROVIDERS row (unknown cost): withheld from buyers'
        if to_provider:
            return profitable(from_buyer, to_provider)
        if to_rel in ('customer', 'peer'):
            return True, f'buyer routes go to {to_rel}s'
        return False, 'buyer routes go to a provider only if it has a PAID_PROVIDERS row'
    for (us, nb), p in t['providers'].items():
        if p['local_only'] and us == me and (src == nb or to == nb):
            return False, f'AS{nb} is local-only (PAID_PROVIDERS)'
    if src_rel == 'customer':
        return True, 'customer routes go to everyone'
    if to_rel == 'customer':
        return True, 'customers get everything'
    if to_rel == 'peer' and src_rel == 'peer':
        for rule in t['swaps']:
            if rule['our_as'] == me and to in rule['to'] and src in rule['dests']:
                return True, 'peer swap (PEER_SWAP_EXPORTS): its direct route only'
    return False, f'usual rule: no {src_rel} routes to a {to_rel}'


def profitable(b, p):
    if p['never_resold']:
        return False, 'never resold (PAID_PROVIDERS)'
    if b['price'] is not None and b['price'] >= p['cost']:
        return True, f'buyer price {money(b["price"])} >= cost {money(p["cost"])}'
    return False, f'buyer price {money(b["price"])} < cost {money(p["cost"])}'


# ------------------------------------------------------------------ state

def legs(state, world, n, t):
    """{team: [leg]} for files and old-form agreements with us in `world`; signed legs cover round n."""
    out = {}
    for f in state.get('agreement_files') or []:
        if int(f.get('world', 0)) != world or ss.US not in {p.get('team') for p in f.get('parties') or []}:
            continue
        alias = dict(zip(f.get('parties_as_written') or [], [p.get('team') for p in f.get('parties') or []]))
        signed = ss.signed_for(f, n)
        pending = f.get('status') == 'open'
        if not (signed or pending):
            continue
        row, _ = ss.match(f, t['sell_rows'], t['sell_sums'])
        cat = row['cat'] if row and row['world'] == world else None
        for buyer, seller, kind in [l[:3] for l in f.get('links') or [] if len(l) >= 3]:
            buyer, seller = alias.get(buyer, buyer), alias.get(seller, seller)
            if ss.US not in (buyer, seller):
                continue
            other = seller if buyer == ss.US else buyer
            role = {'peer': 'peer', 'transit': 'provider' if buyer == ss.US else 'customer'}.get(kind, 'backup')
            typ = {'cache': 'cache access', 'near': 'near transit', 'full': 'full transit'}.get(cat) or (
                f'transit we {"buy" if buyer == ss.US else "sell"}' if kind == 'transit' else
                f'backup we {"buy" if buyer == ss.US else "sell"}' if kind == 'backup' else kind)
            out.setdefault(other, []).append(dict(id=f['id'], role=role, type=typ, cat=cat, signed=signed,
                                                  covers=ss.covers(f, n)[1], price=ss.term_price(f), file=f.get('file')))
    for a in state.get('agreements') or []:
        rounds = a.get('rounds') or [0, 0]
        if int(a.get('world', 0)) != world or ss.US not in (a.get('a'), a.get('b')) or not rounds[0] <= n <= rounds[1]:
            continue
        other = a['b'] if a['a'] == ss.US else a['a']
        role = 'peer' if a['kind'] == 'peer' else 'provider' if a['a'] == ss.US else 'customer'
        out.setdefault(other, []).append(dict(id=a['id'], role=role, type=f'old-form {a["kind"]}', cat=None, signed=True,
                                              covers=f'rounds {rounds[0]}-{rounds[1]}', price=None, file=None))
    return out


def label(team_legs):
    """(expected platform label or None, note)."""
    roles = sorted({l['role'] for l in team_legs if l['signed'] and l['role'] in ORDINARY})
    if not roles:
        return None, 'no ordinary link: no routes are exchanged (backup or joint bid only)' if team_legs else ''
    if len(roles) == 1:
        return roles[0], ''
    if 'peer' in roles:
        return 'peer', f'{" + ".join(roles)} legs: expected label peer (Round 3 logs labelled peer + transit as peer)'
    return None, f'{" + ".join(roles)} legs: label unknown'


def build(roots, switch=SWITCH, root=ROOT):
    path = next((Path(r) / 'state.json' for r in roots if (Path(r) / 'state.json').is_file()), None)
    if path is None:
        raise ValueError('no state.json in the roots: run make site to read the API')
    return report(json.loads(path.read_text()), read_tables(switch, root))


def report(state, t):
    n = state['next_round']['n']
    worlds = {}
    world_legs = {int(w): legs(state, int(w), n, t) for w in state['worlds']}
    for wid, world in sorted(state['worlds'].items(), key=lambda x: int(x[0])):
        w = int(wid)
        me = t['our_as'].get(w, world['seat']['as_id'])
        by_as = {s['as_id']: s.get('team') for s in world.get('map') or []}
        by_team = {v: k for k, v in by_as.items() if v}
        all_legs = world_legs[w]
        labels = {team: label(l) for team, l in all_legs.items()}
        # Every team the switch tables or the state tie to us here.
        teams = set(all_legs)
        teams |= {team for (pw, _), team in t['partners'].items() if pw == w}
        # A PAID_PROVIDERS row reaches whoever holds that AS here; show it only if it is a partner here.
        teams |= {by_as.get(a) for (us, a) in t['providers'] if us == me and by_as.get(a) in all_legs}
        teams |= {by_as.get(e['their_as']) for (us, _), e in t['signed'].items() if us == me and by_as.get(e['their_as'])}
        teams |= {team for (cw, team) in t['cache'] if cw == w}
        sources = [(by_team.get(team), team, labels[team][0]) for team in sorted(all_legs) if labels[team][0]]
        rows = []
        for team in sorted(teams, key=lambda x: (by_team.get(x, 999), x)):
            row = partner_row(t, w, me, n, team, by_team.get(team), all_legs.get(team, []),
                              labels.get(team, (None, '')), sources, by_as)
            twin = shared_seat_twin(state, world_legs, w, me, by_team.get(team))
            if twin and row['warnings'] and any('not in signed.txt' in x for x in row['warnings']):
                row['warnings'].append(f'shared AS13 seat: World {7 - w} AS{row["as_id"]} is {twin[0]}, with signed '
                                       f'{", ".join(twin[1])}; a signed.txt line here would also make it a buyer '
                                       '(sync_sales leaves such buyers out; `shared-seat-ok` by hand if acceptable)')
            rows.append(row)
        worlds[wid] = dict(our_as=me, partners=rows)
    return dict(as_of=state['as_of'], team=state['team'], round=n, worlds=worlds,
                sources='examples/a4_switch/signed.txt, cache_access.txt, src/policy_rules.rs, src/cache_access.rs; '
                        'submission/sell/README.md and SHA256SUMS; state.json for agreements')


def shared_seat_twin(state, world_legs, w, me, asn):
    """World 3/4 share our AS13: (team, [signed agreement ids]) at the same AS number in the other world."""
    if me != 13 or w not in (3, 4) or asn is None or str(7 - w) not in state['worlds']:
        return None
    team = next((s.get('team') for s in state['worlds'][str(7 - w)].get('map') or [] if s['as_id'] == asn), None)
    ids = [f'#{l["id"]}' for l in world_legs.get(7 - w, {}).get(team, []) if l['signed']]
    return (team, ids) if team and ids else None


def partner_row(t, w, me, n, team, asn, team_legs, lab, sources, by_as):
    rel, label_note = lab
    signed_legs = [l for l in team_legs if l['signed']]
    warnings = []
    granted = []
    entry = t['signed'].get((me, asn)) if asn else None
    provider = t['providers'].get((me, asn)) if asn else None
    sells = [l for l in signed_legs if l['role'] == 'customer']
    buys = [l for l in signed_legs if l['role'] == 'provider']
    # ---- export set
    if rel:
        legs_for = [l for l in signed_legs if l['role'] == rel]
        granted.append(f'label {rel} from ' + ', '.join(f'#{l["id"]} {l["type"]}' for l in legs_for))
    if provider:
        granted.append(f'PAID_PROVIDERS (AS{me}, AS{asn}): cost {money(provider["cost"])}'
                       + (', local-only' if provider['local_only'] else '') + (', never resold' if provider['never_resold'] else ''))
    is_buyer = bool(entry and rel in ('customer', 'peer') and not provider)
    if entry:
        if entry['world'] != w:
            warnings.append(f'signed.txt line "{entry["line"]}" is for World {entry["world"]}, but our seat is AS{me} '
                            f'here too, so it also makes {team} (AS{asn}) a signed buyer here')
        granted.append(f'signed.txt "{entry["line"]}" ({money(entry["price"])}): treated as a buyer'
                       + ('' if is_buyer else ' only when labelled customer or peer and not a paid provider: not in effect'))
    export = dict(own=True, groups={}, tier1=False)
    if rel:
        for src_as, src_team, src_rel in sources:
            if src_team == team or src_as is None:
                continue
            ok, why = announces(t, me, src_as, src_rel, asn, rel)
            group = 'customer' if src_rel == 'customer' or t['signed'].get((me, src_as)) and src_rel == 'peer' else src_rel
            if t['signed'].get((me, src_as)) and src_rel in ('customer', 'peer'):
                src_label = f'{src_rel}, signed buyer'
            else:
                src_label = src_rel
            export['groups'].setdefault(group, []).append(dict(as_id=src_as, team=src_team, rel=src_label, announced=ok, why=why))
    else:
        export['own'] = False
    # ---- mismatches on routes
    if sells and not entry:
        if rel == 'peer':
            warnings.append(f'buys transit from us ({", ".join("#%s" % l["id"] for l in sells)}) but is expected to be labelled peer '
                            'and is not in signed.txt: it gets only our own and customer routes, not the routes it pays for')
        elif rel == 'customer':
            prov = [f'AS{a} {by_as.get(a, "")} at {money(p["cost"])}' for (us, a), p in t['providers'].items()
                    if us == me and not p['local_only'] and any(l['price'] is not None and l['price'] < p['cost'] for l in sells)]
            warnings.append('buys transit from us but is not in signed.txt: as a plain customer it gets every provider '
                            'route that is not local-only, with no price test' + (f' (below cost: {", ".join(prov)})' if prov else ''))
    if entry and entry['world'] == w and not sells:
        warnings.append(f'in signed.txt but no signed transit sale covers Round {n}: it gets buyer exports without paying')
    if entry and entry['world'] == w and sells:
        prices = {l['price'] for l in sells if l['price'] is not None}
        if prices and entry['price'] not in prices:
            warnings.append(f'signed.txt price {money(entry["price"])} differs from the signed file price '
                            f'{", ".join(money(p) for p in sorted(prices))}')
    if entry and rel not in ('customer', 'peer'):
        warnings.append(f'in signed.txt but labelled {rel or "nothing"}: the buyer rules do not apply')
    if provider and not buys and team_legs:
        warnings.append(f'PAID_PROVIDERS has a row for AS{asn} but no signed transit purchase from {team} covers Round {n}'
                        + ('' if any(l['role'] == 'provider' for l in team_legs) else ' (a pending file is not signed)'))
    if buys and not provider:
        warnings.append(f'we buy transit from {team} but PAID_PROVIDERS has no row: its routes go to no signed buyer')
    if label_note and rel is None and signed_legs and any(l['role'] in ORDINARY for l in signed_legs):
        warnings.append(label_note)
    # ---- cache access
    partner_key = (w, asn) in t['partners']
    line = t['cache'].get((w, team))
    cache_files = [l for l in signed_legs if l['cat'] == 'cache']
    entitled = cache_files + sells
    if partner_key:
        word = line['word'] if line else 'allow'
        how = f'cache_access.txt "{line["line"]}"' if line else 'no line in cache_access.txt (default allow)'
        if word == 'allow' and me == 13:
            other = 7 - w
            if any(cw == other and v['word'] == 'block' and t['partners'].get((other, asn)) == cteam
                   for (cw, cteam), v in t['cache'].items()):
                word = 'block'
                how += f'; blocked by the World {other} line for AS{asn} (shared AS13 seat)'
        grant = ', '.join(f'#{l["id"]} {l["type"]}' for l in entitled)
        reason = f'{how}; ' + (f'entitled by {grant}' if entitled else 'no signed cache-access or transit file')
        if word == 'allow' and not entitled:
            warnings.append(f'cache allowed but holds no signed cache-access or transit file for Round {n}')
        if word == 'block' and entitled:
            warnings.append(f'cache blocked but holds {grant}')
        cache = dict(access=word, reason=reason)
    else:
        cache = dict(access='n/a', reason='not a cache partner (no PARTNERS row in src/cache_access.rs): our cache sends it nothing')
        if cache_files:
            warnings.append('signed cache access (' + ', '.join(f'#{l["id"]}' for l in cache_files) +
                            ') but has no PARTNERS row: our cache does not send to it')
    if cache_files and sells:
        warnings.append('cache access and transit both signed: transit already includes the cache, so it pays twice')
    return dict(world=w, as_id=asn, team=team, label=rel, label_note=label_note,
                agreements=[dict(id=l['id'], role=l['role'], type=l['type'], status='signed' if l['signed'] else 'pending',
                                 covers=l['covers'], price=money(l['price']) if l['price'] is not None else None)
                            for l in team_legs],
                buyer=is_buyer, export=export, granted=granted, cache=cache, warnings=warnings)
