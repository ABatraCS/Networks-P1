//! Controller-level camera tests, separate from the history's pure rule tests.
use crate::run3::{self, Rows};
use crate::*;

fn logger(id: u32, ports: Vec<u16>) -> OurLogger {
    let mut me = OurLogger::new(id, ports, &[]).0;
    me.run3 = Some(run3::State::default());
    me
}
fn event(tick: u16, values: Vec<u64>) -> TimerEvent {
    TimerEvent {
        now_ns: tick as u64 * TICK_NS,
        counters: vec![CounterSnapshot {
            id: wire::CounterArrayIdW(7),
            values,
        }],
        port_drops: vec![],
    }
}
fn record(sw: u8, rows: Rows) -> Record {
    Record::Run3(run3::Report {
        switch: sw,
        tick: 120,
        offset_ns: 0,
        rows,
    })
}
fn records(actions: &[Action]) -> Vec<Record> {
    records_stateful(actions, &mut crate::written::Written::default())
}
fn records_stateful(actions: &[Action], written: &mut crate::written::Written) -> Vec<Record> {
    let mut result = vec![];
    for action in actions {
        if let Action::LogWrite { bytes } = action {
            let mut reader = crate::Reader { b: bytes, at: 0 };
            let mut used = 0;
            while let Some(record) = reader.record(written) {
                used = reader.at; written.wrote(&record); result.push(record);
            }
            assert_eq!(used, bytes.len());
        }
    }
    result
}

fn camera_installs(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|a| matches!(a,Action::InstallTableEntry{table_id,..} if table_id.0==8))
        .count()
}

#[test]
fn selection_authentication_and_repeat_messages_do_not_reinstall_active_slots() {
    let mut me = logger((LOGGER + 1) % 15, vec![]);
    let rows = vec![(0x12345678, 1000), (0x23456789, 2000)];
    let selection = record(LOGGER as u8, Rows::CameraSelection(rows.clone()));
    run3::receive(&mut me, LOGGER + 100, &selection);
    assert!(me.run3.as_ref().unwrap().selection.is_empty());
    run3::receive(&mut me, LOGGER, &selection);
    let len = me.run3.as_ref().unwrap().layout.counter_len();
    let actions = run3::timer(&mut me, event(131, vec![0; len]));
    assert_eq!(camera_installs(&actions), 2);
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a,Action::DeleteTableEntry{table_id,..} if table_id.0==8))
    );
    run3::receive(&mut me, LOGGER, &selection);
    run3::receive(
        &mut me,
        LOGGER,
        &record(LOGGER as u8, Rows::CameraSelection(vec![(99, 9999)])),
    );
    assert_eq!(me.run3.as_ref().unwrap().selection, rows);
    assert_eq!(
        camera_installs(&run3::timer(&mut me, event(132, vec![0; len]))),
        0
    );
}

#[test]
fn global_selection_is_bounded_ranked_and_permutation_independent() {
    let mut choices = vec![];
    for reverse in [false, true] {
        let mut me = logger(LOGGER, vec![]);
        let mut rows: Vec<_> = (1..=12)
            .map(|ip| (ip, if ip >= 9 { 200 } else { 100 }))
            .collect();
        if reverse {
            rows.reverse();
        }
        run3::receive(&mut me, 1, &record(1, Rows::CameraCandidates(rows)));
        let len = me.run3.as_ref().unwrap().layout.counter_len();
        run3::timer(&mut me, event(130, vec![0; len]));
        choices.push(me.run3.as_ref().unwrap().selection.clone());
    }
    assert_eq!(choices[0], choices[1]);
    assert_eq!(
        choices[0].iter().map(|x| x.0).collect::<Vec<_>>(),
        vec![9, 10, 11, 12, 1, 2]
    );
}

