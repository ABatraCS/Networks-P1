# Group fate.py's "dropped or Tier-1" lines by destination AS: Mb Policy-dropped, LinkDrop and sent to the Tier-1, by class.
# Usage: python3 -I fate.py W.jsonl OUR_AS > fate.txt; python3 -I reach_gaps.py fate.txt runs/state.json WORLD
# Policy drops are destinations our switch had no non-Tier-1 route to. Subnets 73-76 are the second shared cache.
import re, sys, json, collections
fate_path, state_path, world = sys.argv[1], sys.argv[2], sys.argv[3]
state = json.load(open(state_path))
team = {m['as_id']: m.get('team') for m in state['worlds'][world]['map']}
neighbours = {n['as_id'] for n in state['worlds'][world]['neighbours']}
CACHE_APPS = ('cache', '73', '74', '75', '76')
by_dest = collections.defaultdict(collections.Counter)
for line in open(fate_path):
    m = re.match(r'\s+(\S+) -> AS(\d+): total ([\d.]+); (.*)', line)
    if not m: continue
    app, dest, rest = m.group(1), int(m.group(2)), m.group(4)
    cls = ('Calls' if 'Calls' in app or app == 'Zoom' else 'Trading' if app == 'JaneSt'
           else 'cache' if app in CACHE_APPS else 'WebVideo')
    for part in rest.split(', '):
        outcome, mb = part.rsplit(' ', 1)
        kind = ('Policy' if 'Policy' in outcome else 'Link' if 'LinkDrop' in outcome
                else 'T1' if outcome.startswith('T1') else outcome.split('@')[0])
        by_dest[dest][(cls, kind)] += float(mb)
print(f'{"AS":>4} {"team":18} {"nb":3} {"WV pol":>7} {"Trd pol":>7} {"Calls T1":>8} {"Link":>6} {"cache pol":>9}')
totals = collections.Counter()
rows = sorted(by_dest.items(), key=lambda kv: -sum(v for (c, k), v in kv[1].items() if k == 'Policy' and c != 'cache'))
for dest, c in rows:
    cols = {'wv': c[('WebVideo', 'Policy')], 'trading': c[('Trading', 'Policy')], 'calls_t1': c[('Calls', 'T1')],
            'link': sum(v for (cl, k), v in c.items() if k == 'Link'), 'cache': c[('cache', 'Policy')]}
    totals.update(cols)
    print(f'{dest:>4} {str(team.get(dest, "?"))[:18]:18} {"Y" if dest in neighbours else "":3} '
          f'{cols["wv"]:7.1f} {cols["trading"]:7.2f} {cols["calls_t1"]:8.2f} {cols["link"]:6.1f} {cols["cache"]:9.1f}')
print('TOTAL', {k: round(v, 1) for k, v in totals.items()})
