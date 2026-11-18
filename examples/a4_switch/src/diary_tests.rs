//! What the running switch writes to its diary: header, link beliefs with
//! their cause, border measurability, route changes and the period.
use crate::diary::{Cause, Counter, VERSION};

const FIRST_PERIOD_NS: u64 = 500_000_000;
const SECOND_PERIOD_NS: u64 = 1_000_000_000;
const THIRD_PERIOD_NS: u64 = 1_500_000_000;
use crate::tests::{hello, hello_sent, info, packet, switch, switch_in, timer};
use crate::{border, control, A4Switch};
use switch_program_sdk::*;
use wire::*;

/// Diary writes as (first record's kind, the rest of the write).
fn records(actions: &[Action]) -> Vec<(u8, Vec<u8>)> {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::LogWrite { bytes } => Some((bytes[0], bytes[1..].to_vec())),
            _ => None,
        })
        .collect()
}

fn of_kind(actions: &[Action], kind: u8) -> Vec<(u8, Vec<u8>)> {
    records(actions).into_iter().filter(|r| r.0 == kind).collect()
}

/// Ports and origins here are below 128, so each varint is one byte.
fn link(port: u16, up: bool, cause: Cause, origin: u32) -> (u8, Vec<u8>) {
    assert!(port < 128 && origin < 128);
    (1, vec![port as u8, (cause as u8) << 1 | up as u8, origin as u8])
}

/// Switch 11 also peers with AS 2 on port 4, so it probes that border.
fn peering_switch(me: u32) -> A4Switch {
    let mut i = info();
    i.borders.push(A4BorderW {
        switch: 11,
        port: 4,
        peer_as: 2,
        rel: A4_PEER,
    });
    i.routes.push(A4RouteW {
        addr: 0x0a02_0000,
        len: 24,
        switch: 11,
        port: 4,
        rel: A4_PEER,
        as_path: vec![2],
        med: 0,
    });
    switch_in(i, me)
}

fn trace_reply(port: u16, marked: u64) -> PuntEvent {
    let reply = TraceReplyW {
        mark_switch: 11,
        mark_port: port,
        delivered: false,
        drop_reason: 1,
        hops: vec![
            TraceHopW {
                switch_id: 11,
                arrived_at_ns: marked,
            },
            TraceHopW {
                switch_id: 21,
                arrived_at_ns: marked + 1_000_000,
            },
        ],
    };
    let mut e = packet(254, port, postcard::to_allocvec(&reply).unwrap(), marked + 2_000_000);
    e.reason = PuntReason::Custom(0xffff_fffe);
    e
}

fn status(origin: u32, seq: u64, ports: &[u16], ingress: u16, now: u64) -> PuntEvent {
    let mut bytes = vec![1];
    bytes.extend(origin.to_le_bytes());
    bytes.extend(seq.to_le_bytes());
    ports.iter().for_each(|p| bytes.extend(p.to_le_bytes()));
    packet(border::PROTO_STATUS, ingress, bytes, now)
}

#[test]
fn the_first_timer_claims_logging_and_writes_one_diary_header() {
    let names = |acts: &[Action]| acts.iter().filter(|a| matches!(a, Action::NameLoggingSwitch)).count();
    let headers = |acts: &[Action]| {
        acts.iter()
            .filter(|a| matches!(a, Action::LogWrite { bytes } if bytes[..2] == [0, VERSION]))
            .count()
    };
    let mut s = switch(13);
    let first = s.on_timer(timer(0));
    assert_eq!((names(&first), headers(&first)), (1, 1));
    assert!(records(&first).iter().all(|(kind, _)| !matches!(kind, 8 | 11)), "probes only in A4_PROBE builds");
    assert_eq!(
        records(&first).iter().filter(|(kind, _)| *kind == 21).count(),
        1,
        "the Tier-1 drop classes are logged once"
    );
    let later = s.on_timer(timer(control::TICK_NS));
    assert_eq!((names(&later), headers(&later)), (0, 0));
}

