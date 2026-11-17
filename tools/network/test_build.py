"""Accounting tests deliberately distinguish sends, arrivals and missing evidence."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.network.build import analyze, build


def frame(kind, payload, seconds=0):
    return {"at_ns": int(seconds * 1e9), "event": {kind: payload}}


def topology():
    return [frame('SwitchAdded', {'id': s, 'owner': 5 if s in [51, 52] else 6}) for s in [51, 52, 61]] + [
        frame('AppAdded', {'id': 1, 'ip': (10 << 24) + (5 << 16) + (1 << 8) + 1}),
        *[frame('LinkAdded', {'id': i, 'a': a, 'b': b, 'a_port': ap, 'b_port': bp,
            'config': {'bandwidth_bps': 1_000_000, 'latency_ns': 10_000}})
          for i,a,b,ap,bp in [(1,{'Switch':51},{'Switch':52},1,1),
                              (2,{'Switch':51},{'Switch':61},2,1),
                              (3,{'App':1},{'Switch':51},1,3)]],
    ]


def complete(events, end=1):
    return events + [{'summary': {'last_at_ns': int(end*1e9), 'total_frames': len(events)}}]


def ingress(switch,port,pid,size=1000):
    return {'switch':switch,'port':port,'packet':{'id':pid,'size_bytes':size}}


def egress(switch,link,pid,size=1000):
    return {'switch':switch,'link':link,'port':1,'packet_id':pid,'size_bytes':size,'arrive_at_ns':9_000_000_000}


class AccountingTest(unittest.TestCase):
    def test_internal_ingress_not_double_counted_external_arrivals_preserved(self):
        events=topology()+[
            frame('PacketEgress',egress(51,1,1),.05),
            frame('PacketIngress',ingress(52,1,1),.10),
            frame('PacketIngress',ingress(51,2,2),.20),
            frame('PacketIngress',ingress(51,3,3),.30),
            # Adjacent external switch's wire-start is visible but arrival is our boundary evidence.
            frame('PacketEgress',egress(61,2,2),.15),
        ]
        r=analyze(complete(events),5)
        self.assertAlmostEqual(r['total_link_mb'],.024)
        self.assertEqual([sum(d['bytes'] for d in l['directions']) for l in r['links']],[1000,1000,1000])
        sent=r['links'][0]['directions'][0]
        self.assertEqual(sent['basis'],'sent')
        self.assertEqual(sent['bins_bytes'][0],1000)  # wire start, NOT scheduled arrival at t=9
        self.assertEqual(r['links'][1]['directions'][1]['basis'],'received')
        self.assertEqual(r['links'][2]['directions'][0]['basis'],'received')

    def test_drop_node_reason_and_failure_interval_are_evidence_only(self):
        events=topology()+[frame('PacketDropped',{'at':{'Switch':51},'reason':'Policy','packet_id':1},.2),
            frame('LinkFailed',{'id':1},.4),frame('LinkRestored',{'id':1},.7),
            frame('LinkFailed',{'id':2},.8)]
        r=analyze(complete(events),5)
        self.assertEqual(r['total_drops'],1)
        self.assertEqual(next(n for n in r['nodes'] if n['id']=='switch:51')['drops'],{'Policy':1})
        self.assertEqual(r['links'][0]['failures'],[[.4,.7]])
        self.assertEqual(r['links'][1]['failures'],[[.8,1.]])
        self.assertTrue(all('drops' not in l for l in r['links']))
        self.assertEqual(r['total_link_mb'],0)

    def test_final_boundary_packet_keeps_bin_conservation(self):
        r=analyze(complete(topology()+[frame('PacketEgress',egress(51,1,1),1)]),5)
        direction=r['links'][0]['directions'][0]
        self.assertEqual(sum(direction['bins_bytes']),direction['bytes'])
        self.assertEqual(len(direction['bins_bytes']),10)
        self.assertEqual(direction['bins_bytes'][-1],1000)
        self.assertAlmostEqual(direction['avg_mbps'],.008)

    def test_drop_destinations_group_by_ip_and_reason_and_keep_unknown(self):
        events = topology()
        for pid, ip, reason in [(1, 0x0a068201, 'QueueFull'),
                                (2, 0x0a068201, 'Policy'),
                                (3, 0x0a072001, 'Ttl'),
                                (4, 0x01020304, 'QueueFull')]:
            arrival = ingress(51, 3, pid)
            arrival['packet']['ip_dst'] = ip
            events += [frame('PacketIngress', arrival, .1),
                       frame('PacketDropped', {'at': {'Switch': 51}, 'packet_id': pid, 'reason': reason}, .2)]
        # A snapshot from a different observed switch still establishes the final IP.
        events += [frame('PacketDropped', {'at': {'Switch': 52}, 'packet_id': 1, 'reason': 'QueueFull'}, .3),
                   frame('PacketDropped', {'at': {'Switch': 51}, 'packet_id': 99, 'reason': 'Policy'}, .4)]
        result = analyze(complete(events), 5)
        node = next(n for n in result['nodes'] if n['id'] == 'switch:51')
        rows = node['drop_destinations']
        self.assertEqual(sum(d['count'] for d in rows), node['drop_count'])
        self.assertEqual(rows[0], {'ip': '10.6.130.1', 'as_id': 6, 'endpoint_class': 'Video',
                                 'role': 'home', 'town': 'east', 'count': 2,
                                 'reasons': {'QueueFull': 1, 'Policy': 1}})
        by_ip = {d['ip']: d for d in rows}
        self.assertEqual(by_ip['10.7.32.1']['role'], 'company')
        self.assertEqual(by_ip['10.7.32.1']['endpoint_class'], 'Trading')
        self.assertIsNone(by_ip['1.2.3.4']['as_id'])
        self.assertEqual(by_ip[None]['count'], 1)
        other = next(n for n in result['nodes'] if n['id'] == 'switch:52')
        self.assertEqual(other['drop_destinations'][0]['ip'], '10.6.130.1')

    def test_rejects_unfinished_export(self):
        with self.assertRaisesRegex(ValueError,'completion summary'):
            analyze(topology()+[frame('PacketEgress',egress(51,1,1),1)],5)

    def test_missing_replay_is_round_error(self):
        from types import SimpleNamespace
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            fake=SimpleNamespace(world=2,round=2,statement=root/'statement-w2-r2.json')
            with patch('tools.network.build.inputs.find_rounds',return_value=[fake]):
                result=build([root],replay_roots=[root])
            self.assertIn('No saved replay-w2-r2.simlog',result['rounds'][0]['error'])

    def test_duplicate_replay_conflict_is_visible(self):
        from types import SimpleNamespace
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory); (root/'other').mkdir()
            (root/'replay-w2-r2.simlog').write_bytes(b'one')
            (root/'other/replay-w2-r2.simlog').write_bytes(b'two')
            fake=SimpleNamespace(world=2,round=2,statement=root/'statement-w2-r2.json')
            with patch('tools.network.build.inputs.find_rounds',return_value=[fake]):
                result=build([root],replay_roots=[root])
            self.assertIn('Conflicting saved replays',result['rounds'][0]['error'])


if __name__=='__main__': unittest.main()
