//! Boundary, freshness and propagation tests for border liveness.
use crate::{
    border::{self, Border},
    router,
};
use std::collections::BTreeSet;
use switch_program_sdk::*;

fn info() -> wire::A4InfoW {
    wire::A4InfoW {
        as_id: 1,
        switches: vec![11, 12, 13, 14],
        queue_bytes: 12500,
        internal: vec![
            wire::A4LinkW {
                a: 11,
                a_port: 1,
                b: 12,
                b_port: 1,
            },
            wire::A4LinkW {
                a: 11,
                a_port: 2,
                b: 13,
                b_port: 1,
            },
            wire::A4LinkW {
                a: 12,
                a_port: 2,
                b: 14,
                b_port: 1,
            },
        ],
        own: vec![],
        borders: vec![
            wire::A4BorderW {
                switch: 11,
                port: 3,
                peer_as: 2,
                rel: wire::A4_PEER,
            },
            wire::A4BorderW {
                switch: 12,
                port: 3,
                peer_as: 2,
                rel: wire::A4_PEER,
            },
            wire::A4BorderW {
                switch: 11,
                port: 4,
                peer_as: 99,
                rel: wire::A4_TIER1,
            },
            wire::A4BorderW {
                switch: 11,
                port: 5,
                peer_as: 3,
                rel: 0,
            },
        ],
        routes: vec![
            route(11, 3, 0x0a02_0000, 24, wire::A4_PEER),
            route(12, 3, 0x0a02_0000, 24, wire::A4_PEER),
            route(11, 4, 0, 0, wire::A4_TIER1),
        ],
    }
}

fn route(switch: u32, port: u16, addr: u32, len: u8, rel: u8) -> wire::A4RouteW {
    wire::A4RouteW {
        switch,
        port,
        addr,
        len,
        rel,
        as_path: vec![2],
        med: 0,
    }
}

fn event(proto: u8, port: u16, now: u64, payload: Vec<u8>) -> PuntEvent {
    PuntEvent {
        now_ns: now,
        arrived_ns: now,
        switch_id: 11,
        ingress_port: port,
        reason: PuntReason::Custom(proto as u32),
        packet_size: 20 + payload.len() as u64,
        ip_src: 0,
        ip_dst: router::CTRL_IP,
        ip_proto: proto,
        ip_ttl: 1,
        payload,
        seq: 0,
        harness_egress: None,
    }
}

fn reply(mark_time: u64) -> wire::TraceReplyW {
    wire::TraceReplyW {
        mark_switch: 11,
        mark_port: 3,
        delivered: false,
        drop_reason: 1,
        hops: vec![
            wire::TraceHopW {
                switch_id: 11,
                arrived_at_ns: mark_time,
            },
            wire::TraceHopW {
                switch_id: 21,
                arrived_at_ns: mark_time + 1_000_000,
            },
        ],
    }
}

fn trace(r: wire::TraceReplyW, now: u64) -> PuntEvent {
    let mut e = event(254, 3, now, postcard::to_allocvec(&r).unwrap());
    e.reason = PuntReason::Custom(0xffff_fffe);
    e
}

fn status(origin: u32, seq: u64, ports: &[u16], ingress: u16) -> PuntEvent {
    let mut bytes = vec![1];
    bytes.extend(origin.to_le_bytes());
    bytes.extend(seq.to_le_bytes());
    for p in ports {
        bytes.extend(p.to_le_bytes());
    }
    event(border::PROTO_STATUS, ingress, 1_000_000_000, bytes)
}

#[test]
fn border_silence_requires_a_live_internal_helper() {
    let i = info();
    let mut b = Border::new(&i, 11);
    let all_helpers_down = BTreeSet::from([(12, 1), (11, 2)]);
    let (_, changed) = b.tick(&i, 11, border::DEAD_NS * 10, &all_helpers_down);
    assert!(!changed);
    assert!(
        b.down(11).is_empty(),
        "no helper means unknown, not a failed border"
    );
    let resumed = border::DEAD_NS * 10 + 1;
    let (_, changed) = b.tick(&i, 11, resumed, &BTreeSet::new());
    assert!(
        !changed && b.down(11).is_empty(),
        "a recovered helper gets time to send a fresh probe"
    );
    let (_, changed) = b.tick(&i, 11, resumed + border::DEAD_NS, &BTreeSet::new());
    assert!(!changed && b.down(11).is_empty());
    let (_, changed) = b.tick(&i, 11, resumed + border::DEAD_NS + 1, &BTreeSet::new());
    assert!(changed);
    assert_eq!(b.down(11), BTreeSet::from([(11, 3)]));
}