#[test]
fn a_hello_timeout_and_recovery_write_link_records_with_hello_cause() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    s.on_punt(hello(2, 13, control::DEAD_NS));
    let down = s.on_timer(timer(control::DEAD_NS + 1));
    assert_eq!(of_kind(&down, 1), vec![link(1, false, Cause::Hello, 0)]);
    let up = s.on_punt(hello(1, 12, control::DEAD_NS + 2));
    assert_eq!(of_kind(&up, 1), vec![link(1, true, Cause::Hello, 0)]);
}

#[test]
fn losing_and_regaining_a_link_writes_route_changes_with_the_default_exit() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    s.on_punt(hello(2, 13, control::DEAD_NS));
    let down = s.on_timer(timer(control::DEAD_NS + 1));
    // Switch 14's prefix was reached through 12; the default stays on port 3.
    assert_eq!(of_kind(&down, 7), vec![(7, vec![0, 1, 4])]);
    let up = s.on_punt(hello(1, 12, control::DEAD_NS + 2));
    assert_eq!(of_kind(&up, 7), vec![(7, vec![1, 0, 4])]);
}

#[test]
fn probe_silence_and_a_fresh_reply_write_border_link_records() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    let t = border::DEAD_NS;
    s.on_punt(hello(1, 12, t));
    s.on_punt(hello(2, 13, t));
    let down = s.on_timer(timer(t + 1));
    assert_eq!(of_kind(&down, 1), vec![link(4, false, Cause::ProbeSilence, 0)]);
    let up = s.on_punt(trace_reply(4, t + 10_000_000));
    assert_eq!(of_kind(&up, 1), vec![link(4, true, Cause::ProbeReply, 0)]);
}

#[test]
fn a_status_from_another_switch_writes_its_ports_with_that_origin() {
    let mut s = peering_switch(12);
    let down = s.on_punt(status(11, 1, &[4], 1, 1_000));
    assert_eq!(of_kind(&down, 1), vec![link(4, false, Cause::Status, 11)]);
    let up = s.on_punt(status(11, 2, &[], 1, 2_000));
    assert_eq!(of_kind(&up, 1), vec![link(4, true, Cause::Status, 11)]);
}

#[test]
fn losing_every_helper_writes_borders_unknown_and_regaining_one_writes_known() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    let lost = s.on_timer(timer(control::DEAD_NS + 1));
    assert!(records(&lost).contains(&(2, vec![0])), "{:?}", records(&lost));
    s.on_punt(hello(1, 12, control::DEAD_NS + 2));
    let regained = s.on_timer(timer(control::DEAD_NS + 3));
    assert!(records(&regained).contains(&(2, vec![1])), "{:?}", records(&regained));
}

/// The period write is exactly `head`: no refusals, so no inject record.
fn assert_period(write: &(u8, Vec<u8>), head: &[u8]) {
    assert_eq!([vec![write.0], write.1.clone()].concat(), head);
}

#[test]
fn the_first_period_write_comes_at_500_ms_and_carries_nonzero_counts_and_nothing_when_quiet() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    s.on_punt(status(999, 1, &[], 1, 1_000));
    let early = s.on_timer(timer(FIRST_PERIOD_NS - 1));
    assert!(records(&early).iter().all(|(kind, _)| ![3, 5, 6].contains(kind)));
    let due = records(&s.on_timer(timer(FIRST_PERIOD_NS)));
    assert_eq!(due.iter().map(|r| r.0).collect::<Vec<_>>(), vec![12, 3], "selfcheck, period; coverage was written at startup");
    assert_period(&due[1], &[3, 1, Counter::StatusRejected as u8, 1]);
    let quiet = records(&s.on_timer(timer(SECOND_PERIOD_NS)));
    assert!(quiet.is_empty(), "{quiet:?}");
}

