"""Independent oracle/negative controls; execution tests require an actual WASM."""
import importlib.util
import math
import struct
from pathlib import Path
import tempfile
try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib
import unittest

spec=importlib.util.spec_from_file_location('run3',Path(__file__).with_name('run3-validation.py'))
suite=importlib.util.module_from_spec(spec); spec.loader.exec_module(suite)


def event(oracle,ns,kind,**fields):
    oracle.add(dict(at_ns=ns,event={kind:fields}))

def ingress(oracle,seq=1,ns=1,switch=0,port=100,**packet):
    p=dict(id=1,kind=0,size_bytes=128,ip_src=1,ip_dst=2,ip_proto=17,ip_ttl=64,seq=seq)
    p.update(packet)
    event(oracle,ns,'PacketIngress',switch=switch,port=port,packet=p)

class GeneratorTests(unittest.TestCase):
    def test_worlds_preserve_baseline_and_parse(self):
        base=(suite.ROOT/'worlds/truth-like/run1.toml').read_text()
        cases=suite.variants(base)
        self.assertEqual(len(cases),19)
        self.assertEqual(cases,suite.variants(base))
        for text,_ in cases.values():
            world=tomllib.loads(text)
            self.assertEqual(len(world['switch']),15)
            self.assertGreaterEqual(len(world['app']),53)
            self.assertEqual(len(set(a['id'] for a in world['app'])),len(world['app']))
            self.assertEqual(world['params']['duration_ms'],40000)
        heavy=tomllib.loads(cases['heavy-mixed'][0])
        self.assertEqual(len(heavy['app']),66)
        self.assertEqual(heavy['harness']['log_cap_bytes'],65535)

    def test_late_flood_and_distributed_dictionary_fixture_constraints(self):
        cases=suite.variants((suite.ROOT/'worlds/truth-like/run1.toml').read_text())
        for name in ('late-flood','late-flood-echo'):
            world=tomllib.loads(cases[name][0])
            source=next(a for a in world['app'] if a['id']==300)
            self.assertEqual(source['start_ms'],15000)
            self.assertEqual(len(source['hosts']),32)
            self.assertEqual(source.get('echo',False),name.endswith('-echo'))
        world=tomllib.loads(cases['dictionary-distributed'][0])
        added=[a for a in world['app'] if 320<=a['id']<=325]
        self.assertEqual(sum(len(a['hosts']) for a in added),384)
        self.assertEqual(len({a['switch'] for a in added}),6)
        self.assertLessEqual(max(suite.Counter(a['switch'] for a in world['app']).values()),16)

    def test_arrival_ttl_world_exercises_real_harness_boundaries(self):
        cases=suite.variants((suite.ROOT/'worlds/truth-like/run1.toml').read_text())
        world=tomllib.loads(cases['ttl-boundaries'][0])
        sources=[a for a in world['app'] if 250<=a['id']<=254]
        self.assertEqual([a['ttl_start'] for a in sources],[64,65,66,67,255])
        self.assertTrue(all(a['switch']==0 and a['peer']==127 for a in sources))

    def test_camera_competition_uses_exact_attachments_and_changes_ips(self):
        cases=suite.variants((suite.ROOT/'worlds/truth-like/run1.toml').read_text())
        addresses=[]
        for name in ['camera-pinned-competition','camera-pinned-addresses']:
            world=tomllib.loads(cases[name][0])
            apps=[a for a in world['app'] if a['switch']==6]
            self.assertEqual([a['id'] for a in apps[:3]],[130,132,133])
            self.assertEqual(len([a for a in world['app'] if 260<=a['id']<=269]),10)
            addresses.append([a['prefix'] for a in apps[1:3]])
        self.assertNotEqual(addresses[0],addresses[1])

    def test_real_pressure_not_just_different_name(self):
        cases=suite.variants((suite.ROOT/'worlds/truth-like/run1.toml').read_text())
        w=tomllib.loads(cases['report-pressure'][0])
        self.assertEqual(w['observe']['export_bytes_per_s'],4000)
        self.assertEqual(w['harness']['report_queue_packets'],2)
        self.assertEqual(tomllib.loads(cases['delayed-control'][0])['params']['control_delay_us'],250000)
        apps=tomllib.loads(cases['identity-pressure'][0])['app']
        self.assertEqual(sum(len(a['hosts']) for a in apps if a['id'] in (230,231)),400)

    def test_skew_and_high_rate_are_declared(self):
        w=tomllib.loads(suite.variants((suite.ROOT/'worlds/truth-like/run1.toml').read_text())['heavy-mixed'][0])
        a=next(a for a in w['app'] if a['id']==200)
        self.assertEqual({h & 15 for h in a['hosts']},{1})
        self.assertGreater(a['rate_mbps']*1e6/(8*a['size_bytes'])/10,255)
        self.assertTrue(a['echo'])

