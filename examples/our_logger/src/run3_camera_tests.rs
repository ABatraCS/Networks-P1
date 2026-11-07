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
    actions
        .iter()
        .flat_map(|a| match a {
            Action::LogWrite { bytes } => Record::decode(bytes),
            _ => vec![],
        })
        .collect()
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
        vec![1, 2, 3, 4, 9, 10, 11, 12]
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
        vec![(11, 3000), (13, 4000)]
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
        decoded.extend(records(&run3::timer(&mut me, ev)));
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
        history.extend(records(&sent));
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
        vec![(addresses[0], 3000), (addresses[1], 4000)]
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