#[test]
fn probe_jobs_stop_when_the_helpers_remote_link_endpoint_is_down() {
    let i = info();
    let mut helper = Border::new(&i, 13);
    let (actions, _) = helper.tick(&i, 13, 0, &BTreeSet::from([(11, 2)]));
    assert!(actions.iter().all(|a| !matches!(a,
        Action::InjectPacket { ip_proto, .. } if *ip_proto == border::PROTO_PROBE)));
    let (actions, _) = helper.tick(&i, 13, 50_000_000, &BTreeSet::new());
    assert!(actions.iter().any(|a| matches!(a,
        Action::InjectPacket { ip_proto, .. } if *ip_proto == border::PROTO_PROBE)));
}

#[test]
fn fresh_trace_recovers_border_and_replay_does_not_extend_liveness() {
    let i = info();
    let mut b = Border::new(&i, 11);
    b.tick(&i, 11, border::DEAD_NS + 1, &BTreeSet::new());
    let marked = 1_000_000_000;
    let (actions, changed) = b.receive(&i, 11, &trace(reply(marked), marked + 2_000_000));
    assert!(changed && b.down(11).is_empty());
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::DeclareLink { port, up: true } if port.0 == 3))
    );
    let advertised: BTreeSet<_> = actions
        .iter()
        .filter_map(|a| match a {
            Action::InjectPacket { port, ip_proto, .. } if *ip_proto == border::PROTO_STATUS => Some(port.0),
            _ => None,
        })
        .collect();
    assert_eq!(advertised, BTreeSet::from([1, 2]));
    let (_, changed) = b.receive(&i, 11, &trace(reply(marked), marked + border::DEAD_NS - 1));
    assert!(!changed);
    b.tick(&i, 11, marked + border::DEAD_NS + 1, &BTreeSet::new());
    assert_eq!(
        b.down(11),
        BTreeSet::from([(11, 3)]),
        "replaying a prior trace must not renew its timestamp"
    );
}

#[test]
fn border_rejects_malformed_stale_foreign_and_multihop_traces() {
    let i = info();
    let marked = 1_000_000_000;
    let now = marked + 2_000_000;
    let mut invalid = Vec::new();
    for mutate in [
        |r: &mut wire::TraceReplyW| r.mark_switch = 12,
        |r: &mut wire::TraceReplyW| r.mark_port = 4,
        |r: &mut wire::TraceReplyW| r.delivered = true,
        |r: &mut wire::TraceReplyW| r.drop_reason = 7,
        |r: &mut wire::TraceReplyW| r.hops[0].switch_id = 12,
        |r: &mut wire::TraceReplyW| r.hops[1].switch_id = 12,
        |r: &mut wire::TraceReplyW| r.hops[0].arrived_at_ns = 2_000_000_000,
        |r: &mut wire::TraceReplyW| r.hops[1].arrived_at_ns = 2_000_000_000,
        |r: &mut wire::TraceReplyW| {
            r.hops.pop();
        },
        |r: &mut wire::TraceReplyW| r.hops.push(wire::TraceHopW {
                switch_id: 22,
                arrived_at_ns: 1_001_000_001,
            }),
    ] {
        let mut r = reply(marked);
        mutate(&mut r);
        invalid.push(trace(r, now));
    }
    invalid.push(trace(reply(0), now));
    let mut not_trace = trace(reply(marked), now);
    not_trace.reason = PuntReason::NoRoute;
    invalid.push(not_trace);
    let mut wrong_proto = trace(reply(marked), now);
    wrong_proto.ip_proto = 17;
    invalid.push(wrong_proto);
    let mut wrong_port = trace(reply(marked), now);
    wrong_port.ingress_port = 100;
    invalid.push(wrong_port);
    let encoded = postcard::to_allocvec(&reply(marked)).unwrap();
    for n in 0..encoded.len() {
        let mut truncated = trace(reply(marked), now);
        truncated.payload = encoded[..n].to_vec();
        invalid.push(truncated);
    }
    for e in invalid {
        let mut b = Border::new(&i, 11);
        b.tick(&i, 11, border::DEAD_NS + 1, &BTreeSet::new());
        let (actions, changed) = b.receive(&i, 11, &e);
        assert!(
            !changed && actions.is_empty(),
            "accepted invalid trace: {e:?}"
        );
        assert_eq!(b.down(11), BTreeSet::from([(11, 3)]));
    }
}