class OracleTests(unittest.TestCase):
    def test_app_port_sequence_survives_endpoint_rotation(self):
        o=suite.Oracle()
        ingress(o,seq=1,ip_src=10,ip_dst=20)
        ingress(o,seq=1,ip_src=11,ip_dst=21)
        ingress(o,seq=2,ip_src=12,ip_dst=22)
        ingress(o,seq=1,ip_src=13,ip_dst=23)
        self.assertEqual(o.repeats[0,100,0,'equal'],1)
        self.assertEqual(o.repeats[0,100,0,'below'],1)
        self.assertEqual(len(o.pairs),4)

    def test_independent_ports_and_transit_do_not_pollute_repeats(self):
        o=suite.Oracle()
        ingress(o,seq=100)
        ingress(o,seq=1,port=101)
        ingress(o,seq=1,port=0)
        ingress(o,seq=1,kind=4)
        ingress(o,seq=1,kind=5)
        ingress(o,seq=1,ip_proto=93)
        ingress(o,seq=0)
        ingress(o,seq=None)
        self.assertEqual(sum(o.repeats.values()),0)

    def test_full_width_reset_is_below_not_a_new_epoch(self):
        o=suite.Oracle()
        ingress(o,seq=2**63+17)
        ingress(o,seq=17)
        ingress(o,seq=2**63+17)
        self.assertEqual(o.repeats[0,100,0,'below'],1)
        self.assertEqual(o.repeats[0,100,0,'equal'],1)

    def test_planted_copy_sequence_matches_harness_not_raw_absent(self):
        o=suite.Oracle()
        ingress(o,seq=None,id=(1<<61)+27)
        ingress(o,seq=None,id=(1<<61)+27)
        self.assertEqual(o.repeats[0,100,0,'equal'],1)

    def test_ttl_decrement_strict_thresholds_and_physical_port_zero(self):
        o=suite.Oracle()
        for ttl in [65,66,67,68,255]: ingress(o,ip_ttl=ttl,port=0)
        self.assertEqual(o.ttl[0,0,0,64],4)
        self.assertEqual(o.ttl[0,0,0,66],2)
        ingress(o,ip_ttl=68,port=100)
        ingress(o,ip_ttl=68,port=0,kind=4)
        ingress(o,ip_ttl=68,port=0,kind=5)
        ingress(o,ip_ttl=68,port=0,ip_proto=93)
        self.assertEqual(o.ttl[0,0,0,66],3)
        self.assertEqual(o.ttl[0,100,0,66],1)

    def test_ttl_zero_never_reaches_vm(self):
        o=suite.Oracle(); ingress(o,ip_ttl=0)
        self.assertEqual(sum(o.host.values()),0)

    def test_actual_transmission_and_delivery_are_separate_events(self):
        o=suite.Oracle(); ingress(o,id=7)
        self.assertEqual(sum(o.sent.values()),0)
        event(o,99_999_999,'PacketEgress',switch=0,port=0,packet_id=7)
        ingress(o,id=7,ns=100_000_001,switch=1,port=0)
        self.assertEqual(o.sent[0,0,0],1)
        self.assertEqual(o.arrived[1,0,1],1)
        self.assertEqual(sum(o.delivered.values()),0)
        event(o,200_000_001,'PacketDelivered',app=2,packet_id=7)
        self.assertEqual(o.delivered[2,2],1)

    def test_selected_camera_ip_keeps_mixed_protocol_data_but_excludes_ack(self):
        o=suite.Oracle()
        ingress(o,ip_proto=6,ip_src=123)
        ingress(o,ip_proto=17,ip_src=123)
        ingress(o,ip_proto=6,ip_src=123,kind=4)
        self.assertEqual(o.camera_send[123,0,0],2)

    def test_missing_and_out_of_order_trace_header_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)/'trace';p.write_text('')
            with self.assertRaises(ValueError): suite.Oracle.read(p)