#[test]
fn queue_drops_from_every_timer_in_the_period_reach_the_period_write() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    let drops = |dropped, queues: Vec<u32>| PortDrops { port: 2, dropped, policy: 1, queues };
    let mut early = timer(1_000);
    early.port_drops = vec![drops(2, vec![0, 0, 0, 2, 0])];
    s.on_timer(early);
    let mut due = timer(FIRST_PERIOD_NS);
    due.port_drops = vec![drops(1, vec![0, 0, 0, 0, 1])];
    // Link changes from the same callback come first.
    let write = of_kind(&s.on_timer(due), 5).pop().unwrap();
    assert_period(&write, &[5, 1, 2, 3, 2, 5, 0, 0, 0, 2, 1]);
}

fn reply_punt(payload: Vec<u8>, now: u64) -> PuntEvent {
    let mut e = packet(254, 4, payload, now);
    e.reason = PuntReason::Custom(0xffff_fffe);
    e
}

#[test]
fn the_selfcheck_reports_counters_seen_and_the_first_trace_reply_in_milliseconds() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    s.on_punt(trace_reply(4, 100_000_000));
    s.on_punt(trace_reply(4, 200_000_000));
    let mut due = timer(FIRST_PERIOD_NS);
    due.counters = vec![CounterSnapshotW { id: CounterArrayIdW(1), values: vec![3] }];
    assert_eq!(of_kind(&s.on_timer(due), 12), vec![(12, vec![1, 102, 0, 0, 0])]);
}

#[test]
fn the_selfcheck_counts_rejected_trace_replies_cumulatively_and_is_written_on_change() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    s.on_punt(reply_punt(vec![0xff], 7_000_000));
    let first = of_kind(&s.on_timer(timer(FIRST_PERIOD_NS)), 12);
    assert_eq!(first, vec![(12, vec![0, 7, 1, 0, 0])]);
    s.on_punt(reply_punt(vec![0xff], 8_000_000));
    let second = of_kind(&s.on_timer(timer(SECOND_PERIOD_NS)), 12);
    assert_eq!(second, vec![(12, vec![0, 7, 2, 0, 0])]);
    assert!(of_kind(&s.on_timer(timer(THIRD_PERIOD_NS)), 12).is_empty(), "unchanged");
}

#[test]
fn a_sampled_trace_reply_is_aggregated_and_not_counted_as_rejected() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    let reply = TraceReplyW {
        mark_switch: 11,
        mark_port: 3,
        delivered: true,
        drop_reason: 0,
        hops: vec![
            TraceHopW { switch_id: 11, arrived_at_ns: 1_000_000 },
            TraceHopW { switch_id: 13, arrived_at_ns: 5_000_000 },
        ],
    };
    s.on_punt(reply_punt(postcard::to_allocvec(&reply).unwrap(), 7_000_000));
    assert_eq!(s.samples.delivery.len(), 1);
    assert_eq!(of_kind(&s.on_timer(timer(FIRST_PERIOD_NS)), 12), vec![(12, vec![0, 7, 0, 0, 0])]);
}

fn sampled_reply(delivered: bool, now: u64) -> PuntEvent {
    let reply = TraceReplyW {
        mark_switch: 11,
        mark_port: 3,
        delivered,
        drop_reason: if delivered { 0 } else { 7 },
        hops: vec![
            TraceHopW { switch_id: 11, arrived_at_ns: 1_000_000 },
            TraceHopW { switch_id: 13, arrived_at_ns: 5_000_000 },
        ],
    };
    reply_punt(postcard::to_allocvec(&reply).unwrap(), now)
}

