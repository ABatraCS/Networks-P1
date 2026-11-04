//! Transport tests use the real send schedule (unlike sampling-only helpers).
use super::*;

fn record(switch: u8, sec: u16) -> Record {
    Record::Drops { switch, sec, ports: vec![Dropped { port: 1, customer: 42, report: 0 }] }
}
fn decoded(actions: &[Action]) -> Vec<Record> {
    actions.iter().flat_map(|a| match a {
        Action::InjectPacket { port, payload, .. } if port.0 == 0 => Record::decode(&payload[8..]),
        _ => vec![],
    }).collect()
}
fn fits(actions: &[Action]) {
    assert!(switch_program_sdk::__export::postcard::to_allocvec(actions).unwrap().len() <= 4096);
}

#[test]
fn two_seconds_share_one_packet_without_changing_record_times() {
    let mut me = OurLogger::new(3, vec![0, 1], &[]).0;
    let mut sent = vec![];
    for tick in 0..=43 {
        let made = if tick > 0 && tick % 10 == 0 { vec![record(3, (tick / 10 - 1) as u16)] } else { vec![] };
        let mut out = vec![];
        me.queue_reports(made, tick * TICK_NS, &mut out);
        if !out.is_empty() { sent.push((tick, decoded(&out))); }
    }
    assert_eq!(sent, vec![(23, vec![record(3, 0), record(3, 1)]), (43, vec![record(3, 2), record(3, 3)])]);
}

#[test]
fn delayed_callback_crossing_a_slot_sends_once_and_keeps_absolute_phase() {
    let mut me = OurLogger::new(3, vec![0], &[]).0;
    let mut out = vec![];
    me.queue_reports(vec![record(3, 0)], 250_000_000, &mut out);
    assert!(out.is_empty());
    me.queue_reports(vec![], 475_000_000, &mut out);
    assert_eq!(decoded(&out), vec![record(3, 0)]);
    assert_eq!(me.next_report_ns, 2_300_000_000);
    out.clear();
    me.queue_reports(vec![record(3, 1)], 6_750_000_000, &mut out);
    assert_eq!(decoded(&out), vec![record(3, 1)]);
    assert_eq!(me.next_report_ns, 8_300_000_000);
}

#[test]
fn final_records_for_every_offset_drain_before_collector_finishes() {
    for id in 0..40 {
        if id == LOGGER { continue; }
        let mut me = OurLogger::new(id, vec![0, 1, 2, 3], &[]).0;
        let mut received = vec![];
        for tick in 0..398 {
            let made = if tick > 0 && tick <= 390 && tick % 10 == 0 {
                vec![record(id as u8, (tick / 10 - 1) as u16)]
            } else { vec![] };
            let mut out = vec![];
            me.queue_reports(made, tick * TICK_NS, &mut out);
            out.push(actions::schedule_timer(TICK_NS));
            fits(&out);
            received.extend(decoded(&out));
        }
        assert_eq!(received, (0..39).map(|sec| record(id as u8, sec)).collect::<Vec<_>>(), "switch {id}");
        assert!(me.pending_reports.is_empty());
        // Late events after the final drain do not wait for another 2 s slot.
        let mut out = vec![];
        me.queue_reports(vec![record(id as u8, 39)], 39_800_000_000, &mut out);
        assert_eq!(decoded(&out), vec![record(id as u8, 39)]);
    }
}

#[test]
fn large_final_batch_spills_with_no_record_loss_or_sequence_gaps() {
    let mut me = OurLogger::new(3, vec![0, 1, 2, 3], &[]).0;
    let rows: Vec<_> = (0..300).map(|i| (i, i + 1)).collect();
    let expected: Vec<_> = rows.chunks(MAX_PAIRS).map(|pairs| Record::Pairs { switch: 3, sec: 38, pairs: pairs.to_vec() }).collect();
    let mut received = vec![];
    for tick in 390..398 {
        let mut out = vec![];
        me.queue_reports(if tick == 390 { expected.clone() } else { vec![] }, tick * TICK_NS, &mut out);
        out.push(actions::schedule_timer(TICK_NS));
        fits(&out);
        received.extend(decoded(&out));
        if tick == 390 { assert_eq!(me.seq, 1); assert!(!me.pending_reports.is_empty()); }
    }
    assert_eq!(received, expected);
    assert_eq!(me.seq, 3);
    assert!(me.pending_reports.is_empty());
}

#[test]
fn logger_writes_its_own_records_without_waiting() {
    let mut me = OurLogger::new(LOGGER, vec![0], &[]).0;
    let r = record(LOGGER as u8, 0);
    let mut out = vec![];
    me.queue_reports(vec![r.clone()], SECOND_NS, &mut out);
    assert!(out.iter().any(|a| matches!(a, Action::LogWrite { bytes } if Record::decode(bytes) == vec![r.clone()])));
    assert!(me.pending_reports.is_empty());
}

#[test]
fn missed_final_slot_still_flushes_at_the_next_callback() {
    let mut me = OurLogger::new(19, vec![0, 1, 2, 3], &[]).0;
    let mut out = vec![];
    me.queue_reports(vec![record(19, 38)], 39_650_000_000, &mut out);
    assert_eq!(decoded(&out), vec![record(19, 38)]);
    assert!(me.pending_reports.is_empty());
}

#[test]
fn other_timer_actions_leave_reports_queued_without_consuming_sequence_numbers() {
    let mut me = OurLogger::new(3, vec![0, 1, 2, 3], &[]).0;
    let mut out = vec![Action::LogWrite { bytes: vec![0; 4000] }];
    me.queue_reports(vec![record(3, 0)], 2_300_000_000, &mut out);
    fits(&out);
    assert_eq!(me.seq, 0);
    assert_eq!(me.pending_reports.len(), 1);
    out.clear();
    me.queue_reports(vec![], 2_400_000_000, &mut out);
    assert_eq!(decoded(&out), vec![record(3, 0)]);
    assert_eq!(me.seq, 1);
}