#[test]
fn internal_status_propagates_failures_recovery_and_rejects_old_sequences() {
    let i = info();
    let mut b = Border::new(&i, 12);
    let (forward, changed) = b.receive(&i, 12, &status(11, 5, &[3], 1));
    assert!(changed);
    assert_eq!(b.down(12), BTreeSet::from([(11, 3)]));
    assert_eq!(forward.len(), 1);
    assert!(
        matches!(&forward[0], Action::InjectPacket { port, ip_proto, .. } if port.0 == 2 && *ip_proto == border::PROTO_STATUS)
    );
    for seq in [4, 5] {
        let (out, changed) = b.receive(&i, 12, &status(11, seq, &[], 1));
        assert!(out.is_empty() && !changed);
        assert_eq!(b.down(12), BTreeSet::from([(11, 3)]));
    }
    let (_, changed) = b.receive(&i, 12, &status(11, 6, &[], 1));
    assert!(changed && b.down(12).is_empty());
    let (out, changed) = b.receive(&i, 12, &status(11, 5, &[3], 1));
    assert!(out.is_empty() && !changed && b.down(12).is_empty());
}

#[test]
fn status_from_external_customer_or_invalid_origin_never_changes_routes() {
    let i = info();
    let mut bad = vec![
        status(12, 1, &[3], 3),
        status(12, 1, &[3], 100),
        status(11, 1, &[3], 1),
        status(999, 1, &[3], 1),
        status(12, 1, &[99], 1),
        status(11, 1, &[4], 1),
    ];
    let payload = status(12, 1, &[3], 1).payload;
    // A status truncated exactly to its 13-byte header is a valid empty
    // down-set, so only truly malformed lengths belong in this test.
    for n in (0..13).chain([14]) {
        bad.push(event(
            border::PROTO_STATUS,
            1,
            1_000_000_000,
            payload[..n].to_vec(),
        ));
    }
    let mut wrong_version = status(12, 1, &[3], 1);
    wrong_version.payload[0] = 2;
    bad.push(wrong_version);
    for e in bad {
        let mut b = Border::new(&i, 11);
        let (out, changed) = b.receive(&i, 11, &e);
        assert!(
            out.is_empty() && !changed && b.down(11).is_empty(),
            "accepted invalid status: {e:?}"
        );
    }
}

#[test]
fn high_degree_helper_gets_time_to_complete_its_probe_sweeps() {
    let mut i = info();
    i.internal.retain(|link| link.a == 11 && link.b == 13);
    for port in 10..138 {
        i.routes
            .push(route(11, port, 0x0a03_0001, 32, wire::A4_PEER));
    }
    let mut b = Border::new(&i, 11);
    // The single helper can emit at most eight probes each 50ms tick. With
    // 129 borders, the baseline 750ms silence limit is shorter than one sweep.
    let (_, changed) = b.tick(&i, 11, border::DEAD_NS + 1, &BTreeSet::new());
    assert!(!changed && b.down(11).is_empty());
    let (_, changed) = b.tick(&i, 11, 3_000_000_000, &BTreeSet::new());
    assert!(
        !changed && b.down(11).is_empty(),
        "give a busy helper multiple complete sweeps"
    );
    let (_, changed) = b.tick(&i, 11, 10_000_000_000, &BTreeSet::new());
    assert!(changed);
    assert_eq!(
        b.down(11).len(),
        129,
        "extended timeout must still detect persistent silence"
    );
}