#[test]
fn samples_are_written_ahead_of_the_period_and_only_when_they_changed() {
    let mut s = peering_switch(11);
    s.on_timer(timer(0));
    s.on_punt(sampled_reply(true, 7_000_000));
    s.on_punt(sampled_reply(false, 8_000_000));
    // Silent neighbours also produce link and route records; ignore them.
    let kinds = |acts: &[Action]| records(acts).iter().map(|r| r.0).filter(|k| ![1, 2, 7].contains(k)).collect::<Vec<_>>();
    assert_eq!(kinds(&s.on_timer(timer(FIRST_PERIOD_NS))), vec![12, 16, 17]);
    assert!(kinds(&s.on_timer(timer(SECOND_PERIOD_NS))).is_empty(), "unchanged samples are not rewritten");
    s.on_punt(sampled_reply(true, 11_000_000_000));
    assert_eq!(kinds(&s.on_timer(timer(THIRD_PERIOD_NS))), vec![16]);
}

#[test]
fn only_the_lowest_numbered_switch_writes_the_offered_routes_and_ports_once() {
    let mut lowest = switch(11);
    let first = lowest.on_timer(timer(0));
    let route = |switch: u8| vec![switch, 3, 5, 0, 1, 99];
    let mut routes = vec![2];
    routes.extend([0, 0]);
    routes.extend(route(11));
    routes.extend([0, 0]);
    routes.extend(route(12));
    assert_eq!(of_kind(&first, 14), vec![(14, routes)]);
    let border = |switch: u8| vec![switch, 3, 99, 5];
    let mut ports = vec![0xd4, 0xe1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0, 2];
    ports.extend(border(11));
    ports.extend(border(12));
    assert_eq!(of_kind(&first, 15), vec![(15, ports)]);
    assert_eq!(of_kind(&first, 22), vec![(22, vec![2, 2, 2, 2])]);
    assert_eq!(of_kind(&first, 20), vec![(20, vec![0])]);
    let later = lowest.on_timer(timer(control::TICK_NS));
    assert!(of_kind(&later, 14).is_empty() && of_kind(&later, 15).is_empty());
    for other in [12, 13, 14] {
        let out = switch(other).on_timer(timer(0));
        assert!(of_kind(&out, 14).is_empty() && of_kind(&out, 15).is_empty(), "switch {other}");
    }
}

fn varints(numbers: &[u64]) -> Vec<u8> {
    let mut bytes = vec![];
    numbers.iter().for_each(|&n| crate::diary::varint(&mut bytes, n));
    bytes
}

#[test]
fn hello_delays_are_written_each_period_ahead_of_injection_usage_with_the_max_since_last() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    s.on_punt(hello_sent(1, 12, 1_000_000, 4_500_000));
    s.on_punt(hello_sent(2, 13, 2_000_000, 2_800_000));
    s.on_punt(hello_sent(2, 13, 3_000_000, 3_200_000));
    let record = |hellos: [u64; 2], sums: [u64; 2], maxes: [u64; 2]| {
        let mut b = vec![18];
        b.extend(varints(&[2, 1, hellos[0], sums[0], maxes[0], 2, hellos[1], sums[1], maxes[1]]));
        b
    };
    let first = of_kind(&s.on_timer(timer(FIRST_PERIOD_NS)), 18);
    let want = record([1, 2], [3500, 1000], [3500, 800]);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!([vec![first[0].0], first[0].1.clone()].concat()[..want.len()], want[..]);
        s.on_punt(hello_sent(1, 12, 6_000_000_000, 6_001_000_000));
    let second = of_kind(&s.on_timer(timer(SECOND_PERIOD_NS)), 18);
    let want = [vec![18], varints(&[1, 1, 2, 4500, 1000])].concat();
    assert_eq!(second.len(), 1, "{second:?}");
    assert_eq!([vec![second[0].0], second[0].1.clone()].concat()[..want.len()], want[..], "port 2 saw no hello: not written");
}

#[test]
fn no_hello_no_link_delay_record() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    assert!(of_kind(&s.on_timer(timer(FIRST_PERIOD_NS)), 18).is_empty());
}
