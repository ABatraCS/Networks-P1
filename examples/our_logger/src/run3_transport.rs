//! Regressions for paced report flooding. Reports have no delivery ACK: a fast
//! reverse-direction control packet cannot establish forward report service.
use super::*;

fn node(id: u32) -> OurLogger {
    OurLogger::new(id, vec![0, 1, 2, 3, 100], &[]).0
}
fn data(origin: u32, seq: u32) -> Vec<u8> {
    let mut p = origin.to_le_bytes().to_vec();
    p.extend(seq.to_le_bytes());
    p.extend(
        Record::Run3(run3::Report {
            switch: origin as u8,
            tick: 390,
            offset_ns: 0,
            rows: run3::Rows::Basic(vec![(100, [1, 100, 0, 0])]),
        })
        .encode(),
    );
    p
}
fn recv(me: &mut OurLogger, now: u64, payload: Vec<u8>, ingress: u16) -> Vec<Action> {
    me.on_punt(PuntEvent {
        now_ns: now,
        arrived_ns: now,
        switch_id: me.me,
        ingress_port: ingress,
        reason: PuntReason::Custom(2),
        ip_src: REPORT_IP,
        ip_dst: REPORT_IP,
        ip_proto: PROTO_REPORT,
        ip_ttl: 1,
        packet_size: payload.len() as u64,
        seq: 0,
        harness_egress: None,
        payload,
    })
}
fn packets(out: &[Action]) -> Vec<(u16, Vec<u8>)> {
    out.iter()
        .filter_map(|a| {
            if let Action::InjectPacket { port, payload, .. } = a {
                Some((port.0, payload.clone()))
            } else {
                None
            }
        })
        .collect()
}
fn fits(out: &[Action]) {
    assert!(
        switch_program_sdk::__export::postcard::to_allocvec(out)
            .unwrap()
            .len()
            <= 4096
    );
}

#[test]
fn direct_collector_copy_survives_constrained_actual_export_bucket() {
    use competitive_net_sim::observe::{ExportBucket, REPORT_HEADER_BYTES};
    use std::time::Duration;
    let mut me = node(2);
    // This is learned from a real keepalive callback, not a topology oracle.
    let now = 39 * SECOND_NS;
    let payload = switch_program_sdk::__export::postcard::to_allocvec(&Keepalive {
        switch: LOGGER,
        port: 0,
        seq: 1,
        sent_ns: now - 500_000,
    })
    .unwrap();
    me.on_punt(PuntEvent {
        now_ns: now,
        arrived_ns: now,
        switch_id: 2,
        ingress_port: 2,
        reason: PuntReason::Custom(1),
        ip_src: 0,
        ip_dst: 0,
        ip_proto: 0,
        ip_ttl: 1,
        packet_size: 64,
        seq: 0,
        harness_egress: None,
        payload,
    });
    let row = Record::Run3(run3::Report {
        switch: 2,
        tick: 390,
        offset_ns: 0,
        rows: run3::Rows::Destinations(vec![(0xabcdef12, 50000, 70000000); 40]),
    });
    let mut out = vec![];
    me.queue_reports(vec![row], now, &mut out);
    fits(&out);
    let copies = packets(&out);
    assert_eq!(copies.iter().map(|p| p.0).collect::<Vec<_>>(), [2, 0, 1, 3]);
    let cost = REPORT_HEADER_BYTES + copies[0].1.len() as u64;
    // The v9 replay lost the last (direct-root) copy after spending tokens on
    // ports0/1. Use the simulator's actual token bucket with only one copy left.
    let mut budget = ExportBucket::new(16000, 8000);
    assert!(budget.take(Duration::ZERO, 8000 - cost));
    let surviving: Vec<_> = copies
        .iter()
        .filter(|(_, p)| budget.take(Duration::ZERO, REPORT_HEADER_BYTES + p.len() as u64))
        .map(|p| p.0)
        .collect();
    assert_eq!(surviving, [2]);
    // A root-origin incoming report still excludes the ingress port and all
    // host ports. Root ordering never removes the alternate flood paths.
    assert_eq!(
        packets(&recv(&mut me, now + 1, data(8, 1), 2))
            .iter()
            .map(|p| p.0)
            .collect::<Vec<_>>(),
        [0, 1, 3]
    );
}