class AuditTests(unittest.TestCase):
    def test_count_ranges_zero_above255_and_overflow(self):
        self.assertTrue(suite.contains(0,0));self.assertFalse(suite.contains(0,1))
        for exact in [1,2,254,255,256,800,2**21,2**32,2**63]:
            codes=[c for c in range(256) if suite.contains(c,exact)]
            self.assertEqual(len(codes),1)
        self.assertFalse(suite.contains(255,255))
        self.assertTrue(suite.contains(255,2**63))

    def test_identical_retries_do_not_sum_and_conflicts_fail(self):
        o=suite.Oracle();ingress(o,seq=1);ingress(o,seq=1)
        row=dict(kind='repeat',switch=0,port=100,second=0,equal=1,below=0)
        self.assertEqual(suite.audit_normalized(o,[row,row])['checked']['repeat'],1)
        self.assertTrue(suite.audit_normalized(o,[row,dict(row,equal=2)])['errors'])

    def test_cumulative_cutoffs_replace_not_sum(self):
        o=suite.Oracle();ingress(o,ip_ttl=68);ingress(o,ip_ttl=68,ns=100_000_001)
        rows=[dict(kind='ttl',switch=0,port=100,cutoff_tick=1,gt64=1,gt66=1),
              dict(kind='ttl',switch=0,port=100,cutoff_tick=2,gt64=2,gt66=2)]
        self.assertFalse(suite.audit_normalized(o,rows)['errors'])
        rows[1]['gt64']=3
        self.assertTrue(suite.audit_normalized(o,rows)['errors'])

    def test_destination_tracking_has_no_retroactive_credit(self):
        o=suite.Oracle(); ingress(o,ns=1); ingress(o,ns=101)
        row=dict(kind='destination',switch=0,dst=2,start_ns=100,cutoff_ns=200,packets=1,bytes=128)
        self.assertFalse(suite.audit_normalized(o,[row])['errors'])
        self.assertTrue(suite.audit_normalized(o,[dict(row,packets=2,bytes=256)])['errors'])
        missing=dict(row);del missing['start_ns']
        self.assertTrue(suite.audit_normalized(o,[missing])['errors'])

    def test_actual_install_order_controls_destination_conservation(self):
        o=suite.Oracle();ingress(o,ns=1)
        event(o,2,'TableEntryInstalled',switch=0,table=7,entry=dict(key=2,action={'SetMeta':{'key':50,'value':1}}))
        ingress(o,ns=2)
        row=dict(kind='destination',switch=0,dst=2,from_install_trace=True,cutoff_ns=100_000_000,packets=1,bytes=128)
        status=dict(kind='status',switch=0,cutoff_tick=1,unknown_packets=1,unknown_bytes=128)
        self.assertFalse(suite.audit_normalized(o,[row,status])['errors'])
        self.assertTrue(suite.audit_normalized(o,[dict(row,packets=2),status])['errors'])

    def test_lost_install_after_delete_returns_volume_to_unknown(self):
        o=suite.Oracle()
        entry=dict(id=77,key=2,action={'SetMeta':{'key':50,'value':1}})
        event(o,1,'TableEntryInstalled',switch=0,table=7,entry=entry)
        ingress(o,ns=2)
        event(o,3,'TableEntryDeleted',switch=0,table=7,entry_id=77)
        ingress(o,ns=4)
        event(o,5,'TableEntryInstalled',switch=0,table=7,entry=entry)
        ingress(o,ns=6)
        row=dict(kind='destination',switch=0,dst=2,from_install_trace=True,cutoff_ns=100_000_000,packets=2,bytes=256)
        status=dict(kind='status',switch=0,cutoff_tick=1,unknown_packets=1,unknown_bytes=128)
        self.assertFalse(suite.audit_normalized(o,[row,status])['errors'])
        self.assertTrue(suite.audit_normalized(o,[dict(row,packets=3,bytes=384),status])['errors'])

    def test_known_unknown_destination_partition_cannot_hide_small_flow(self):
        o=suite.Oracle();ingress(o,ip_dst=2);ingress(o,ip_dst=3,size_bytes=8)
        row=dict(kind='destination_partition',switch=0,cutoff_ns=100,known_packets=1,known_bytes=128,unknown_packets=1,unknown_bytes=8)
        self.assertFalse(suite.audit_normalized(o,[row])['errors'])
        self.assertTrue(suite.audit_normalized(o,[dict(row,unknown_packets=0)])['errors'])

    def test_basic_and_camera_offers_are_not_host_deliveries(self):
        o=suite.Oracle()
        o.configure_world('[[app]]\nid=1\nswitch=0\nprefix="0.0.0.0/24"\n')
        ingress(o,ip_proto=6,ip_src=1000,ip_dst=2,port=0)
        row=dict(kind='basic',switch=0,port=100,direction='egress',start_tick=0,cutoff_tick=1,packets=1,bytes=128)
        self.assertFalse(suite.audit_normalized(o,[row])['errors'])
        self.assertEqual(sum(o.delivered.values()),0)
        self.assertEqual(o.camera_offered[1000,0,0],1)

    def test_exact_snapshot_offset_counts_only_before_real_cutoff(self):
        o=suite.Oracle();ingress(o,ns=100_000_001);ingress(o,ns=102_000_001)
        row=dict(kind='basic',switch=0,port=100,direction='ingress',start_tick=0,cutoff_tick=1,cutoff_ns=102_000_000,packets=1,bytes=128)
        self.assertFalse(suite.audit_normalized(o,[row])['errors'])
        self.assertTrue(suite.audit_normalized(o,[dict(row,packets=0,bytes=0)])['errors'])

    def test_recorded_timing_envelope_is_not_a_free_tolerance(self):
        o=suite.Oracle();ingress(o,ns=101_000_000)
        timing=dict(kind='timing_bounds',switch=0,min_offset_ns=0,max_offset_ns=2_000_000)
        row=dict(kind='fine',switch=0,port=100,**{'class':2},tick=0,valid=True,code=1)
        result=suite.audit_normalized(o,[timing,row])
        self.assertFalse(result['errors']);self.assertEqual(result['timing_ambiguous_bins'],1)
        self.assertTrue(suite.audit_normalized(o,[timing,dict(row,code=255)])['errors'])
        timing['max_offset_ns']=0
        self.assertTrue(suite.audit_normalized(o,[timing,row])['errors'])

    def test_absent_feature_is_pending_not_pass(self):
        result=suite.audit_normalized(suite.Oracle(),[])
        self.assertEqual(result['checked'],{})
        self.assertIn('fine',result['pending'])
        self.assertIn('destination',result['pending'])

    def test_invalid_bin_not_converted_to_zero_and_raw_u8_rejected(self):
        o=suite.Oracle()
        for _ in range(300): ingress(o)
        row=dict(kind='fine',switch=0,port=100,**{'class':2},tick=0,valid=False,code=0)
        self.assertFalse(suite.audit_normalized(o,[row])['errors'])
        self.assertIn('fine',suite.audit_normalized(o,[row])['pending'])
        row.update(valid=True,code=255)
        self.assertTrue(suite.audit_normalized(o,[row,dict(kind='timing_bounds',switch=0,min_offset_ns=0,max_offset_ns=0)])['errors'])

    def test_invented_destination_identity_and_offered_as_actual_rejected(self):
        o=suite.Oracle();ingress(o)
        row=dict(kind='pair',switch=0,src=1,dst=999,**{'class':2})
        self.assertTrue(suite.audit_normalized(o,[row])['errors'])
        row=dict(kind='camera',switch=0,port=0,tick=0,valid=True,code=0,observation='offered')
        self.assertTrue(suite.audit_normalized(o,[row])['errors'])