#[test]
fn probes_target_only_advertised_non_tier1_ports_and_are_bounded() {
    let mut i = info();
    for port in 10..40 {
        i.routes
            .push(route(11, port, 0x0a03_0001, 32, wire::A4_PEER));
    }
    let mut helper = Border::new(&i, 13);
    let mut probed = BTreeSet::new();
    for tick in 0..10 {
        let (out, _) = helper.tick(&i, 13, tick * 50_000_000, &BTreeSet::new());
        let probes: Vec<_> = out
            .into_iter()
            .filter_map(|a| match a {
                Action::InjectPacket {
                    port,
                    ip_src,
                    ip_dst,
                    ip_proto,
                    ip_ttl,
                    size_bytes,
                    ..
                } if ip_proto == border::PROTO_PROBE => {
                    Some((port.0, ip_src, ip_dst, ip_ttl, size_bytes))
                }
                _ => None,
            })
            .collect();
        assert!(probes.len() <= 8, "per-tick send work is bounded");
        for (via, src, dst, ttl, size) in probes {
            assert_eq!(via, 1);
            assert_eq!(ttl, 1);
            assert_eq!(size, 20);
            assert_eq!(src & 0xffff, 0);
            let target = (src >> 16) as u16;
            assert!(target == 3 || (10..40).contains(&target));
            assert_ne!(target, 4, "Tier-1 is not probed");
            assert_ne!(target, 5, "unsigned neighbour is not probed");
            if target >= 10 {
                assert_eq!(dst, 0x0a03_0001, "/32 probe uses the exact address");
            }
            probed.insert(target);
        }
    }
    assert_eq!(
        probed.len(),
        31,
        "round-robin work must reach every eligible port"
    );
}

#[test]
fn rejected_traces_and_statuses_are_counted_until_taken() {
    let i = info();
    let mut b = Border::new(&i, 11);
    let mut foreign = reply(1_000_000_000);
    foreign.mark_switch = 12;
    b.receive(&i, 11, &trace(foreign, 1_002_000_000));
    b.receive(&i, 11, &status(999, 1, &[3], 1));
    b.receive(&i, 11, &status(12, 1, &[99], 1));
    // Valid, duplicate and our own echoed status are not rejections.
    b.receive(&i, 11, &status(12, 1, &[3], 1));
    b.receive(&i, 11, &status(12, 1, &[3], 2));
    b.receive(&i, 11, &status(11, 1, &[3], 1));
    assert_eq!(b.take_rejected(), (1, 2));
    assert_eq!(b.take_rejected(), (0, 0));
}

#[test]
fn borders_are_unmeasured_only_while_no_internal_helper_is_live() {
    let i = info();
    let mut b = Border::new(&i, 11);
    assert!(b.measured());
    b.tick(&i, 11, 1, &BTreeSet::from([(12, 1), (11, 2)]));
    assert!(!b.measured());
    b.tick(&i, 11, 2, &BTreeSet::new());
    assert!(b.measured());
    let mut no_borders = Border::new(&i, 13);
    no_borders.tick(&i, 13, 1, &BTreeSet::from([(11, 2)]));
    assert!(no_borders.measured(), "a switch without probed borders has nothing unknown");
}

fn rtt_record(entries: &[[u64; 6]]) -> Vec<crate::snapshot::Entry> {
    entries
        .iter()
        .map(|e| crate::snapshot::Entry { key: e[..2].to_vec(), cumulative: e[2..5].to_vec(), extra: e[5..].to_vec() })
        .collect()
}

#[test]
fn probes_sent_and_accepted_replies_are_counted_per_border_port_with_the_max_since_last() {
    let i = info();
    let mut helper = Border::new(&i, 13);
    let (actions, _) = helper.tick(&i, 13, 0, &BTreeSet::new());
    assert!(helper.take_rtt().is_empty(), "an attempt is not an admission");
    helper.admitted(&actions, 0);
    // The helper probes switch 11's port 3 and cannot see the reply.
    assert_eq!(helper.take_rtt(), rtt_record(&[[11, 3, 1, 0, 0, 0]]));
    let mut b = Border::new(&i, 11);
    assert_eq!(b.take_rtt(), vec![], "nothing observed yet");
    b.receive(&i, 11, &trace(reply(1_000_000_000), 1_002_000_000));
    b.receive(&i, 11, &trace(reply(2_000_000_000), 2_001_500_000));
    assert_eq!(b.take_rtt(), rtt_record(&[[11, 3, 0, 2, 3500, 2000]]));
    b.receive(&i, 11, &trace(reply(3_000_000_000), 3_001_000_000));
    assert_eq!(b.take_rtt(), rtt_record(&[[11, 3, 0, 3, 4500, 1000]]));
}

#[test]
fn a_rejected_trace_reply_is_not_a_border_round_trip() {
    let i = info();
    let mut b = Border::new(&i, 11);
    let mut foreign = reply(1_000_000_000);
    foreign.mark_switch = 12;
    b.receive(&i, 11, &trace(foreign, 1_002_000_000));
    assert_eq!(b.take_rtt(), vec![]);
}


