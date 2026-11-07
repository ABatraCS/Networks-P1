//! Controller resource and coverage checks independent of the pipeline tests.
//! Deliberately mix discovery control, local writes, flooded report batches and
//! final LATENCY in actual OurLogger callbacks rather than isolated serializers.
use super::*;
use run3_discovery::{DEFAULT_BUCKETS, Layout};

fn logger(id: u32) -> OurLogger {
    let ports: Vec<_> = (0..4).chain(100..116).collect();
    let mut logger = OurLogger::new(id, ports, &[]).0;
    logger.capacity_kbps = vec![10000; 20];
    logger
}
fn event(tick: u16, values: Option<Vec<u64>>) -> TimerEvent {
    TimerEvent {
        now_ns: u64::from(tick) * TICK_NS,
        counters: values
            .into_iter()
            .map(|values| CounterSnapshot {
                id: wire::CounterArrayIdW(7),
                values,
            })
            .collect(),
        port_drops: (0..4)
            .chain(100..116)
            .map(|port| PortDrops {
                port,
                dropped: 127,
                policy: 1,
                queues: vec![126, 1],
            })
            .collect(),
    }
}
fn records(out: &[Action]) -> Vec<Record> {
    records_stateful(out, &mut crate::written::Written::default())
}
fn records_stateful(out: &[Action], written: &mut crate::written::Written) -> Vec<Record> {
    let mut result = vec![];
    for action in out {
        match action {
            Action::LogWrite { bytes } => {
                let mut reader = crate::Reader { b: bytes, at: 0 };
                let mut used = 0;
                while let Some(record) = reader.record(written) {
                    used = reader.at; written.wrote(&record); result.push(record);
                }
                assert_eq!(used, bytes.len());
            }
            Action::InjectPacket { port, payload, .. } if port.0 == 0 => result.extend(Record::decode(&payload[8..])),
            _ => {}
        }
    }
    result
}
fn controls(out: &[Action]) -> Vec<u8> {
    switch_program_sdk::__export::postcard::to_allocvec(
        &out.iter()
            .filter(|a| {
                matches!(
                    a,
                    Action::InstallTableEntry { .. } | Action::DeleteTableEntry { .. }
                )
            })
            .cloned()
            .collect::<Vec<_>>(),
    )
    .unwrap()
}
fn fit(out: &[Action], tick: u16, id: u32) {
    let bytes = switch_program_sdk::__export::postcard::to_allocvec(out)
        .unwrap()
        .len();
    assert!(bytes <= 4096, "S{id} tick{tick}: output{bytes} B");
}
fn snapshot(logger: &OurLogger, tick: u16, fresh: bool) -> Vec<u64> {
    let layout = Layout::new(DEFAULT_BUCKETS);
    let mut v = vec![0; layout.counter_len()];
    let generation = logger.run3.as_ref().unwrap().learner.generation();
    if fresh {
        v[0] = u64::from(generation) << 3;
        for b in 0..DEFAULT_BUCKETS {
            let base = layout.counter_base(b);
            v[base] = (u64::from(generation) << 3) | 4;
            for w in 0..4 {
                let n = u32::from(tick) * 32 + (b * 4 + w) as u32;
                let src = 0xe0000000 + n * 256;
                let dst = 0xf0000000 + n * 256 + (b as u32 ^ 2);
                v[base + 1 + 2 * w] = (u64::from(src) << 32) | u64::from(dst);
                v[base + 2 + 2 * w] = ((n as u64 % 16 + 1) << 2) | 2;
            }
        }
    }
    let packets = u64::from(tick) * 100;
    for i in (layout.untracked()..layout.basic()).step_by(2) {
        v[i] = packets;
        v[i + 1] = packets * 1400;
    }
    for i in 0..16 {
        v[layout.basic() + i * 4..layout.basic() + i * 4 + 4].copy_from_slice(&[
            packets,
            packets * 1400,
            packets,
            packets * 1400,
        ]);
        v[layout.classes() + i * 2] = packets;
    }
    v
}