#[test]
fn direct_port_zero_and_host_lookalike_preserve_full_fanout() {
    let mut me = node(2);
    me.heard.insert(0, (LOGGER, SECOND_NS));
    me.heard.insert(100, (LOGGER, SECOND_NS));
    let out = recv(&mut me, SECOND_NS, data(8, 1), 3);
    assert_eq!(
        packets(&out).iter().map(|p| p.0).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    me.heard.remove(&0);
    let out = recv(&mut me, SECOND_NS + 1, data(8, 2), 3);
    assert_eq!(
        packets(&out).iter().map(|p| p.0).collect::<Vec<_>>(),
        [0, 1, 2]
    );
}

#[test]
fn local_queue_paces_one_bundle_per_callback_and_retains_remaining_records() {
    let mut me = node(3);
    let rows: Vec<_> = (0..100)
        .map(|n| {
            Record::Run3(run3::Report {
                switch: 3,
                tick: 20,
                offset_ns: 0,
                rows: run3::Rows::Pairs(vec![(n, n + 1, 1); 20]),
            })
        })
        .collect();
    let mut first = vec![];
    me.queue_reports(rows, 2_300_000_000, &mut first);
    fits(&first);
    assert_eq!(
        packets(&first).iter().map(|p| p.0).collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
    assert!(!me.pending_reports.is_empty());
    let mut previous = me.pending_reports.len();
    let mut seq = me.seq;
    for tick in 24..200 {
        let mut out = vec![];
        me.queue_reports(vec![], u64::from(tick as u16) * TICK_NS, &mut out);
        fits(&out);
        assert!(packets(&out).len() <= 4);
        assert!(me.seq <= seq + 1);
        assert!(me.pending_reports.len() <= previous);
        previous = me.pending_reports.len();
        seq = me.seq;
        if previous == 0 {
            break;
        }
    }
    assert!(me.pending_reports.is_empty());
}

#[test]
fn asymmetric_starvation_keeps_alternate_report_path_and_root_deduplicates() {
    // Actual-world regression: S6->S7 reports can wait >4 seconds behind
    // customer traffic while S7->S6 control arrives within milliseconds.
    // Deliver reverse control normally, but hold all direct S6->S7 reports.
    let mut six = node(6);
    let mut eleven = node(11);
    let mut root = node(LOGGER);
    let reverse = data(LOGGER, 1);
    assert_eq!(
        packets(&recv(&mut six, 39 * SECOND_NS, reverse, 2)).len(),
        3
    );
    let final_row = data(1, 200);
    let sent = recv(&mut six, 39 * SECOND_NS + 100_000_000, final_row.clone(), 0);
    fits(&sent);
    assert_eq!(
        packets(&sent).iter().map(|p| p.0).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    // Port2's direct copy is queued past the end. Port3 carries the same
    // envelope to S11, whose healthy alternate route reaches the collector.
    let alternate = packets(&sent).into_iter().find(|p| p.0 == 3).unwrap().1;
    let relayed = recv(&mut eleven, 39 * SECOND_NS + 110_000_000, alternate, 0);
    let delivered = recv(
        &mut root,
        39 * SECOND_NS + 120_000_000,
        packets(&relayed)[0].1.clone(),
        1,
    );
    assert!(
        delivered
            .iter()
            .any(|a| matches!(a, Action::LogWrite { .. }))
    );
    assert!(packets(&delivered).is_empty());
    // A later duplicate from another healthy flooded path writes nothing.
    assert!(recv(&mut root, 39 * SECOND_NS + 130_000_000, final_row, 2).is_empty());
}

#[test]
fn floods_exclude_host_and_ingress_ports_and_preserve_unsent_backlog_at_cap() {
    let mut me = node(3);
    assert_eq!(
        packets(&recv(&mut me, SECOND_NS, data(8, 1), 0))
            .iter()
            .map(|p| p.0)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    let row = Record::Run3(run3::Report {
        switch: 3,
        tick: 390,
        offset_ns: 0,
        rows: run3::Rows::Pairs(vec![(1, 2, 1); 40]),
    });
    let mut out = vec![actions::log_write(vec![0; 3900])];
    let old_seq = me.seq;
    me.queue_reports(vec![row], 39 * SECOND_NS, &mut out);
    fits(&out);
    assert!(packets(&out).is_empty());
    assert_eq!(me.seq, old_seq);
    assert_eq!(me.pending_reports.len(), 1);
    let mut next = vec![];
    me.queue_reports(vec![], 39 * SECOND_NS + TICK_NS, &mut next);
    fits(&next);
    assert_eq!(packets(&next).len(), 4);
    assert!(me.pending_reports.is_empty());
}

#[test]
fn empty_sender_queue_is_not_evidence_of_final_report_delivery() {
    use competitive_net_sim::observe::{ExportBucket, REPORT_HEADER_BYTES};
    use std::time::Duration;
    let mut sender = node(2);
    sender.heard.insert(2, (LOGGER, 39 * SECOND_NS));
    let mut out = vec![];
    sender.queue_reports(
        vec![Record::Run3(run3::Report {
            switch: 2,
            tick: 390,
            offset_ns: 0,
            rows: run3::Rows::Destinations(vec![(0xabcdef12, 50000, 70000000)]),
        })],
        39 * SECOND_NS,
        &mut out,
    );
    fits(&out);
    let copies = packets(&out);
    assert!(!copies.is_empty());
    let mut budget = ExportBucket::new(16000, 8000);
    assert!(budget.take(Duration::ZERO, 8000));
    let delivered: Vec<_> = copies
        .into_iter()
        .filter(|(_, p)| budget.take(Duration::ZERO, REPORT_HEADER_BYTES + p.len() as u64))
        .collect();
    assert!(delivered.is_empty());
    // Characterizes the current no-ACK transport. Do not use this queue state
    // as an end-to-end success assertion: all copies were rejected downstream.
    assert!(sender.pending_reports.is_empty());
    let mut collector = node(LOGGER);
    let received: Vec<_> = delivered
        .into_iter()
        .flat_map(|(_, p)| recv(&mut collector, 39 * SECOND_NS, p, 0))
        .collect();
    assert!(
        !received
            .iter()
            .any(|a| matches!(a, Action::LogWrite { .. }))
    );
}

#[test]
fn blocked_summary_write_retries_without_phantom_ip_ids_or_duplicate_destinations() {
    let mut collector = node(LOGGER);
    let record = Record::Run3(run3::Report {
        switch: 2,
        tick: 320,
        offset_ns: 0,
        rows: run3::Rows::Destinations(vec![(0xfedcba98, 17, 2176), (0xabcdef01, 3, 384)]),
    });
    let envelope = |seq: u32| {
        let mut bytes = 2u32.to_le_bytes().to_vec();
        bytes.extend(seq.to_le_bytes());
        bytes.extend(record.encode());
        bytes
    };
    assert!(recv(&mut collector, 38 * SECOND_NS, envelope(1), 0).is_empty());
    let event = |tick: u16| TimerEvent {
        now_ns: u64::from(tick) * TICK_NS,
        counters: vec![],
        port_drops: vec![],
    };
    collector.logged = LOG_LIMIT_BYTES;
    let blocked = collector.on_timer(event(385));
    fits(&blocked);
    assert!(!blocked.iter().any(|a| matches!(a, Action::LogWrite { .. })));
    assert!(
        !collector
            .run3
            .as_ref()
            .unwrap()
            .summaries
            .pending
            .is_empty()
    );
    assert_eq!(collector.run3.as_ref().unwrap().summaries.written, 0);
    // Restore capacity only to test transactional write behavior: actual log
    // capacity never resets. Pending summary must retain original identities.
    collector.logged = 0;
    let out = collector.on_timer(event(386));
    fits(&out);
    let bytes: Vec<_> = out
        .into_iter()
        .flat_map(|a| {
            if let Action::LogWrite { bytes } = a {
                bytes
            } else {
                vec![]
            }
        })
        .collect();
    let (decoded, consumed) = Record::decode_with_consumed(&bytes);
    assert_eq!(consumed, bytes.len());
    let mut dest: Vec<_> = decoded
        .into_iter()
        .filter_map(|r| {
            if let Record::Run3(run3::Report {
                switch: 2,
                tick: 320,
                rows: run3::Rows::Destinations(v),
                ..
            }) = r
            {
                Some(v)
            } else {
                None
            }
        })
        .flatten()
        .collect();
    dest.sort_unstable();
    assert_eq!(dest, vec![(0xabcdef01, 3, 384), (0xfedcba98, 17, 2176)]);
    assert!(
        collector
            .run3
            .as_ref()
            .unwrap()
            .summaries
            .pending
            .is_empty()
    );
    assert!(
        recv(&mut collector, 39 * SECOND_NS, envelope(2), 0).is_empty(),
        "postfreeze retry must not append an unfrozen duplicate"
    );
}
