# Per-neighbour delivery from a readings CSV: Mb crossed, % on time, % late, % lost, per direction.
# Usage: python3 -I nbrates.py readings.csv OUR_AS
import csv, sys, collections
path, us = sys.argv[1], sys.argv[2]
agg = collections.defaultdict(collections.Counter)
for x in csv.DictReader(open(path)):
    if us not in (x['from'], x['to']): continue
    d = 'out' if x['from'] == us else 'in'
    nb = x['to'] if d == 'out' else x['from']
    team = x['to_team'] if d == 'out' else x['from_team']
    for f in ('bytes', 'on_time', 'late', 'lost', 'returned'): agg[(int(nb), team, d)][f] += int(x[f])
for (nb, team, d), v in sorted(agg.items()):
    b = v['bytes'] or 1
    print(f"AS{nb:<3} {team[:18]:18} {d:3} {v['bytes']*8/1e6:8.2f} Mb  on {v['on_time']/b:6.1%}  late {v['late']/b:6.1%}  lost {v['lost']/b:6.1%}  returned {v['returned']*8/1e6:6.2f}")