class CoverageTests(unittest.TestCase):
    def test_late_pair_coverage_rejects_duplicates_and_missing_fixture(self):
        world='[[app]]\nid=300\nswitch=0\nprefix="10.253.0.0/24"\n'
        o=suite.Oracle()
        rows=[]
        for host in range(1,33):
            src=0x0afd0000+host
            ingress(o,seq=host,ns=15_000_000_000,ip_src=src,ip_dst=0x0afd0108)
            rows.append(dict(kind='pair',switch=0,src=src,dst=0x0afd0108,**{'class':2}))
        check=lambda rows:suite.audit_challenge('late-flood',o,rows,world)
        self.assertFalse(check(rows)['missing'])
        self.assertEqual(len(check(rows[:-1]+rows[:1])['missing']['late_pairs']),1)
        self.assertIn('fixture_sources',suite.audit_challenge('late-flood',suite.Oracle(),[],world)['missing'])
        self.assertIn('fixture_echo_absent',suite.audit_challenge('late-flood-echo',o,rows,world)['missing'])
        # A same-sequence copy on the correct source port exercises the echo control.
        ingress(o,seq=32,ns=15_000_000_001,ip_src=src,ip_dst=0x0afd0108)
        self.assertFalse(suite.audit_challenge('late-flood-echo',o,rows,world)['missing'])

    def test_dictionary_challenge_requires_global_overflow_not_local_exhaustion(self):
        o=suite.Oracle()
        rows=[dict(kind='destination',dst=i) for i in range(513)]
        self.assertFalse(suite.audit_challenge('dictionary-distributed',o,rows,'')['missing'])
        self.assertIn('dictionary_overflow_not_exercised',suite.audit_challenge('dictionary-distributed',o,rows[:-1]+rows[:1],'')['missing'])
        o.pairs={(0,i,999,2) for i in range(350)}
        self.assertIn('fixture_native_ip_pressure',suite.audit_challenge('dictionary-distributed',o,rows,'')['missing'])

    def test_final_destination_duplicate_or_old_snapshot_cannot_fill_missing_row(self):
        o=suite.Oracle()
        status=dict(kind='status',switch=2,cutoff_tick=390,ips=2)
        rows=[status]+[dict(kind='destination',switch=2,dst=ip,cutoff_ns=39_000_000_000) for ip in (1,2)]
        self.assertNotIn('destination_rows',suite.audit_coverage(o,rows)['missing'])
        rows[-1]=rows[-2].copy()
        self.assertEqual(suite.audit_coverage(o,rows)['missing']['destination_rows'][0]['received'],1)
        rows.append(dict(kind='destination',switch=2,dst=2,cutoff_ns=32_000_000_000))
        self.assertIn('destination_rows',suite.audit_coverage(o,rows)['missing'])

    def test_nine_quiet_bins_accept_phase_shift_and_reject_short_gap(self):
        for phase in range(10):
            values=[0]*phase+[2]*10+[0]*9+[2]*10
            self.assertTrue(suite.quiet_gap_qualifies(values,values))
        for gap in range(9):
            values=[2]*10+[0]*gap+[2]*10
            self.assertFalse(suite.quiet_gap_qualifies(values,values))
        self.assertFalse(suite.quiet_gap_qualifies([2]*400,[2]*400))
        self.assertFalse(suite.quiet_gap_qualifies([2]*10+[0]*380,[2]*10+[0]*380))

    def test_activity_windows_allow_quiet_padding_at_capture_edges(self):
        values=[20]+[0]*27+[20]
        self.assertTrue(suite.quiet_gap_qualifies(values,values))
        values=[19]+[0]*27+[20]
        self.assertFalse(suite.quiet_gap_qualifies(values,values))

    def test_true_pause_selection_is_required_even_with_jitter(self):
        o=suite.Oracle();o.ports.add((0,100))
        for sec in (0,2):
            for i in range(30):ingress(o,ns=sec*1_000_000_000+10_000_000+i*1_000_000)
        rows=[dict(kind='timing_bounds',switch=0,min_offset_ns=0,max_offset_ns=2_000_000),
              dict(kind='history_end',switch=0,cutoff=390,selected=0,flags=1)]
        result=suite.audit_coverage(o,rows)
        self.assertEqual(result['expected_fine_sources'],{'0':[100]})
        self.assertIn('selection_rule_mismatch',result['missing'])

    def test_camera_empty_metadata_does_not_prove_paired_observation(self):
        o=suite.Oracle();o.ports.add((0,100))
        rows=[dict(kind='camera_selection',switch=0,src=1),
              dict(kind='camera',switch=0,src=1,observation='source_ip_emission',tick=150,valid=False)]
        result=suite.audit_coverage(o,rows)
        self.assertEqual(len(result['missing']['camera_direction_without_valid_bins']),2)
        self.assertIn('timing_switches',result['missing'])

    def test_reserved_cameras_require_selection_and_every_bin_both_directions(self):
        o=suite.Oracle()
        pins=[dict(kind='camera_pin',switch=7,port=p,src=ip) for p,ip in [(101,1),(102,2)]]
        selected=[dict(kind='camera_selection',switch=7,src=ip) for ip in (1,2)]
        windows=[dict(kind='camera',switch=sw,src=ip,observation=obs,tick=t,valid=True)
                 for ip in (1,2) for sw,obs in [(6,'source_ip_emission'),(7,'source_ip_offered_to_host')] for t in range(150,250)]
        def missing(rows):return suite.audit_coverage(o,rows,require_camera_pins=True)['missing']
        self.assertNotIn('reserved_camera_windows',missing(pins+selected+windows))
        self.assertIn('reserved_camera_selection',missing(pins+windows))
        # Duplicate observations must not disguise one missing 100 ms bin.
        self.assertIn('reserved_camera_windows',missing(pins+selected+windows[:-1]+windows[:1]))
        self.assertIn('unresolved_camera_pins',missing(selected+windows))