#[test]
fn actual_timer_combines_discovery_reports_control_and_latency_under_output_limit() {
    for id in [LOGGER, 3, run3::CAMERA_SWITCH] {
        let mut logger = logger(id);
        let mut maxima = 0;
        let mut final_sent = std::collections::BTreeSet::new();
        let mut end_sent = false;
        for tick in 0..=399 {
            for port in 0..4 {
                logger
                    .heard
                    .insert(port, (20 + u32::from(port), u64::from(tick) * TICK_NS));
            }
            if tick % 10 == 0 {
                for port in 0..4 {
                    logger
                        .delays
                        .insert(port, vec![25, 30, 35, 50, 75, 100, 125, 150]);
                }
            }
            if tick == 129 {
                let r = Record::Run3(run3::Report {
                    switch: LOGGER as u8,
                    tick,
                    offset_ns: 0,
                    rows: run3::Rows::CameraSelection(
                        (0..8).map(|i| (0xe0000000 + i * 256, 1000)).collect(),
                    ),
                });
                if id == LOGGER {
                    let pins = Record::Run3(run3::Report {
                        switch: run3::CAMERA_SWITCH as u8,
                        tick,
                        offset_ns: 0,
                        rows: run3::Rows::CameraPins(vec![
                            (101, Some(0xe0000000)),
                            (102, Some(0xe0000100)),
                        ]),
                    });
                    run3::receive(&mut logger, run3::CAMERA_SWITCH, &pins);
                    let candidates = Record::Run3(run3::Report {
                        switch: 3,
                        tick,
                        offset_ns: 0,
                        rows: run3::Rows::CameraCandidates(
                            (0..20).map(|i| (0xe0000000 + i * 256, 1000)).collect(),
                        ),
                    });
                    run3::receive(&mut logger, 3, &candidates);
                } else {
                    run3::receive(&mut logger, LOGGER, &r);
                }
            }
            let values = snapshot(&logger, tick, true);
            let out = logger.on_timer(event(tick, Some(values)));
            fit(&out, tick, id);
            if id != LOGGER {
                let sends = out
                    .iter()
                    .filter(|a| matches!(a, Action::InjectPacket { .. }))
                    .count();
                assert!(
                    sends <= 4,
                    "at most one four-port bundle per timer callback"
                );
                for a in &out {
                    if let Action::InjectPacket { payload, .. } = a {
                        for r in Record::decode(&payload[8..]) {
                            match r {
                                Record::Run3(run3::Report {
                                    tick: 390,
                                    rows: run3::Rows::Destinations(rows),
                                    ..
                                }) => {
                                    final_sent.extend(rows.into_iter().map(|(ip, _, _)| ip));
                                }
                                Record::Fine(crate::fine_series::Report::End { .. }) => {
                                    end_sent = true
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            maxima = maxima.max(
                switch_program_sdk::__export::postcard::to_allocvec(&out)
                    .unwrap()
                    .len(),
            );
        }
        println!("actual mixed timer S{id} largest output{maxima} B");
        assert!(
            logger.held_latency.is_empty(),
            "LATENCY final drain unfinished"
        );
        if id != LOGGER {
            assert_eq!(
                final_sent,
                logger
                    .run3
                    .as_ref()
                    .unwrap()
                    .learner
                    .ips
                    .keys()
                    .copied()
                    .collect(),
                "every learned destination final snapshot must be sent once"
            );
            assert!(end_sent, "required history End must be sent before cutoff");
            assert!(
                logger.pending_reports.is_empty(),
                "normal report final drain unfinished"
            );
        } else {
            assert!(
                logger.pending_reports.is_empty(),
                "collector report drain unfinished"
            );
        }
    }
}

#[test]
fn repeated_timer_timestamp_retries_control_without_double_reporting() {
    let mut logger = logger(3);
    let values = snapshot(&logger, 1, true);
    let e = event(1, Some(values));
    let first = logger.on_timer(e.clone());
    let retry = logger.on_timer(e);
    assert!(
        controls(&first) == controls(&retry),
        "same timestamp must retry identity and generation controls ({} B first,{} B retry)",
        controls(&first).len(),
        controls(&retry).len()
    );
    assert!(records(&retry).is_empty());
    let older = logger.on_timer(event(0, None));
    assert_eq!(controls(&older), vec![0]);
}

#[test]
fn zero_and_missing_snapshots_have_distinct_coverage_and_end_is_explicit() {
    let mut logger = logger(LOGGER);
    let mut all = vec![];
    let mut reader = crate::written::Written::default();
    for tick in 0..=399 {
        let values = if tick == 200 {
            None
        } else {
            Some(vec![0; Layout::new(DEFAULT_BUCKETS).counter_len()])
        };
        let out = logger.on_timer(event(tick, values));
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:40,rows:run3::Rows::Basic(v),..})if v.len()==16&&v.iter().all(|(_,c)|*c==[0;4]))));
    assert!(
        !all.iter().any(|r| matches!(
            r,
            Record::Run3(run3::Report {
                tick: 200,
                rows: run3::Rows::Basic(_),
                ..
            })
        )),
        "missing snapshot must not become covered zero"
    );
    assert!(
        all.iter().any(
            |r| matches!(r,Record::Run3(run3::Report{rows:run3::Rows::Status(v),..})if v[8]&2!=0)
        ),
        "malformed/missing coverage must be surfaced"
    );
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:390,rows:run3::Rows::ArrivalInterfaces(v),..})if v.len()==20&&v.iter().all(|(_,c)|*c==[0;4]))));
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{cutoff:390,flags,..})if flags&fine_series::INCOMPLETE!=0)));
}