#[test]
fn producer_selects_one_actual_source_ip_per_qualified_app_port() {
    let mut me = logger(LOGGER, vec![100, 101]);
    {
        let state = me.run3.as_mut().unwrap();
        // An ACK-only lower-address source must not displace TCP source11.
        state.learner.source_ports.insert(10, [100].into());
        for (id, src, class) in [(1, 10, 3), (2, 11, 1), (3, 12, 1), (4, 13, 1)] {
            state.learner.pairs.insert(
                run3_discovery::Pair {
                    src,
                    dst: 99,
                    class,
                },
                id,
            );
        }
        state.learner.source_ports.insert(11, [100].into());
        state.learner.source_ports.insert(12, [100].into());
        state.learner.source_ports.insert(13, [101].into());
    }
    let layout = me.run3.as_ref().unwrap().layout;
    for tick in 1..=130 {
        let mut v = vec![0; layout.counter_len()];
        v[layout.classes()] = tick as u64 * 30;
        v[layout.classes() + 2] = tick as u64 * 40;
        run3::timer(&mut me, event(tick, v));
    }
    assert_eq!(
        me.run3.as_ref().unwrap().selection,
        vec![(13, 4000), (11, 3000)]
    );
}

#[test]
fn controller_camera_activation_zero_and_missing_snapshots_are_distinct() {
    let mut me = logger(LOGGER, vec![]);
    let source = 0x12345678;
    run3::receive(
        &mut me,
        LOGGER,
        &record(LOGGER as u8, Rows::CameraSelection(vec![(source, 1000)])),
    );
    let layout = me.run3.as_ref().unwrap().layout;
    let mut decoded = vec![];
    let mut reader = crate::written::Written::default();
    for tick in 1u16..=280 {
        let mut v = vec![0; layout.counter_len()];
        // Each observation becomes known active at its own first positive hit.
        v[layout.cameras()] = tick.saturating_sub(150) as u64 * 300;
        v[layout.cameras() + 1] = tick.saturating_sub(160) as u64 * 200;
        let ev = if tick == 180 {
            TimerEvent {
                now_ns: tick as u64 * TICK_NS,
                counters: vec![],
                port_drops: vec![],
            }
        } else {
            event(tick, v)
        };
        decoded.extend(records_stateful(&run3::timer(&mut me, ev), &mut reader));
    }
    let history = decoded
        .iter()
        .find_map(|r| {
            if let Record::Fine(fine_series::Report::CameraIp {
                ip,
                emitted,
                host_offered,
                ..
            }) = r
            {
                (*ip == source).then_some((emitted, host_offered))
            } else {
                None
            }
        })
        .expect("camera record emitted after25s");
    let (sent, offered) = history;
    assert_eq!(sent[0], None);
    assert_eq!(sent[1], Some(bursts::encode_count(300)));
    assert!(offered[..11].iter().all(Option::is_none));
    assert_eq!(offered[11], Some(bursts::encode_count(200)));
    assert_eq!(sent[29], None);
    assert_eq!(sent[30], None);
    assert_eq!(sent[31], Some(bursts::encode_count(300)));
    assert_eq!(offered[29], None);
    assert_eq!(offered[30], None);
    assert_eq!(offered[31], Some(bursts::encode_count(200)));
}