class WireTests(unittest.TestCase):
    def test_id_only_definitions_fixed_pairs_and_reference_window(self):
        def head(sub,n):return bytes([55,sub,6])+struct.pack('<HBB',170,0,n)
        log=b''
        for start in range(0,2048,100):
            ids=list(range(start,min(start+100,2048)))
            defs=bytes([57])+struct.pack('<H',len(ids))+b''.join(struct.pack('<I',0xf0000000+i) for i in ids)
            log+=defs+head(1,len(ids))+b''.join(struct.pack('<HBB',i,1,2) for i in ids)
        pairs=[(0,255,0),(256,511,1),(512,1023,2),(1024,2047,3)]
        log+=head(0,len(pairs))+b''.join((c|(a<<2)|(b<<13)).to_bytes(3,'little') for a,b,c in pairs)
        camera=bytes([56,6,6])+struct.pack('<HHB',2047,10,0)+bytes([1,1,3,1,0,0])
        decoded,used,_=suite.decode_records(log+camera)
        self.assertEqual(used,len(log+camera))
        self.assertEqual(decoded[-2][2],[(0xf0000000+a,0xf0000000+b,c) for a,b,c in pairs])
        self.assertEqual(decoded[-1][1]['ip'],0xf00007ff)
        self.assertEqual(decoded[-1][1]['first'],[3])
        with self.assertRaises(ValueError):suite.decode_records(log+head(1,1)+struct.pack('<HBB',2048,0,0))
        with self.assertRaises(ValueError):suite.decode_records(log+bytes([54,1,0])+struct.pack('<HI',2048,1))

    def test_implicit_id_frames_save_bytes_and_share_historical_dictionary(self):
        def head(sub,n):return bytes([55,sub,6])+struct.pack('<HBB',170,0,n)
        old=bytes([54,1,0])+struct.pack('<HI',0,123)+head(1,1)+struct.pack('<HBB',0,1,2)
        new=bytes([57,1,0])+struct.pack('<I',456)+head(0,1)+(2|(1<<13)).to_bytes(3,'little')
        explicit=bytes([54,1,0])+struct.pack('<HI',1,456)+new[7:]
        records,used,_=suite.decode_records(old+new)
        self.assertEqual(used,len(old+new))
        self.assertEqual(records,suite.decode_records(old+explicit)[0])
        self.assertEqual(records[-1][2],[(123,456,2)])
        self.assertEqual(len(explicit)-len(new),2)
        for cut in range(1,len(new)):
            with self.assertRaises(ValueError):suite.decode_records(old+new[:cut])
        for bad in [new[:3]+struct.pack('<I',123)+new[7:],new[:1]+bytes(2)+new[3:],
                    new[:1]+struct.pack('<H',2049)+new[3:],new[:7]+bytes([51])+new[8:]]:
            with self.assertRaises(ValueError):suite.decode_records(old+bad)

    def test_implicit_id_frames_require_all_definitions_in_first_use_order(self):
        frame=bytes([57,2,0])+struct.pack('<II',0,0xffffffff)+bytes([55,0,6,170,0,0,1])+(2|(1<<13)).to_bytes(3,'little')
        self.assertEqual(suite.decode_records(frame)[0][0][2],[(0,0xffffffff,2)])
        for body in [(2|(1<<2)).to_bytes(3,'little'),bytes(3)]:
            with self.assertRaises(ValueError):suite.decode_records(frame[:-3]+body)
        with self.assertRaises(ValueError):suite.decode_records(frame[11:])

    def test_id_only_definition_frames_are_transactional_and_strict(self):
        frame=bytes([54,2,0])+struct.pack('<HIHI',0,123,1,456)+bytes([55,0,6,170,0,0,1])+(2|(0<<2)|(1<<13)).to_bytes(3,'little')
        records,used,_=suite.decode_records(frame)
        self.assertEqual(used,len(frame));self.assertEqual(records[0][2],[(123,456,2)])
        for cut in range(1,len(frame)):
            with self.assertRaises(ValueError):suite.decode_records(frame[:cut])
        for offset,value in [(1,0),(3,1),(9,0),(15,0)]:
            bad=bytearray(frame);bad[offset]=value
            with self.assertRaises(ValueError):suite.decode_records(bytes(bad))
        # Definitions must be used in their declared first-occurrence order.
        with self.assertRaises(ValueError):suite.decode_records(frame[:-3]+(2|(1<<2)).to_bytes(3,'little'))
        with self.assertRaises(ValueError):suite.decode_records(frame[:-3]+bytes(3))
        with self.assertRaises(ValueError):suite.decode_records(frame[15:])

    def test_dictionary_pairs_and_other_ip_records_share_exact_addresses(self):
        def head(tag,sub,n):return bytes([tag,sub,6])+struct.pack('<HBB',170,0,n)
        mapping=bytes([3,1])+struct.pack('<IB',0x0a010200,24)
        # Define one customer/host IP and one full IP, then reuse both.
        pairs=head(52,0,2)+bytes([2|(2<<2)|(3<<4),1,9])+struct.pack('<I',0xffffffff)+bytes([1,0,1])
        destinations=head(52,1,1)+bytes([0,0,12,24])
        source=head(52,10,1)+bytes([0,1])+struct.pack('<H',101)
        camera=bytes([53,5,7,0,1,1])
        records,used,sizes=suite.decode_records(mapping+pairs+destinations+source+camera)
        rows=suite.normalize_records(records)
        self.assertEqual(used,len(mapping+pairs+destinations+source+camera))
        pair_rows=[r for r in rows if r['kind']=='pair']
        self.assertEqual([(r['src'],r['dst'],r['class']) for r in pair_rows],[(0x0a010209,0xffffffff,2),(0x0a010209,0xffffffff,1)])
        self.assertEqual(next(r for r in rows if r['kind']=='destination')['dst'],0x0a010209)
        self.assertTrue(all(r['src']==0xffffffff for r in rows if r['kind']=='camera'))
        self.assertEqual(sizes['run3_0'],len(pairs))
        for broken in [pairs,head(52,0,1)+bytes([0,0,1]),head(52,0,1)+bytes([0xc0,0,1]),head(52,1,1)+bytes([4]),head(52,2,0)]:
            with self.assertRaises(ValueError):suite.decode_records(broken)
        for cut in range(1,len(camera)):
            with self.assertRaises(ValueError):suite.decode_records(mapping+pairs+camera[:cut])

    def test_dictionary_large_ids_and_raw_overflow_after_512_definitions(self):
        def head(tag,sub,n):return bytes([tag,sub,0])+struct.pack('<HBB',0,0,n)
        raw=b''.join(head(51,1,100)+b''.join(struct.pack('<IBB',ip,0,0) for ip in range(start,start+100)) for start in range(0,600,100))
        packed=head(52,0,3)+bytes([1|(0<<2)|(1<<4),255])+struct.pack('<H',256)+bytes([2|(1<<2)|(3<<4)])+struct.pack('<HI',511,512)+bytes([3|(3<<2)|(0<<4)])+struct.pack('<IB',599,0)
        records,used,_=suite.decode_records(raw+packed)
        self.assertEqual(records[-1][2],[(255,256,1),(511,512,2),(599,0,3)])
        self.assertEqual(used,len(raw+packed))
        for identity in [255,512,65535]:
            with self.assertRaises(ValueError):suite.decode_records(raw+head(52,1,1)+bytes([1])+struct.pack('<HBB',identity,0,0))

    def test_camera_reservations_preserve_zero_ip_and_missing_and_reject_bad_ports(self):
        prefix=bytes([51,14,7])+struct.pack('<HBB',130,0,2)
        raw=prefix+struct.pack('<HBIHB',101,1,0,102,0)
        records,used,_=suite.decode_records(raw)
        rows=suite.normalize_records(records)
        self.assertEqual(used,len(raw))
        self.assertEqual([(r['port'],r['src']) for r in rows],[(101,0),(102,None)])
        for malformed in [raw[:-1],prefix+struct.pack('<HB',100,0),prefix+struct.pack('<HB',101,2),prefix+struct.pack('<HBHB',101,0,101,0)]:
            with self.assertRaises(ValueError):suite.decode_records(malformed)


    def test_ttl_arrival_boundaries_and_legacy_record_semantics(self):
        oracle=suite.Oracle()
        for ttl in [64,65,66,67,255]:
            ingress(oracle,ip_ttl=ttl,port=100)
        for subtype,counts,meaning in [(3,(3,1),'observed'),(13,(4,2),'arrival')]:
            raw=bytes([51,subtype,0])+struct.pack('<HBBH',1,0,1,100)+bytes([0,0,*counts])
            records,used,_=suite.decode_records(raw)
            rows=suite.normalize_records(records)
            ttl_row=next(r for r in rows if r['kind']=='ttl')
            self.assertEqual(used,len(raw))
            self.assertEqual(ttl_row['ttl_semantics'],meaning)
            self.assertEqual(suite.audit_normalized(oracle,[ttl_row])['errors'],[])
        self.assertEqual(oracle.arrival_ttl[0,100,0,64],4)
        self.assertEqual(oracle.arrival_ttl[0,100,0,66],2)


    def test_run3_pair_identity_full_width(self):
        raw=bytes([51,0,7])+struct.pack('<HBB',400,0,1)+struct.pack('<IIB',0xfedcba98,0x89abcdef,2)
        records,used,sizes=suite.decode_records(raw)
        self.assertEqual(used,len(raw))
        row=suite.normalize_records(records)[0]
        self.assertEqual((row['src'],row['dst']),(0xfedcba98,0x89abcdef))

    def test_varint_full_width_and_overflow(self):
        prefix=bytes([51,4,0])+struct.pack('<HBBH',10,0,1,100)
        raw=prefix+bytes([255]*9+[1,0])
        records,used,_=suite.decode_records(raw)
        self.assertEqual(suite.normalize_records(records)[0]['equal'],2**64-1)
        with self.assertRaises(ValueError): suite.decode_records(prefix+bytes([255]*10+[0]))

    def test_history_bitmap_missing_vs_zero(self):
        raw=bytes([50,0,7])+struct.pack('<HHB',100,0,0)+bytes([2,1,0,0])
        records,used,_=suite.decode_records(raw)
        rows=suite.normalize_records(records)
        self.assertTrue(rows[0]['valid']); self.assertEqual(rows[0]['code'],0)
        self.assertFalse(rows[1]['valid'])
        for malformed in [raw[:-1],raw[:-1]+bytes([1]),raw[:-3]+bytes([128,0,0])]:
            with self.assertRaises(ValueError): suite.decode_records(malformed)

    def test_compact_missing_camera_never_becomes_zero(self):
        raw=bytes([50,5,7])+struct.pack('<IB',123,4)
        records,used,_=suite.decode_records(raw)
        self.assertEqual(used,8)
        rows=suite.normalize_records(records)
        self.assertEqual(len(rows),200)
        self.assertTrue(all(not r['valid'] for r in rows))

    def test_unknown_tags_and_beyond_cutoff_rejected(self):
        with self.assertRaises(ValueError): suite.decode_records(bytes([254]))
        with self.assertRaises(ValueError): suite.decode_records(bytes([50,13])+struct.pack('<BHHHHHB',7,390,0,0,0,0,0))
        with self.assertRaises(ValueError): suite.decode_records(bytes([51,0,0])+struct.pack('<HBB',401,0,0))

