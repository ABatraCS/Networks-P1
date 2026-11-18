"""Dollar accounting and rendered auction scenarios, including source inconsistencies."""
import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.site.hardware import cache_value, company_gain, summarize_replay


class ValuationTest(unittest.TestCase):
    def test_cache_does_not_discount_the_whole_tier1_bill(self):
        first = cache_value(300, .4, 1.5, 3, 10)
        self.assertEqual(first['fee_saving'],180)
        self.assertEqual(first['conditional_low'],162)
        second = cache_value(300,.4,1.5,0,10,1)
        self.assertEqual(second['fee_saving'],108)
        self.assertEqual(first['marginal_share']+second['marginal_share'],.64)

    def test_company_gain_is_competitive_and_invalid_q_is_unknown(self):
        statement={'q':{'Zoom':.5},'companies':{'Zoom':400}}
        self.assertAlmostEqual(company_gain(statement,'Zoom',1600,.5),1600/1.75-400)
        statement['q']['Zoom']=1.005
        self.assertIsNone(company_gain(statement,'Zoom',1600,.1))

    def test_incoming_egress_precedes_our_first_packet_snapshot(self):
        # The foreign switch's egress is seen before ingress reveals packet
        # identity. Validate the full meter, without dropping incoming bytes.
        frames=[]
        def event(kind,data,t=0): frames.append({'at_ns':t,'event':{kind:data}})
        event('SwitchAdded',{'id':51,'owner':5})
        event('SwitchAdded',{'id':1000,'owner':100})
        event('LinkAdded',{'id':1,'a':{'Switch':1000},'b':{'Switch':51},'a_port':0,'b_port':2,
                          'config':{'bandwidth_bps':4000000}})
        event('PacketEgress',{'switch':1000,'packet_id':1,'link':1,'size_bytes':1000},1)
        event('PacketIngress',{'switch':51,'port':2,'packet':{'id':1,'kind':0,'size_bytes':1000,
             'ip_src':int.from_bytes(bytes([10,250,1,1]),'big'),
             'ip_dst':int.from_bytes(bytes([10,5,1,1]),'big')}},2)
        event('PacketDelivered',{'packet_id':1},3)
        frames.append({'summary':{'last_at_ns':10000000000}})
        with tempfile.TemporaryDirectory() as tmp:
            folder=Path(tmp); replay=folder/'replay.jsonl'; readings=folder/'readings.csv'
            replay.write_text('\n'.join(json.dumps(f) for f in frames))
            readings.write_text('from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned\n100,Tier1,5,JAL,0,0,10,1,Web,10000,10000,0,0,0\n')
            with patch('tools.site.hardware.export_path',return_value=replay),patch('tools.site.hardware.CACHE',folder/'cache'):
                result=summarize_replay(replay,5,{'network':{'tier1_link':{'capacity_mbps':40}},'classes':[],
                    'hardware':{'repair_crew':{'outage_factor':.5}}},readings)
        self.assertAlmostEqual(result['meter_difference_fraction'],0)
        self.assertAlmostEqual(result['external_mb'],.08)
        self.assertAlmostEqual(result['external_delivered_mb'],.08)

    @unittest.skipUnless(shutil.which('node'),'Node required for page rendering')
    def test_page_handles_errors_and_slider_scenarios(self):
        page=Path(__file__).with_name('hardware.html').read_text()
        script=re.search(r'<script>(.*?)</script>',page,re.S)[1].split('  async function load()')[0]
        stub=r'''
const assert=require('node:assert/strict');
class Element {
 constructor(){this.children=[];this.textContent='';this.value='';}
 setAttribute(){} append(...xs){this.children.push(...xs);} replaceChildren(...xs){this.children=xs;}
}
global.Node=Element;
const nodes=new Map(); const elem=id=>{if(!nodes.has(id))nodes.set(id,new Element());return nodes.get(id);};
global.document={createElement:()=>new Element(),getElementById:elem,querySelector:elem};
const text=x=>x instanceof Element ? x.textContent+' '+x.children.map(text).join(' ') : String(x);
elem('service-price').value='0.9';elem('cache-partners').value='3';elem('horizon').value='1';
'''
        checks=r'''
renderAnalysis({worlds:[{world:1,error:'Missing replay'}],rounds_remaining:6,basis:'conditional'});
assert.ok(elem('analysis-status').textContent.includes('Missing replay'));
assert.ok(text(elem('advanced')).includes('Shared cache'));
assert.ok(text(elem('evidence')).includes('$108'));
elem('service-price').value='1.0';renderAnalysis(analysisData);
assert.ok(text(elem('evidence')).includes('$120'));
assert.ok(!text(elem('direct')).includes('NaN'));
'''
        run=subprocess.run(['node','-e',stub+script+checks],capture_output=True,text=True)
        self.assertEqual(run.returncode,0,run.stderr)


if __name__=='__main__': unittest.main()