#[test]
fn last_second_twelve_source_selection_reports_truncated_retrospective_backlog() {
    let mut logger = logger(LOGGER);
    let layout = Layout::new(DEFAULT_BUCKETS);
    let mut all = Vec::new();
    let mut reader = crate::written::Written::default();
    let mut udp = 0;
    for tick in 0..=399 {
        if (361..=370).contains(&tick) || (381..=390).contains(&tick) {
            udp += 3;
        }
        let mut values = vec![0; layout.counter_len()];
        for host in 0..16 {
            values[layout.classes() + host * 2 + 1] = udp;
        }
        let out = logger.on_timer(event(tick, Some(values)));
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(
        all.iter()
            .any(|r| matches!(r, Record::Fine(fine_series::Report::Fortnite { .. }))),
        "late selected history must begin draining"
    );
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{selected:12,rejected:4,cutoff:390,flags,..})if flags&fine_series::TRUNCATED!=0)),"undrained late retrospective history must be explicit");
}

#[test]
fn newer_callback_within_one_bin_learns_but_does_not_duplicate_measurement_rows() {
    let mut logger = logger(3);
    let first_values = snapshot(&logger, 1, true);
    let first_event = event(1, Some(first_values));
    logger.on_timer(first_event.clone());
    let before = logger.run3.as_ref().unwrap().learner.pairs.len();
    let mut newer = event(1, Some(snapshot(&logger, 2, true)));
    newer.now_ns += 17;
    let out = logger.on_timer(newer.clone());
    fit(&out, 1, 3);
    assert!(
        logger.run3.as_ref().unwrap().learner.pairs.len() > before,
        "newer same-bin snapshot still learns appended records"
    );
    assert!(records(&out).is_empty());
    let retry = logger.on_timer(newer);
    assert!(controls(&out) == controls(&retry));
    assert_eq!(controls(&logger.on_timer(first_event)), vec![0]);
}

#[test]
fn malformed_full_length_snapshot_cannot_install_identity_or_advance_generation() {
    let mut logger = logger(3);
    let mut values = snapshot(&logger, 1, true);
    values[3] = 0; // source attachment zero is invalid
    let out = logger.on_timer(event(1, Some(values)));
    fit(&out, 1, 3);
    assert_eq!(controls(&out), vec![0]);
    assert_eq!(logger.run3.as_ref().unwrap().learner.generation(), 1);
    assert!(logger.run3.as_ref().unwrap().learner.ips.is_empty());
}