class RevisedHistoryTests(unittest.TestCase):
    def test_class_histories_decode_packed_and_rle_with_exact_totals(self):
        header=bytes([50,7])+struct.pack('<BHBBHBQ',1,101,1,3,180,1,0)
        for payload in (bytes([0,20,255,255,15])+bytes(20),bytes([1,20,20,1,0])):
            raw=header+payload
            records,used,_=suite.decode_records(raw)
            self.assertEqual(used,len(raw))
            rows=suite.normalize_records(records)
            self.assertEqual(len(rows),21)
            self.assertEqual([r['tick'] for r in rows if r['kind']=='sync'],list(range(180,200)))
            total=next(r for r in rows if r['kind']=='sync_total')
            self.assertEqual(total['total'],0)
            self.assertEqual(total['validity'],[True]*20)
            for cut in range(1,len(raw)):
                with self.assertRaises(ValueError):suite.decode_records(raw[:cut])
        for payload in (bytes([1,20,0,1,0]),bytes([1,20,21,1,0]),bytes([1,20,20,0,1]),bytes([1,20,10,1,0,10,1,0])):
            with self.assertRaises(ValueError):suite.decode_records(header+payload)

    def test_early_camera_preserves_explicit_start_and_both_validity_maps(self):
        first=bytes([50])+bytes([255]*6+[3])+bytes(50)
        second=bytes([50])+bytes(7)+bytes(50)
        raw=bytes([50,6])+struct.pack('<BIHB',6,0xc0000201,10,5)+first+second
        records,used,_=suite.decode_records(raw)
        self.assertEqual(used,126)
        rows=suite.normalize_records(records)
        self.assertTrue(all(r['kind']=='camera_reference' for r in rows))
        self.assertEqual({r['tick'] for r in rows},set(range(10,60)))
        self.assertEqual(sum(r['valid'] for r in rows),50)

    def test_sync_excludes_zero_announcements_and_ack_is_its_own_directional_class(self):
        o=suite.Oracle()
        o.destinations=[(suite.ipaddress.ip_network('10.0.0.0/24'),0,101)]
        for i,(kind,size) in enumerate(((0,0),(4,0),(0,100),(4,40))):
            ingress(o,id=i,ns=18_000_000_000+i,switch=0,port=100,kind=kind,size_bytes=size,ip_proto=6,ip_dst=0x0a000001)
        for direction,port in [('ingress',100),('egress',101)]:
            self.assertEqual(o.timed_sum('acks',(0,port,direction),0,19_000_000_000),2)
            self.assertEqual(o.timed_sum('sync',(0,port,direction,1),0,19_000_000_000),1)
            self.assertEqual(o.timed_sum('sync',(0,port,direction,3),0,19_000_000_000),1)
        timing=dict(kind='timing_bounds',switch=0,min_offset_ns=0,max_offset_ns=0)
        total=dict(kind='sync_total',switch=0,port=100,direction='ingress',**{'class':3},tick=180,total=1,validity=[True]*20)
        self.assertFalse(suite.audit_normalized(o,[timing,total])['errors'])
        total['total']=2
        self.assertTrue(suite.audit_normalized(o,[timing,total])['errors'])

if __name__=='__main__': unittest.main()
