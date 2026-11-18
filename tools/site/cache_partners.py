"""Shared-cache candidates by installation IXP. Manual read-API refresh only."""
import json
import os
import subprocess
import tempfile
import threading
import time
from pathlib import Path

from tools.site.urgent import read_live
from tools.traffic.routes import agreement_links

ROOT = Path(__file__).resolve().parents[2]
STANDINGS = ROOT / 'a4-notes/auction-2-standings-r3.json'
REFRESH_SECONDS = 30
CACHE_KEYS = {'cdn_cache', 'shared_cache'}


def bid_index(state):
    """Key by exact team name, never the ambiguous three-letter code."""
    index = {}
    for w, world in state['worlds'].items():
        for lot in world.get('lots', []):
            for bid in lot.get('wins', []):
                members = [(bid.get('name'), 'owner', None, None)]
                for p in bid.get('partners', []):
                    if isinstance(p, str): members.append((p, 'partner', None, None))
                    else: members.append((p.get('name'), 'partner', p.get('share'), p.get('status')))
                for name, role, share, status in members:
                    if not name: continue
                    index.setdefault(name, []).append({
                        'world':int(w), 'lot_id':lot['id'], 'key':lot['key'], 'lot':lot['name'],
                        'owner':bid.get('name'), 'role':role, 'amount':bid['amount'],
                        'share':share, 'partner_status':status, 'at':bid.get('at'),
                        'serves_if_won': lot['key']=='shared_cache' or (lot['key']=='cdn_cache' and role=='owner'),
                        'co_bidders':[n for n,_,_,_ in members if n and n != name]})
    return index


def report(state, standings=None, rules=None):
    standings = standings if standings is not None else json.loads(STANDINGS.read_text())
    rules = rules if rules is not None else json.loads((ROOT/'rules.json').read_text())
    ranked = {t['team']:t for t in standings['teams']}
    bids = bid_index(state)
    n = rules['world']['ixps']
    result = []
    for wid, world in sorted(state['worlds'].items(), key=lambda x:int(x[0])):
        w = int(wid); seat = world['seat']; sector = seat['sector']
        links = agreement_links(state, wid, state['next_round']['n'])
        placements = []
        for side, ixp in [('west',sector),('east',(sector+1)%n)]:
            candidates = []
            for p in world['map']:
                if p['as_id']==seat['as_id'] or p['sector'] not in (ixp,(ixp-1)%n): continue
                team = p.get('team'); rank = ranked.get(team)
                all_bids = bids.get(team, [])
                local = [b for b in all_bids if b['world']==w]
                local_cache = [b for b in local if b['key'] in CACHE_KEYS]
                other_cache = [b for b in all_bids if b['world']!=w and b['key'] in CACHE_KEYS]
                relevant = [l for l in links if {l['buyer'],l['seller']}=={state['team'],team}]
                # A party's signature is an observed action, even if the whole
                # agreement is still pending. Do not equate it with coverage.
                signatures = [f['id'] for f in state.get('agreement_files', [])
                              if int(f['world'])==w and f.get('status') in ('open','signed')
                              and any(x.get('team')==team and x.get('signed') for x in f.get('parties',[]))]
                active = [dict(id=l['id'],kind=l['kind']) for l in relevant if l['active']]
                pending = [dict(id=l['id'],kind=l['kind']) for l in relevant if l['status']=='open']
                candidates.append({**p, 'sector_mate':p['sector']==sector,
                    'rank':rank['rank'] if rank else None,
                    'season_points':rank['season_points'] if rank else None,
                    'world_points':rank['world_points'][w-1] if rank else None,
                    'cache_bids':local_cache, 'other_world_cache_bids':other_cache,
                    'joint_bids':[b for b in local if b['co_bidders']],
                    'other_world_joint_bids':[b for b in all_bids if b['world']!=w and b['co_bidders']],
                    'other_bids':[b for b in local if b['key'] not in CACHE_KEYS],
                    'all_world_bid_count':len(all_bids), 'signed_files_with_us':signatures,
                    'active_links':active, 'pending_links':pending,
                    'activity': 'Visible winning bid' if all_bids else 'Signature visible' if signatures
                                else 'Current agreement' if active else 'No visible signal',
                    'private_cache_owner_units':sum(b['key']=='cdn_cache' and b['role']=='owner' for b in local_cache),
                    'shared_cache_bid_units':sum(b['key']=='shared_cache' for b in local_cache)})
            candidates.sort(key=lambda p:(p['rank'] is None,p['rank'] or 999,p['as_id']))
            placements.append({'side':side,'ixp':ixp,'candidates':candidates,
                'humans':sum(bool(p.get('team')) and not p.get('ai') for p in candidates),
                'without_visible_cache_service_bid':sum(bool(p.get('team')) and not any(b['serves_if_won'] for b in p['cache_bids']) for p in candidates)})
        result.append({'world':w,'seat':seat,'placements':placements})
    return {'as_of':state['as_of'],'team':state['team'],'worlds':result,
            'standings':{k:v for k,v in standings.items() if k!='teams'},
            'ranks_stale':state['next_round']['n']-1 > standings['round'],
            'limits': 'API bids are current winners only. Joint-bid membership is visible for those bids, across all lots and worlds. Losing/outbid bids, unsigned joint-bid proposals between other teams, login times, other teams’ inventory and full auction history are unavailable. No visible joint bid does not establish that a team has no other commitments. Rank is performance, not proof of activity. Cache bids in another world do not supply a cache here. Shared-cache eligibility also depends on its eventual installation IXP.',
            'hardware_state': {k:state[k] for k in ('team','as_of','next_round','worlds')}}


class PartnerCheck:
    def __init__(self, roots, reader=None, clock=time.monotonic):
        self.roots=[Path(p) for p in roots]
        self.reader=reader or read_live
        self.clock=clock
        self.lock=threading.Lock()
        self.last_attempt=None
        self.last_state=None

    def saved(self):
        if self.last_state is not None: return report(self.last_state)
        for root in self.roots:
            path=root/'state.json'
            if path.exists(): return report(json.loads(path.read_text()))
        return None

    def persist(self,state):
        if not self.roots: return
        root=next((p for p in self.roots if (p/'state.json').exists()),self.roots[0])
        root.mkdir(parents=True,exist_ok=True)
        temporary=None
        try:
            with tempfile.NamedTemporaryFile(mode='w',dir=root,delete=False) as f:
                temporary=Path(f.name);json.dump(state,f,indent=1);f.write('\n')
            os.replace(temporary,root/'state.json')
        finally:
            if temporary: temporary.unlink(missing_ok=True)

    def get(self,refresh=False):
        with self.lock:
            if not refresh:
                return 200, {'live':False,'report':self.saved(),'mode':'saved'}
            now=self.clock()
            if self.last_attempt is not None and now-self.last_attempt < REFRESH_SECONDS:
                return 429, {'live':False,'error':'One manual refresh per 30 seconds. No new API request was made.', 'report':self.saved()}
            self.last_attempt=now
            try:
                state=self.reader()
                data=report(state)
                self.persist(state)
                self.last_state=state
                return 200, {'live':True,'report':data,'mode':'refreshed'}
            except (OSError,ValueError,KeyError,TypeError,subprocess.TimeoutExpired):
                return 503, {'live':False,'error':'Refresh failed; showing the saved snapshot. Check the local server network and read-API configuration.', 'report':self.saved()}
