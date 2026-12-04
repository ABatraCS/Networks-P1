import csv
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.traffic import replay
from tools.traffic.build import meter_duration


def ip(as_id, subnet):
    return (10 << 24) | (as_id << 16) | (subnet << 8) | 1


class ReplayTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.rows = []
        self.add('SwitchAdded', {'id':11,'owner':1})
        self.add('SwitchAdded', {'id':12,'owner':1})
        self.add('SwitchAdded', {'id':1000,'owner':100})
        for i,subnet in enumerate((1,2,3,129,130,131,17,18,19,32)):
            self.add('AppAdded', {'id':i+1,'ip':ip(1,subnet)})
        for n,a,b,rate in ((1,11,12,10_000_000),(2,11,1000,4_000_000)):
            self.add('LinkAdded',{'id':n,'a':{'Switch':a},'b':{'Switch':b},'config':{'bandwidth_bps':rate}})
        self.rules = {'network':{'tier1_link':{'capacity_mbps':40}}, 'classes':[{'name':'Web','home_price_per_mb':1}]}
        self.meters = self.root/'readings.csv'
        self.meters.write_text('bytes,start_s,end_s\n10000,0,10\n')

    def add(self,name,value,time=0):
        self.rows.append({'at_ns':int(time*1e9),'event':{name:value}})

    def packet(self,pid,src,dst):
        self.add('PacketIngress',{'packet':{'id':pid,'kind':0,'ip_src':src,'ip_dst':dst,'size_bytes':1000}})

    def egress(self,pid,link=1,time=1):
        self.add('PacketEgress',{'packet_id':pid,'link':link,'switch':11,'size_bytes':1000},time)

    def analyze(self):
        export = self.root/'export.jsonl'
        export.write_text('\n'.join(json.dumps(r) for r in [*self.rows,{'summary':{'last_at_ns':10_000_000_000}}]))
        with patch.object(replay,'export_path',return_value=export):
            return replay._analyze.__wrapped__(self.root/'replay.simlog',1,self.meters,json.dumps(self.rules),10,())

    def test_unique_customers_repeated_crossings_transit_and_outage_drops(self):
        self.packet(1,ip(1,1),ip(2,17))
        self.packet(1,ip(1,1),ip(2,17))  # repeated switch ingress
        self.packet(2,ip(2,1),ip(3,17))  # transit
        self.packet(3,ip(1,1),ip(1,17))  # own home + own company counted once
        self.egress(1,2)  # reconciles fixed-scale meter bytes
        self.egress(1); self.egress(1); self.egress(2); self.egress(3)
        self.add('LinkFailed',{'id':1},2)
        self.add('PacketDropped',{'at':{'Switch':11},'packet_id':1},3)
        self.add('PacketDropped',{'at':{'Switch':11},'packet_id':1},3) # deduplicated
        self.add('PacketDropped',{'at':{'Switch':999},'packet_id':3},3) # not our drop
        self.add('LinkRestored',{'id':1},4)
        result=self.analyze()
        self.assertEqual(result['packet_count'],2)
        self.assertAlmostEqual(result['tiles']['2']['Web']['mb'],.08)
        self.assertAlmostEqual(result['tiles']['1']['Web']['mb'],.08)
        self.assertAlmostEqual(result['crossing_mb'],.24)
        self.assertAlmostEqual(result['crossing_mbps'],.024)
        self.assertEqual(result['outages'],[[2,4]])
        self.assertAlmostEqual(result['local_dropped_mb']['Web'],.08)
        self.assertAlmostEqual(result['during_outage_home_value'],.08)
        self.assertIsNone(result['counterfactual_lost_dollars'])

    def test_meter_mismatch_is_error_not_invented_scale(self):
        self.packet(1,ip(1,1),ip(2,17));self.egress(1,2)
        self.meters.write_text('bytes,start_s,end_s\n20000,0,10\n')
        with self.assertRaisesRegex(ValueError,'disagree'):
            self.analyze()

    def test_income_uses_own_endpoint_roles_and_reconciles_unallocated(self):
        self.packet(1,ip(1,1),ip(2,17))  # Our home, another AS's company.
        self.packet(2,ip(1,17),ip(2,1))  # Our company, another AS's home.
        self.packet(3,ip(1,1),ip(1,17))  # One packet earns both income streams.
        self.packet(4,ip(1,1),ip(1,129)) # Two paying own-home endpoints.
        self.packet(2,ip(1,17),ip(2,1))  # Repeated ingress does not increase shares.
        self.packet(5,ip(2,1),ip(3,17))  # Transit earns neither own-customer payment.
        self.egress(1,2)
        observed=self.analyze()
        self.assertAlmostEqual(observed['tiles']['1']['Web']['mb'],.16)
        self.assertAlmostEqual(observed['tiles']['1']['Web']['home_mb'],.24)
        self.assertAlmostEqual(observed['tiles']['1']['Web']['company_mb'],.08)
        self.assertAlmostEqual(observed['tiles']['2']['Web']['home_mb'],.08)
        self.assertAlmostEqual(observed['tiles']['2']['Web']['company_mb'],.08)
        rules={'classes':[{'name':'Web','company':'Amazon'},{'name':'Trading','company':'Jane Street'}]}
        statement={'homes':{'Web':64},'companies':{'Amazon':100,'Jane Street':20}}
        original=json.dumps(observed,sort_keys=True)
        allocated=replay.allocate_income(observed,statement,rules)
        own=allocated['tiles']['1']['Web']; remote=allocated['tiles']['2']['Web']
        self.assertAlmostEqual(own['home_dollars'],48)
        self.assertAlmostEqual(remote['home_dollars'],16)
        self.assertAlmostEqual(own['company_dollars'],50)
        self.assertAlmostEqual(remote['company_dollars'],50)
        self.assertEqual(allocated['unallocated']['companies']['Jane Street'],20)
        for kind in ['homes','companies']:
            self.assertAlmostEqual(sum(allocated['allocated'][kind].values())+sum(allocated['unallocated'][kind].values()),
                                   sum(statement[kind].values()))
        self.assertEqual(json.dumps(observed,sort_keys=True),original)

    def test_no_observed_role_never_allocates_income_to_wrong_packets(self):
        self.packet(1,ip(1,1),ip(2,17));self.egress(1,2)
        allocated=replay.allocate_income(self.analyze(),{'homes':{'Web':0},'companies':{'Amazon':80}},
                                        {'classes':[{'name':'Web','company':'Amazon'}]})
        self.assertEqual(allocated['tiles']['2']['Web']['home_dollars'],0)
        self.assertEqual(allocated['tiles']['2']['Web']['company_dollars'],0)
        self.assertEqual(allocated['unallocated']['companies']['Amazon'],80)

    def test_zero_observed_outage_is_not_counterfactual_zero(self):
        self.packet(1,ip(1,1),ip(2,17));self.egress(1,2)
        result=self.analyze()
        self.assertEqual(result['outages'],[])
        self.assertEqual(result['during_outage_home_value'],0)
        self.assertIsNone(result['counterfactual_lost_dollars'])

    def test_duration_requires_contiguous_positive_windows(self):
        for rows,expected in [('0,5\n5,10',10),('0,5\n6,10',None),('0,0',None),('',None)]:
            self.meters.write_text('start_s,end_s\n'+rows)
            self.assertEqual(meter_duration(self.meters),expected)
        self.assertIsNone(meter_duration(None))

    def test_conflicting_replay_copies_rejected(self):
        for sub,content in [('a',b'one'),('b',b'two')]:
            d=self.root/sub;d.mkdir();(d/'replay-w1-r2.simlog').write_bytes(content)
        with self.assertRaisesRegex(ValueError,'Conflicting'):
            replay.find_replay(1,2,[self.root])