#[test]
fn real_pipeline_controller_demo_selects_two_sources_and_pairs_remote_host_offers() {
    use crate::run3_discovery::{DEFAULT_BUCKETS, tests::Probe};
    use competitive_net_sim::{IpAddr, Packet, PacketId, PacketKind, PortId};
    let mut source = logger(LOGGER, vec![0, 100, 101]);
    let receiver_id = (LOGGER + 1) % 15;
    let mut receiver = logger(receiver_id, vec![0, 100]);
    let mut source_vm = Probe::new(DEFAULT_BUCKETS, 16);
    let mut receiver_vm = Probe::new(DEFAULT_BUCKETS, 16);
    let mut history = vec![];
    let mut reader = crate::written::Written::default();
    let addresses = [0xc0000201, 0xc6336402];
    let packet = |addr: u32, port: u16, egress: u16, seq: u64| {
        let mut p = Packet::new(PacketId::new(seq), std::time::Duration::ZERO, 1000);
        p.ip_src = IpAddr(addr);
        p.ip_dst = IpAddr(0xcb007109);
        p.ingress_port = Some(PortId::new(port));
        p.harness_egress = Some(PortId::new(egress));
        p.ip_proto = 6;
        p.kind = PacketKind::Data;
        p.ip_ttl = 63;
        p.seq = Some(seq);
        p
    };
    for tick in 1u16..=280 {
        for (slot, addr) in addresses.iter().enumerate() {
            for n in 0..(30 + 10 * slot) {
                let seq = tick as u64 * 100 + n as u64;
                source_vm.run(packet(*addr, 100 + slot as u16, 0, seq));
                receiver_vm.run(packet(*addr, 0, 100, seq));
            }
        }
        let sent = run3::timer(&mut source, event(tick, source_vm.snapshot()));
        let controls: Vec<_> = sent
            .iter()
            .filter(|a| {
                matches!(
                    a,
                    Action::InstallTableEntry { .. } | Action::DeleteTableEntry { .. }
                )
            })
            .cloned()
            .collect();
        source_vm.apply(&controls);
        history.extend(records_stateful(&sent, &mut reader));
        // Deliver the collector's actual serialized selection flood to the peer.
        for action in &sent {
            if let Action::InjectPacket { payload, .. } = action {
                for r in Record::decode(&payload[8..]) {
                    run3::receive(&mut receiver, LOGGER, &r);
                }
            }
        }
        let arrived = run3::timer(&mut receiver, event(tick, receiver_vm.snapshot()));
        let controls: Vec<_> = arrived
            .iter()
            .filter(|a| {
                matches!(
                    a,
                    Action::InstallTableEntry { .. } | Action::DeleteTableEntry { .. }
                )
            })
            .cloned()
            .collect();
        receiver_vm.apply(&controls);
        for action in &arrived {
            if let Action::InjectPacket { port, payload, .. } = action {
                if port.0 == 0 {
                    history.extend(Record::decode(&payload[8..]));
                }
            }
        }
    }
    assert_eq!(
        source.run3.as_ref().unwrap().selection,
        vec![(addresses[1], 4000), (addresses[0], 3000)]
    );
    assert_eq!(
        receiver.run3.as_ref().unwrap().selection,
        source.run3.as_ref().unwrap().selection
    );
    for (slot, addr) in addresses.iter().enumerate() {
        let mut saw_source = false;
        let mut saw_receiver = false;
        for r in &history {
            if let Record::Fine(fine_series::Report::CameraIp {
                switch,
                ip,
                emitted,
                host_offered,
                ..
            }) = r
            {
                if ip != addr {
                    continue;
                }
                let expected = Some(bursts::encode_count((30 + 10 * slot) as u64));
                if *switch == LOGGER as u8 {
                    assert_eq!(emitted, &vec![expected; 100]);
                    assert!(host_offered.iter().all(Option::is_none));
                    saw_source = true;
                }
                if *switch == receiver_id as u8 {
                    assert_eq!(host_offered, &vec![expected; 100]);
                    assert!(emitted.iter().all(Option::is_none));
                    saw_receiver = true;
                }
            }
        }
        assert!(
            saw_source && saw_receiver,
            "sourceIP {addr} both observation-switch records delivered"
        );
    }
    eprintln!(
        "physical demo: two learned camera source IPs, source switches={} receiver={}, both100-bin emission/host-offer windows match realTinyVM counts",
        LOGGER, receiver_id
    );
}

#[test]
fn reserved_attachments_survive_busier_candidates_and_ip_permutation() {
    for addresses in [[0xc0000201, 0xc6336402], [0x0a0afffe, 0x0a0aff01]] {
        for reverse in [false, true] {
            let mut root = logger(LOGGER, vec![]);
            let mut busy: Vec<_> = (1..=20).map(|ip| (ip, 1_000_000 + ip as u64)).collect();
            if reverse {
                busy.reverse();
            }
            run3::receive(&mut root, 1, &record(1, Rows::CameraCandidates(busy)));
            let mut pins = vec![(101, Some(addresses[0])), (102, Some(addresses[1]))];
            if reverse {
                pins.reverse();
            }
            let encoded = record(6, Rows::CameraPins(pins)).encode();
            let decoded = Record::decode(&encoded);
            assert_eq!(decoded.len(), 1);
            run3::receive(&mut root, 6, &decoded[0]);
            let len = root.run3.as_ref().unwrap().layout.counter_len();
            let out = run3::timer(&mut root, event(130, vec![0; len]));
            let selected = &root.run3.as_ref().unwrap().selection;
            assert_eq!(selected.len(), 8);
            for ip in addresses {
                assert!(selected.contains(&(ip, 0)));
            }
            assert_eq!(
                selected
                    .iter()
                    .filter(|(ip, _)| *ip <= 20)
                    .map(|x| x.0)
                    .collect::<Vec<_>>(),
                vec![20, 19, 18, 17, 16, 15]
            );
            assert!(records(&out).iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:Rows::CameraPins(v),..}) if v==&vec![(101,Some(addresses[0])),(102,Some(addresses[1]))])));
        }
    }
}