fn admission(port: u16, sent: u64) -> PuntEvent {
    let mut payload = vec![2];
    payload.extend(port.to_le_bytes());
    payload.extend(sent.to_le_bytes());
    event(border::PROTO_STATUS, 2, sent + 1, payload)
}

#[test]
fn corroborated_400ms_failure_requires_two_admissions_and_recovers_only_with_both_signals() {
    let i = info();
    let ms = 1_000_000;
    for heartbeat_first in [false, true] {
        let mut b = Border::new(&i, 11);
        b.receive(&i, 11, &trace(reply(100 * ms), 102 * ms));
        b.heartbeat_update(&i, 11, 100 * ms, [(3, 100 * ms)].into());
        b.receive(&i, 11, &admission(3, 250 * ms));
        b.receive(&i, 11, &admission(3, 350 * ms));
        b.tick(&i, 11, 499 * ms, &BTreeSet::new());
        assert!(b.down(11).is_empty());
        b.tick(&i, 11, 500 * ms, &BTreeSet::new());
        assert!(b.down(11).contains(&(11, 3)));
        if heartbeat_first {
            b.heartbeat_update(&i, 11, 600 * ms, [(3, 600 * ms)].into());
            assert!(b.down(11).contains(&(11, 3)), "old probe cannot recover");
            b.receive(&i, 11, &trace(reply(650 * ms), 652 * ms));
        } else {
            b.receive(&i, 11, &trace(reply(600 * ms), 602 * ms));
            assert!(b.down(11).contains(&(11, 3)), "probe alone cannot recover enrolled peer");
            b.heartbeat_update(&i, 11, 650 * ms, [(3, 650 * ms)].into());
        }
        assert!(!b.down(11).contains(&(11, 3)));
    }
}

#[test]
fn missing_measurement_or_participation_never_accelerates_failure() {
    let i = info();
    let ms = 1_000_000;
    for missing in 0..5 {
        let mut b = Border::new(&i, 11);
        b.receive(&i, 11, &trace(reply(100 * ms), 102 * ms));
        if missing != 0 {
            b.heartbeat_update(&i, 11, 100 * ms, [(3, 100 * ms)].into());
        }
        if missing != 1 {
            b.receive(&i, 11, &admission(3, 250 * ms));
        }
        if missing != 2 {
            b.receive(&i, 11, &admission(3, 350 * ms));
        }
        if missing == 3 {
            b.heartbeat_update(&i, 11, 450 * ms, [(3, 450 * ms)].into());
        }
        let down = if missing == 4 { BTreeSet::from([(11, 1), (11, 2)]) } else { BTreeSet::new() };
        b.tick(&i, 11, 500 * ms, &down);
        assert!(!b.down(11).contains(&(11, 3)), "case {missing}");
    }
}

#[test]
fn a_heartbeat_cannot_override_the_existing_probe_timeout() {
    let i = info();
    let ms = 1_000_000;
    let mut b = Border::new(&i, 11);
    b.receive(&i, 11, &trace(reply(100 * ms), 102 * ms));
    b.heartbeat_update(&i, 11, 800 * ms, [(3, 800 * ms)].into());
    b.tick(&i, 11, 851 * ms, &BTreeSet::new());
    assert!(b.down(11).contains(&(11, 3)));
}

#[test]
fn invalid_admission_receipts_cannot_supply_acceleration_evidence() {
    let i = info();
    let ms = 1_000_000;
    for invalid in 0..4 {
        let mut b = Border::new(&i, 11);
        b.receive(&i, 11, &trace(reply(100 * ms), 102 * ms));
        b.heartbeat_update(&i, 11, 100 * ms, [(3, 100 * ms)].into());
        for sent in [250 * ms, 350 * ms] {
            let mut receipt = admission(3, sent);
            match invalid {
                0 => receipt.ingress_port = 3, // foreign
                1 => receipt.payload.pop().map(|_| ()).unwrap(),
                2 => receipt.now_ns = sent - 1, // future
                3 => receipt.now_ns = sent + crate::heartbeat::DEAD_NS, // stale
                _ => unreachable!(),
            }
            b.receive(&i, 11, &receipt);
        }
        b.tick(&i, 11, 500 * ms, &BTreeSet::new());
        assert!(!b.down(11).contains(&(11, 3)), "invalid receipt case {invalid}");
        assert_eq!(b.take_rejected().1, 2);
    }
}