#[test]
fn late_first_callback_still_names_logger_and_writes_customer_dictionary() {
    let mut logger = logger(LOGGER);
    let layout = Layout::new(DEFAULT_BUCKETS);
    let first = logger.on_timer(event(4, Some(vec![0; layout.counter_len()])));
    assert!(first.iter().any(|a| matches!(a, Action::NameLoggingSwitch)));
    let second = logger.on_timer(event(5, Some(vec![0; layout.counter_len()])));
    assert!(
        records(&second)
            .iter()
            .any(|r| matches!(r, Record::Customers(_)))
    );
}

#[test]
fn missed_final_boundary_exports_actual_late_cutoff_and_drains_when_finish_tick_is_skipped() {
    let mut logger = logger(LOGGER);
    let layout = Layout::new(DEFAULT_BUCKETS);
    let mut all = Vec::new();
    let mut reader = crate::written::Written::default();
    for tick in [0, 1, 389, 391, 392, 393, 394, 395, 396, 398, 399] {
        let mut values = snapshot(&logger, tick, true);
        values[layout.repeats()] = u64::from(tick);
        let mut e = event(tick, Some(values));
        e.now_ns += 23;
        let out = logger.on_timer(e);
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:391,offset_ns:23,rows:run3::Rows::ArrivalInterfaces(v),..})if v.len()==20)));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:391,offset_ns:23,rows:run3::Rows::Destinations(v),..})if !v.is_empty())));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:391,offset_ns:23,rows:run3::Rows::Basic(v),..})if v.len()==16)));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:391,offset_ns:23,rows:run3::Rows::Repeats(v),..})if v.len()==16&&v[0].1[0]==391)),"final repeat snapshot must not require exact second boundary");
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{cutoff:391,flags,..})if flags&fine_series::INCOMPLETE!=0)));
    assert!(
        !all.iter()
            .any(|r| matches!(r, Record::Run3(run3::Report { tick: 390, .. }))),
        "late counters must not be falsely labeled t39.0"
    );
}

#[test]
fn invalid_final_snapshot_does_not_prevent_next_valid_final_poll() {
    let mut logger = logger(LOGGER);
    let mut all = Vec::new();
    let mut reader = crate::written::Written::default();
    for tick in [0, 389] {
        let values = snapshot(&logger, tick, true);
        let out = logger.on_timer(event(tick, Some(values)));
        all.extend(records_stateful(&out, &mut reader));
    }
    let before = logger.run3.as_ref().unwrap().learner.generation();
    let identities = logger.run3.as_ref().unwrap().learner.ips.len();
    let mut bad = snapshot(&logger, 390, true);
    bad[1] = 7;
    let out = logger.on_timer(event(390, Some(bad)));
    fit(&out, 390, LOGGER);
    all.extend(records_stateful(&out, &mut reader));
    assert_eq!(logger.run3.as_ref().unwrap().learner.generation(), before);
    assert_eq!(logger.run3.as_ref().unwrap().learner.ips.len(), identities);
    for tick in 391..=399 {
        let values = snapshot(&logger, tick, true);
        let out = logger.on_timer(event(tick, Some(values)));
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(
        !all.iter().any(|r| matches!(
            r,
            Record::Run3(run3::Report {
                tick: 390,
                rows: run3::Rows::ArrivalInterfaces(_),
                ..
            })
        )),
        "malformed snapshot cannot commit final coverage"
    );
    assert!(
        all.iter().any(|r| matches!(
            r,
            Record::Run3(run3::Report {
                tick: 391,
                rows: run3::Rows::ArrivalInterfaces(_),
                ..
            })
        )),
        "next valid callback must complete final snapshot"
    );
}

#[test]
fn interface_wire_tags_preserve_old_ttl_semantics() {
    for (rows, tag) in [
        (run3::Rows::Interfaces(vec![(0, [1, 2, 3, 4])]), 3),
        (run3::Rows::ArrivalInterfaces(vec![(0, [1, 2, 3, 4])]), 13),
    ] {
        let record = Record::Run3(run3::Report {
            switch: 7,
            tick: 390,
            offset_ns: 0,
            rows,
        });
        let bytes = record.encode();
        assert_eq!(bytes[1], tag);
        assert_eq!(Record::decode(&bytes), vec![record]);
    }
}