#[test]
fn missing_reserved_attachments_are_explicit_and_do_not_become_general_slots() {
    let mut root = logger(LOGGER, vec![]);
    run3::receive(
        &mut root,
        1,
        &record(
            1,
            Rows::CameraCandidates((1..=20).map(|ip| (ip, 100)).collect()),
        ),
    );
    // A matching numeric port at another switch, or a forged S6 envelope,
    // must not claim the reservation. Exercise the real log path as well.
    let mut earlier=vec![];
    for (origin, sw) in [(5u32, 5u8), (5, 6)] {
        let candidate = record(sw, Rows::CameraPins(vec![(101, Some(99))]));
        let mut payload = origin.to_le_bytes().to_vec();
        payload.extend((sw as u32).to_le_bytes());
        payload.extend(candidate.encode());
        root.on_report(&payload, 0, &mut earlier);
    }
    run3::receive(
        &mut root,
        6,
        &record(6, Rows::CameraPins(vec![(100, Some(88))])),
    );
    let len = root.run3.as_ref().unwrap().layout.counter_len();
    let mut out = earlier;
    out.extend(run3::timer(&mut root, event(130, vec![0; len])));
    assert_eq!(root.run3.as_ref().unwrap().selection.len(), 6);
    assert!(records(&out).iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:Rows::CameraPins(v),..}) if v==&vec![(101,None),(102,None)])));
    run3::receive(
        &mut root,
        6,
        &record(6, Rows::CameraPins(vec![(101, Some(99))])),
    );
    assert_eq!(root.run3.as_ref().unwrap().selection.len(), 6);
}

#[test]
fn reserved_producer_bypasses_steady_rule_and_ignores_ack_only_sources() {
    let mut source = logger(6, vec![0, 101, 102]);
    let state = source.run3.as_mut().unwrap();
    for (ip, port, class) in [(1, 101, 3), (20, 101, 1), (30, 102, 1), (40, 103, 1)] {
        state.learner.source_ports.insert(ip, [port].into());
        state.learner.pairs.insert(
            run3_discovery::Pair {
                src: ip,
                dst: 1000,
                class,
            },
            ip as _,
        );
    }
    let layout = state.layout;
    let mut wire = vec![];
    for tick in 1..=120 {
        // No 10-second steady history: general camera selection cannot qualify.
        let out = run3::timer(&mut source, event(tick, vec![0; layout.counter_len()]));
        for action in out {
            if let Action::InjectPacket { port, payload, .. } = action {
                if port.0 == 0 {
                    wire.extend(Record::decode(&payload[8..]));
                }
            }
        }
    }
    assert!(wire.iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:Rows::CameraPins(v),..}) if v==&vec![(101,Some(20)),(102,Some(30))])));
    assert!(!wire.iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:Rows::CameraCandidates(v),..}) if !v.is_empty())));
}

