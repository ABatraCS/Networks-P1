"""Keep unrelated Policy failures while excluding supported Tier-1 cost drops."""
import copy
import json
import unittest
from pathlib import Path

from tools.network.build import analyze
from tools.network.intentional import CACHE_GATE_PROGRAM_SHA256, CostDropClassifier, FLAG, KEY, PROGRAM_SHA256, program_digest
from tools.network.test_build import complete, frame, topology

PROGRAM = json.loads(Path(__file__).with_name('fixtures').joinpath('tier1-program.json').read_text())
GATE_PROGRAM = json.loads(Path(__file__).with_name('fixtures').joinpath('tier1-cache-gate-program.json').read_text())


def entry(identifier, key, action, prefix=64, priority=0):
    return dict(id=identifier, key=key, action=action, prefix_len=prefix, priority=priority)


def install():
    return dict(switch=51, program=copy.deepcopy(PROGRAM), tables=[
        dict(table_id=1, kind='Lpm', entries=[entry(FLAG|10, 0, {'SetEgress': {'port': 2}}, 0)]),
        dict(table_id=2, kind='Exact', entries=[entry(11, 1, {'SetQueue': {'queue': 1}})]),
        dict(table_id=3, kind='Exact', entries=[]),
        dict(table_id=4, kind='Exact', entries=[entry(KEY|1, KEY|1, 'Drop')]),
    ])


def packet_ingress(**changes):
    packet=dict(id=1,kind=0,ip_src=0x0a050101,ip_dst=0x0a060101,ip_proto=0,ip_ttl=32,size_bytes=1000)
    packet.update(changes)
    return dict(switch=51,port=3,packet=packet)


def analyzed(program=None, arrival=None, reason='Policy', drop_at=.2, drop_switch=51, changes=()):
    events=topology()+[frame('ProgramInstalled',program or install()),*changes,
        frame('PacketIngress',arrival or packet_ingress(),.2),
        frame('PacketDropped',dict(at={'Switch':drop_switch},packet_id=1,reason=reason),drop_at)]
    return analyze(complete(events),5)


class IntentionalDropTest(unittest.TestCase):
    def test_reviewed_program_fixture_and_cost_drop_reconcile(self):
        self.assertEqual(program_digest(PROGRAM),PROGRAM_SHA256)
        result=analyzed()
        self.assertEqual((result['raw_total_drops'],result['total_drops'],result['total_intentional_tier1_drops']),(1,0,1))
        node=next(n for n in result['nodes'] if n['id']=='switch:51')
        self.assertEqual(node['drops'],{})
        self.assertEqual(node['raw_drops'],{'Policy':1})
        self.assertEqual(node['intentional_tier1_drops'],{'Web':1})
        self.assertEqual(node['drop_count'],0)
        self.assertEqual(node['drop_destinations'],[])

    def test_the_cache_gate_program_keeps_tier1_cost_drop_inference(self):
        self.assertEqual(program_digest(GATE_PROGRAM),CACHE_GATE_PROGRAM_SHA256)
        install_gate=install(); install_gate['program']=copy.deepcopy(GATE_PROGRAM)
        result=analyzed(program=install_gate)
        self.assertEqual((result['raw_total_drops'],result['total_drops'],result['total_intentional_tier1_drops']),(1,0,1))

    def test_probe_control_unknown_and_disagreeing_classes_remain(self):
        for changes in [dict(ip_proto=90),dict(kind=1),dict(ip_src=0),dict(ip_src=0x0a050201),dict(ip_ttl=0)]:
            with self.subTest(changes=changes):
                result=analyzed(arrival=packet_ingress(**changes))
                self.assertEqual(result['total_drops'],1)
                self.assertEqual(result['total_intentional_tier1_drops'],0)

    def test_different_cause_switch_or_time_remains(self):
        for options in [dict(reason='QueueFull'),dict(reason='Ttl'),dict(drop_at=.200000001),dict(drop_switch=52)]:
            with self.subTest(options=options):
                result = analyzed(**options)
                self.assertEqual(result['total_drops'],1)
                rows = [d for n in result['nodes'] for d in n['drop_destinations']]
                self.assertEqual(len(rows), 1)
                self.assertEqual((rows[0]['ip'], rows[0]['count']), ('10.6.1.1', 1))

    def test_no_flag_and_more_specific_local_route_remain(self):
        program=install(); program['tables'][0]['entries'][0]['id']=10
        self.assertEqual(analyzed(program=program)['total_drops'],1)
        program=install();program['tables'][0]['entries'].append(entry(20,0x0a060100,{'SetEgress':{'port':1}},24))
        self.assertEqual(analyzed(program=program)['total_drops'],1)

    def test_earlier_policy_drops_are_not_cost_drops(self):
        for table_id,key in [(3,3<<8),(4,FLAG|(3<<8)|1),(2,1)]:
            with self.subTest(table=table_id):
                program=install()
                next(t for t in program['tables'] if t['table_id']==table_id)['entries'].append(entry(500,key,'Drop',priority=100))
                self.assertEqual(analyzed(program=program)['total_drops'],1)

    def test_unknown_program_missing_tables_and_absent_drop_rule_remain(self):
        programs=[]
        p=install();p['program']['stages'][0]['instrs'].append('Drop');programs.append(p)
        p=install();p['tables']=p['tables'][1:];programs.append(p)
        p=install();p['tables'][3]['entries']=[];programs.append(p)
        for program in programs:
            self.assertEqual(analyzed(program=program)['total_drops'],1)

    def test_active_table_deletion_and_installation_change_classification(self):
        deletion=frame('TableEntryDeleted',dict(switch=51,table=4,entry_id=KEY|1),.1)
        self.assertEqual(analyzed(changes=[deletion])['total_drops'],1)
        replacement=frame('TableEntryInstalled',dict(switch=51,table=4,entry=entry(KEY|1,KEY|1,'Drop')),.15)
        self.assertEqual(analyzed(changes=[deletion,replacement])['total_intentional_tier1_drops'],1)
        route_delete=frame('TableEntryDeleted',dict(switch=51,table=1,entry_id=FLAG|10),.1)
        self.assertEqual(analyzed(changes=[route_delete])['total_drops'],1)

    def test_sampling_mark_does_not_hide_cost_drop(self):
        p=install();p['tables'][3]['entries'].append(entry(FLAG|7,FLAG|(3<<8)|1,{'SetMeta':{'key':13,'value':1}}))
        self.assertEqual(analyzed(program=p)['total_intentional_tier1_drops'],1)


if __name__=='__main__': unittest.main()
