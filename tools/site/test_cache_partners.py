import copy
import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

from tools.site import cache_partners, server


def fixture():
    seats=[{'as_id':i+1,'sector':i//4,'slot':i%4,'team':f'Team {i+1}','ai':False} for i in range(32)]
    worlds={str(w):{'seat':seats[28], 'map':seats,'hardware':[], 'lots':[]} for w in range(1,5)}
    def lot(key,bids):return {'id':1 if key=='cdn_cache' else 2,'key':key,'name':key,'wins':bids}
    worlds['1']['lots']=[lot('cdn_cache',[{'name':'Team 30','amount':20,'partners':[{'name':'Team 31','share':10,'status':'confirmed'}]},
                                                  {'name':'Team 30','amount':21,'partners':[]}]),
                         lot('shared_cache',[{'name':'Team 28','amount':60,'partners':[{'name':'Team 32','share':15,'status':'confirmed'}]}])]
    worlds['2']['lots']=[lot('cdn_cache',[{'name':'Team 1','amount':30,'partners':[]}])]
    return {'team':'Team 29','as_of':'2026-11-18T19:00:00Z','next_round':{'n':4,'cutoff':'2026-11-20T04:00:00Z'},
            'worlds':worlds,'agreement_files':[],'agreements':[]}


def standings():
    return {'as_of':'After Round 3','round':3,'source':'pasted','teams':[
        {'team':f'Team {i}','rank':i,'season_points':1000-i,'world_points':[i,i,i,i]} for i in range(1,33)]}


class PartnerTest(unittest.TestCase):
    def report(self,s=None):return cache_partners.report(s or fixture(),standings(),{'world':{'ixps':8}})

    def test_seven_per_ixp_wraparound_and_sector_mates_repeated(self):
        w=self.report()['worlds'][0]
        self.assertEqual([p['ixp'] for p in w['placements']],[7,0])
        west,east=[{p['as_id'] for p in x['candidates']} for x in w['placements']]
        self.assertEqual(west,{25,26,27,28,30,31,32})
        self.assertEqual(east,{1,2,3,4,30,31,32})
        self.assertEqual(west&east,{30,31,32})
        self.assertNotIn(29,west|east)

    def test_owner_partner_funder_and_multiple_units(self):
        people={p['as_id']:p for x in self.report()['worlds'][0]['placements'] for p in x['candidates']}
        self.assertEqual(people[30]['private_cache_owner_units'],2)
        self.assertEqual(people[31]['private_cache_owner_units'],0)
        self.assertFalse(people[31]['cache_bids'][0]['serves_if_won'])
        self.assertEqual(people[32]['shared_cache_bid_units'],1)
        self.assertEqual(people[32]['cache_bids'][0]['role'],'partner')
        self.assertEqual(people[32]['cache_bids'][0]['share'],15)
        self.assertEqual(people[1]['cache_bids'],[])
        self.assertEqual(len(people[1]['other_world_cache_bids']),1)
        self.assertEqual(people[1]['activity'],'Visible winning bid')

    def test_rank_is_not_activity_and_unknown_is_not_inactive(self):
        r=self.report();p=r['worlds'][0]['placements'][0]['candidates'][0]
        self.assertEqual(p['rank'],25)
        self.assertEqual(p['activity'],'No visible signal')
        self.assertEqual(p['world_points'],25)
        s=fixture();s['next_round']['n']=5
        self.assertTrue(self.report(s)['ranks_stale'])

    def test_joint_membership_covers_non_cache_lots_owners_and_other_worlds(self):
        s=fixture()
        s['worlds']['2']['lots'].append({'id':9,'key':'cross_ring.ordinary','name':'Ordinary link',
            'wins':[{'name':'Team 30','amount':80,'partners':[{'name':'Team 31','share':35,'status':'confirmed'}]}]})
        worlds=self.report(s)['worlds']
        first={p['as_id']:p for p in worlds[0]['placements'][0]['candidates']}
        second={p['as_id']:p for p in worlds[1]['placements'][0]['candidates']}
        self.assertEqual(len(first[30]['joint_bids']),1) # solo second cache is excluded
        self.assertEqual(first[30]['joint_bids'][0]['role'],'owner')
        self.assertEqual(first[30]['joint_bids'][0]['co_bidders'],['Team 31'])
        self.assertEqual(first[31]['other_world_joint_bids'][0]['share'],35)
        self.assertEqual(second[31]['joint_bids'][0]['key'],'cross_ring.ordinary')
        self.assertEqual(second[31]['joint_bids'][0]['owner'],'Team 30')

    def test_codes_do_not_merge_network_and_networkarena(self):
        s=fixture();s['worlds']['1']['lots'][0]['wins']=[
            {'name':'network','code':'NET','amount':15,'partners':[]},
            {'name':'networkarena','code':'NET','amount':16,'partners':[]}]
        bids=cache_partners.bid_index(s)
        self.assertEqual(bids['network'][0]['amount'],15)
        self.assertEqual(bids['networkarena'][0]['amount'],16)

    def test_saved_load_does_not_request_live_refresh_is_limited_and_failure_is_stale(self):
        reader=Mock(return_value=fixture());clock=Mock(return_value=0)
        with tempfile.TemporaryDirectory() as tmp:
            path=Path(tmp)/'state.json';path.write_text(json.dumps(fixture()))
            check=cache_partners.PartnerCheck([tmp],reader,clock)
            status,data=check.get();self.assertEqual(status,200);self.assertFalse(data['live']);reader.assert_not_called()
            status,data=check.get(True);self.assertEqual(status,200);self.assertTrue(data['live']);reader.assert_called_once()
            self.assertEqual(json.loads(path.read_text())['as_of'],fixture()['as_of'])
            clock.return_value=10;self.assertEqual(check.get(True)[0],429);self.assertEqual(reader.call_count,1)
            clock.return_value=31;reader.side_effect=ValueError('secret diagnostic')
            status,data=check.get(True);self.assertEqual(status,503);self.assertFalse(data['live'])
            self.assertEqual(data['report']['as_of'],fixture()['as_of'])
            self.assertNotIn('secret',json.dumps(data))

    def test_endpoint_needs_explicit_refresh_parameter(self):
        with patch.object(cache_partners,'read_live',return_value=fixture()) as reader:
            handler=object.__new__(server.make_handler([]));handler.path='/api/cache-partners'
            status,_,body=handler._route();self.assertEqual(status,200);reader.assert_not_called()
            handler.path='/api/cache-partners?refresh=1'
            status,_,body=handler._route();self.assertEqual(status,200);self.assertTrue(json.loads(body)['live'])
            reader.assert_called_once()

    @unittest.skipUnless(shutil.which('node'),'Node required')
    def test_ui_renders_placements_filters_and_refresh_failure(self):
        page=Path(__file__).with_name('hardware.html').read_text()
        script=re.search(r'<script>(.*?)</script>',page,re.S)[1].split('  async function load()')[0]
        setup=r'''
const assert=require('node:assert/strict');
class Element{constructor(){this.children=[];this.value='';this.checked=false;this.textContent=''}setAttribute(){}append(...xs){this.children.push(...xs)}replaceChildren(...xs){this.children=xs} }
global.Node=Element;const nodes=new Map();const elem=id=>{if(!nodes.has(id))nodes.set(id,new Element());return nodes.get(id)};
global.document={createElement:()=>new Element(),getElementById:elem,querySelector:elem};
const text=x=>x instanceof Element?x.textContent+' '+x.children.map(text).join(' '):String(x);
elem('partner-world').value='all';let calls=[];
global.fetch=async url=>{calls.push(url);return {text:async()=>JSON.stringify({live:false,report:REPORT,error:url.includes('refresh')?'API offline':undefined})}};
global.setInterval=()=>{throw Error('Polling forbidden')};
'''.replace('REPORT',json.dumps(self.report()))
        checks=r'''
(async()=>{
 await loadPartners();assert.equal(calls[0],'/api/cache-partners');
 assert.equal(elem('partner-cards').children.length,8);
 assert.match(text(elem('partner-cards')),/IXP 0/);assert.match(text(elem('partner-cards')),/funder only/);
 assert.match(text(elem('partner-cards')),/Joint bids here/);assert.match(text(elem('partner-cards')),/with Team 31/);
 assert.match(text(elem('partner-cards')),/own share 10 cr/);
 assert.match(text(elem('partner-cards')),/#30/);assert.match(elem('partner-rank-source').textContent,/user-pasted/);
 elem('partner-world').value='1';renderPartners(partnerData);assert.equal(elem('partner-cards').children.length,2);assert.equal(calls.length,1);
 elem('partner-search').value='Team 30';renderPartners(partnerData);assert.doesNotMatch(text(elem('partner-cards')),/Team 25/);
 await loadPartners(true);assert.equal(calls[1],'/api/cache-partners?refresh=1');
 assert.match(elem('partner-status').textContent,/saved data shown/);assert.equal(elem('partner-refresh').disabled,false);
})().catch(e=>{console.error(e);process.exitCode=1});
'''
        run=subprocess.run(['node','-e',setup+script+checks],text=True,capture_output=True)
        self.assertEqual(run.returncode,0,run.stderr)


if __name__=='__main__':unittest.main()