#[test]
fn early_reserved_native_counters_cover_fifty_reference_bins_at_both_observations() {
    use crate::run3_discovery::{DEFAULT_BUCKETS, tests::Probe};
    use competitive_net_sim::{IpAddr, Packet, PacketId, PacketKind, PortId};
    let mut source = logger(6, vec![0, 101, 102]);
    let mut root = logger(LOGGER, vec![0]);
    let mut receiver = logger(8, vec![0, 100]);
    let mut source_vm = Probe::new(DEFAULT_BUCKETS, 16);
    let mut receiver_vm = Probe::new(DEFAULT_BUCKETS, 16);
    let addresses = [0xc0000201, 0xc6336402];
    let mut history = vec![];
    let mut first_source_install = None;
    let mut first_receiver_install = None;
    let network_records = |actions: &[Action]| actions.iter().flat_map(|a| {
        if let Action::InjectPacket { port, payload, .. } = a {
            if port.0 == 0 { return Record::decode(&payload[8..]); }
        }
        vec![]
    }).collect::<Vec<_>>();
    let apply = |vm: &mut Probe, actions: &[Action]| {
        let controls: Vec<_> = actions.iter().filter(|a| matches!(a,
            Action::InstallTableEntry { .. } | Action::DeleteTableEntry { .. })).cloned().collect();
        vm.apply(&controls);
    };
    for tick in 1u16..=100 {
        for (slot, ip) in addresses.iter().enumerate() {
            for n in 0..(3 + slot) {
                let mut packet = Packet::new(PacketId::new(tick as u64 * 100 + slot as u64 * 10 + n as u64), std::time::Duration::ZERO, 1000);
                packet.ip_src = IpAddr(*ip);
                packet.ip_dst = IpAddr(0xcb007109);
                packet.ingress_port = Some(PortId::new(101 + slot as u16));
                packet.harness_egress = Some(PortId::new(0));
                packet.ip_proto = 6;
                packet.kind = PacketKind::Data;
                packet.ip_ttl = 63;
                packet.seq = Some(tick as u64 * 100 + n as u64);
                source_vm.run(packet.clone());
                packet.ingress_port = Some(PortId::new(0));
                packet.harness_egress = Some(PortId::new(100));
                receiver_vm.run(packet);
            }
        }
        let sent = run3::timer(&mut source, event(tick, source_vm.snapshot()));
        if camera_installs(&sent)>0 { first_source_install.get_or_insert(tick); }
        apply(&mut source_vm, &sent);
        for r in network_records(&sent) {
            run3::receive(&mut root, 6, &r);
            history.push(r);
        }
        let len = root.run3.as_ref().unwrap().layout.counter_len();
        let selected = run3::timer(&mut root, event(tick, vec![0;len]));
        for r in network_records(&selected) {
            run3::receive(&mut source, LOGGER, &r);
            run3::receive(&mut receiver, LOGGER, &r);
        }
        let arrived = run3::timer(&mut receiver, event(tick, receiver_vm.snapshot()));
        if camera_installs(&arrived)>0 { first_receiver_install.get_or_insert(tick); }
        apply(&mut receiver_vm, &arrived);
        history.extend(network_records(&arrived));
    }
    assert!(first_source_install.is_some_and(|tick| tick < 10));
    assert!(first_receiver_install.is_some_and(|tick| tick < 10));
    assert_eq!(root.run3.as_ref().unwrap().selection, vec![(addresses[0],0),(addresses[1],0)]);
    for (slot, ip) in addresses.iter().enumerate() {
        for (switch, emission) in [(6,true),(8,false)] {
            let rows: Vec<_> = history.iter().filter_map(|r| match r {
                Record::Fine(fine_series::Report::CameraIpWindow { switch: sw, ip: source, start, emitted, host_offered, .. }) if *sw==switch && source==ip => {
                    assert_eq!(*start,10);
                    Some(if emission {emitted} else {host_offered})
                }
                _=>None,
            }).collect();
            assert!(!rows.is_empty(), "missing reference for source {ip} at S{switch}");
            for bins in rows { assert_eq!(bins, &vec![Some(bursts::encode_count((3+slot) as u64));50]); }
        }
    }
}

#[test]
fn pins_first_discovered_after_early_freeze_stay_explicitly_missing() {
    let mut root = logger(LOGGER, vec![]);
    let len = root.run3.as_ref().unwrap().layout.counter_len();
    run3::timer(&mut root, event(5, vec![0;len]));
    run3::receive(&mut root, 6, &record(6,Rows::CameraPins(vec![(101,Some(42)),(102,Some(43))])));
    let out = run3::timer(&mut root,event(130,vec![0;len]));
    assert!(root.run3.as_ref().unwrap().selection.is_empty());
    assert!(records(&out).iter().any(|r| matches!(r,Record::Run3(run3::Report { rows:Rows::CameraPins(pins),..}) if pins==&vec![(101,None),(102,None)])));
}
