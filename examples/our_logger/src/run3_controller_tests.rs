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
                    used = reader.at;
                    written.wrote(&record);
                    result.push(record);
                }
                assert_eq!(used, bytes.len());
            }
            Action::InjectPacket { port, payload, .. } if port.0 == 0 => {
                result.extend(Record::decode(&payload[8..]))
            }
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
                                    tick: 320,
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
                "every learned destination periodic snapshot must be sent at its actual320 cutoff"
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
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:360,rows:run3::Rows::ArrivalInterfaces(v),..})if v.len()==20&&v.iter().all(|(_,c)|*c==[0;4]))));
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{cutoff:390,flags,..})if flags&fine_series::INCOMPLETE!=0)));
}

#[test]
fn late_twelve_source_selection_delivers_bounded_twenty_second_samples() {
    for missing in [None, Some(250)] {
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
            let out = logger.on_timer(event(
                tick,
                if missing == Some(tick) {
                    None
                } else {
                    Some(values)
                },
            ));
            fit(&out, tick, LOGGER);
            all.extend(records_stateful(&out, &mut reader));
        }
        assert!(
            all.iter()
                .any(|r| matches!(r, Record::Fine(fine_series::Report::Fortnite { .. }))),
            "late selected history must begin draining"
        );
        let mut samples =
            std::collections::BTreeMap::<u16, std::collections::BTreeMap<u16, Option<u8>>>::new();
        for r in &all {
            if let Record::Fine(fine_series::Report::Fortnite {
                id, start, bins, ..
            }) = r
            {
                for (i, bin) in bins.iter().enumerate() {
                    assert!(
                        samples
                            .entry(*id)
                            .or_default()
                            .insert(*start + i as u16, *bin)
                            .is_none(),
                        "history bins must not overlap"
                    );
                }
            }
        }
        assert_eq!(samples.len(), 12);
        for bins in samples.values() {
            assert_eq!(bins.len(), 200);
            assert_eq!(
                (*bins.keys().next().unwrap(), *bins.keys().last().unwrap()),
                (190, 389)
            );
            assert_eq!(
                bins.values().filter(|b| b.is_none()).count(),
                if missing.is_some() { 2 } else { 0 },
                "missing snapshot and following unknown baseline must stay missing"
            );
        }
        assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{selected:12,rejected:4,cutoff:390,flags,..})if flags&fine_series::TRUNCATED==0)),"complete bounded samples should not be marked truncated");
        if missing.is_some() {
            assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{flags,..})if flags&fine_series::INCOMPLETE!=0)));
        }
    }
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
fn delayed_freeze_preserves_periodic_cutoffs_and_late_history_finish() {
    let mut logger = logger(LOGGER);
    let layout = Layout::new(DEFAULT_BUCKETS);
    let mut all = Vec::new();
    let mut reader = crate::written::Written::default();
    for tick in [0, 1, 320, 360, 389, 391, 392, 393, 394, 395, 396, 398, 399] {
        let mut values = snapshot(&logger, tick, true);
        values[layout.repeats()] = u64::from(tick);
        let mut e = event(tick, Some(values));
        e.now_ns += 23;
        let out = logger.on_timer(e);
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:360,offset_ns:23,rows:run3::Rows::ArrivalInterfaces(v),..})if v.len()==20)));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:320,offset_ns:23,rows:run3::Rows::Destinations(v),..})if !v.is_empty())));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:360,offset_ns:23,rows:run3::Rows::Basic(v),..})if v.len()==16)));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:391,offset_ns:23,rows:run3::Rows::Repeats(v),..})if v.len()==16&&v[0].1[0]==391)),"final repeat snapshot must not require exact second boundary");
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{cutoff:391,flags,..})if flags&fine_series::INCOMPLETE!=0)));
    assert!(
        !all.iter()
            .any(|r| matches!(r, Record::Run3(run3::Report { tick: 390, .. }))),
        "late counters must not be falsely labeled t39.0"
    );
}

#[test]
fn invalid_postfreeze_snapshot_cannot_rewrite_summary_or_block_history_finish() {
    let mut logger = logger(LOGGER);
    let mut all = Vec::new();
    let mut reader = crate::written::Written::default();
    for tick in [0, 320, 360, 389] {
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
                tick: 360,
                rows: run3::Rows::ArrivalInterfaces(_),
                ..
            })
        )),
        "pre-freeze periodic snapshot remains the summary cutoff"
    );
    assert!(
        !all.iter().any(|r| matches!(
            r,
            Record::Run3(run3::Report {
                tick: 391,
                rows: run3::Rows::ArrivalInterfaces(_),
                ..
            })
        )),
        "post-freeze recovery must not relabel old summary values"
    );
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{cutoff:391,flags,..}) if flags&fine_series::INCOMPLETE!=0)),"history recovery carries actual late cutoff and missing coverage");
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

fn deliver_summary(
    logger: &mut OurLogger,
    at_ns: u64,
    sequence: u32,
    report: run3::Report,
) -> Vec<Action> {
    let mut payload = u32::from(report.switch).to_le_bytes().to_vec();
    payload.extend(sequence.to_le_bytes());
    payload.extend(Record::Run3(report).encode());
    logger.on_punt(PuntEvent {
        now_ns: at_ns,
        arrived_ns: at_ns,
        switch_id: logger.me,
        ingress_port: 0,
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
fn summary_report(tick: u16, rows: run3::Rows) -> run3::Report {
    run3::Report {
        switch: 2,
        tick,
        offset_ns: 17,
        rows,
    }
}

#[test]
fn received_summary_repairs_lost_change_retains_partial_cutoffs_and_rejects_reordering() {
    let mut logger = logger(LOGGER);
    let initial = summary_report(
        80,
        run3::Rows::Destinations(vec![(1, 10, 100), (2, 0, 0), (3, 7, 70)]),
    );
    assert!(deliver_summary(&mut logger, 9 * SECOND_NS, 1, initial).is_empty());
    // Changed tick160 is lost. A constant-value refresh at240 repairs only IP1;
    // another chunk containing IP3 is lost and must retain its older cutoff.
    deliver_summary(
        &mut logger,
        25 * SECOND_NS,
        2,
        summary_report(240, run3::Rows::Destinations(vec![(1, 20, 200)])),
    );
    deliver_summary(
        &mut logger,
        26 * SECOND_NS,
        3,
        summary_report(160, run3::Rows::Destinations(vec![(1, 999, 999)])),
    );
    deliver_summary(
        &mut logger,
        27 * SECOND_NS,
        4,
        summary_report(240, run3::Rows::Destinations(vec![(1, 888, 888)])),
    );
    // Interface/ACK refreshes have the same exact replacement semantics.
    deliver_summary(
        &mut logger,
        28 * SECOND_NS,
        5,
        summary_report(
            280,
            run3::Rows::ArrivalInterfaces(vec![(100, [2, 1, 3, 0])]),
        ),
    );
    deliver_summary(
        &mut logger,
        28 * SECOND_NS,
        6,
        summary_report(280, run3::Rows::Acks(vec![(100, [13, 11])])),
    );
    let mut written = crate::written::Written::default();
    let mut all = vec![];
    for tick in 385..=399 {
        let out = logger.on_timer(event(tick, None));
        fit(&out, tick, LOGGER);
        all.extend(records_stateful(&out, &mut written));
    }
    let mut seen = std::collections::BTreeMap::new();
    for r in &all {
        if let Record::Run3(run3::Report {
            switch: 2,
            tick,
            offset_ns,
            rows: run3::Rows::Destinations(v),
        }) = r
        {
            for &(ip, p, b) in v {
                assert!(seen.insert(ip, (*tick, *offset_ns, p, b)).is_none());
            }
        }
    }
    assert_eq!(
        seen,
        std::collections::BTreeMap::from([
            (1, (240, 17, 20, 200)),
            (2, (80, 17, 0, 0)),
            (3, (80, 17, 7, 70))
        ])
    );
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{switch:2,tick:280,rows:run3::Rows::ArrivalInterfaces(v),..}) if v==&vec![(100,[2,1,3,0])])));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{switch:2,tick:280,rows:run3::Rows::Acks(v),..}) if v==&vec![(100,[13,11])])));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:run3::Rows::SummaryEnd([385,total,written,0]),..}) if total==written)));
}

#[test]
fn freeze_boundary_accepts_only_arrivals_before_actual_freeze_callback() {
    for freeze in [385, 387] {
        let mut logger = logger(LOGGER);
        let mut written = crate::written::Written::default();
        let mut all = vec![];
        let boundary = u64::from(freeze) * TICK_NS;
        deliver_summary(
            &mut logger,
            boundary - 1,
            1,
            summary_report(360, run3::Rows::Destinations(vec![(1, 10, 100), (2, 0, 0)])),
        );
        let out = logger.on_timer(event(freeze, None));
        fit(&out, freeze, LOGGER);
        all.extend(records_stateful(&out, &mut written));
        // Same wall-clock time after callback is already outside the frozen view.
        let late = deliver_summary(
            &mut logger,
            boundary,
            2,
            summary_report(
                380,
                run3::Rows::Destinations(vec![(1, 30, 300), (3, 90, 900)]),
            ),
        );
        assert!(late.is_empty());
        for tick in freeze + 1..=399 {
            let out = logger.on_timer(event(tick, None));
            fit(&out, tick, LOGGER);
            all.extend(records_stateful(&out, &mut written));
        }
        let destinations: Vec<_> = all
            .iter()
            .filter_map(|r| {
                if let Record::Run3(run3::Report {
                    switch: 2,
                    tick,
                    rows: run3::Rows::Destinations(v),
                    ..
                }) = r
                {
                    Some((*tick, v.clone()))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(destinations, vec![(360, vec![(1, 10, 100), (2, 0, 0)])]);
        assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:run3::Rows::SummaryEnd([at,total,written,0]),..}) if *at==u64::from(freeze)&&total==written)));
    }
}

#[test]
fn summary_reset_is_explicit_and_never_adds_distinct_counter_lifetimes() {
    let mut logger = logger(LOGGER);
    for (seq, tick, value) in [(1, 80, 100), (2, 160, 7), (3, 240, 12)] {
        deliver_summary(
            &mut logger,
            u64::from(tick + 1) * TICK_NS,
            seq,
            summary_report(tick, run3::Rows::Acks(vec![(101, [value, value + 1])])),
        );
    }
    let out = logger.on_timer(event(385, None));
    let all = records(&out);
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:240,rows:run3::Rows::Acks(v),..})if v==&vec![(101,[12,13])])));
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{tick:160,rows:run3::Rows::CounterResets(v),..})if v==&vec![(15,101,160)])));
}

#[test]
fn frozen_summary_drain_is_bounded_and_end_counts_undrained_pressure() {
    for switches in [2u8, 15] {
        let mut logger = logger(LOGGER);
        for switch in 0..switches {
            for chunk in 0..11 {
                let rows = (chunk * 32..((chunk + 1) * 32).min(350))
                    .map(|id| {
                        (
                            0xe0000000 + u32::from(switch) * 1000 + id,
                            2097151,
                            268435455,
                        )
                    })
                    .collect();
                deliver_summary(
                    &mut logger,
                    38 * SECOND_NS,
                    u32::from(switch) * 20 + chunk + 1,
                    run3::Report {
                        switch,
                        tick: 320,
                        offset_ns: 23,
                        rows: run3::Rows::Destinations(rows),
                    },
                );
            }
        }
        let mut written = crate::written::Written::default();
        let mut end = None;
        let mut saved = 0;
        for tick in 385..=399 {
            let out = logger.on_timer(event(tick, None));
            fit(&out, tick, LOGGER);
            let mut summary_bytes = 0;
            for action in &out {
                if let Action::LogWrite { bytes } = action {
                    let decoded = records_stateful(&[action.clone()], &mut written);
                    if decoded.iter().any(|r| {
                        matches!(
                            r,
                            Record::Run3(run3::Report {
                                rows: run3::Rows::Destinations(_),
                                ..
                            })
                        )
                    }) {
                        summary_bytes += bytes.len();
                    }
                    for r in decoded {
                        match r {
                            Record::Run3(run3::Report {
                                rows: run3::Rows::Destinations(v),
                                ..
                            }) => saved += v.len(),
                            Record::Run3(run3::Report {
                                rows: run3::Rows::SummaryEnd(v),
                                ..
                            }) => end = Some(v),
                            _ => {}
                        }
                    }
                }
            }
            assert!(
                summary_bytes <= 2400,
                "summary drain exceeds per-callback budget: {summary_bytes}"
            );
        }
        let [freeze, total, written, pending] =
            end.expect("summary completion metadata is required under pressure");
        assert_eq!(freeze, 385);
        assert_eq!(total, written + pending);
        assert_eq!(
            total,
            u64::from(switches) * 350,
            "summary metadata counts frozen identities, including unprepared rows"
        );
        assert_eq!(
            pending,
            logger.run3.as_ref().unwrap().summaries.pending_count()
        );
        if switches == 2 {
            assert_eq!(saved, 700);
            assert_eq!(pending, 0);
        } else {
            assert!(saved < 5250);
            assert!(
                pending > 0,
                "oversized frozen cache must expose unfinished rows"
            );
        }
    }
}

#[test]
fn malformed_local_snapshots_at_freeze_cannot_block_received_remote_summary() {
    let mut logger = logger(LOGGER);
    let mut reader = crate::written::Written::default();
    let mut all = vec![];
    for tick in [0, 1, 360] {
        let out = logger.on_timer(event(
            tick,
            Some(vec![0; Layout::new(DEFAULT_BUCKETS).counter_len()]),
        ));
        all.extend(records_stateful(&out, &mut reader));
    }
    deliver_summary(
        &mut logger,
        38 * SECOND_NS,
        100,
        summary_report(320, run3::Rows::Destinations(vec![(0xfedcba98, 12, 1200)])),
    );
    for tick in 385..=399 {
        let mut bad = vec![0; Layout::new(DEFAULT_BUCKETS).counter_len()];
        bad[1] = 7;
        let out = logger.on_timer(event(tick, Some(bad)));
        fit(&out, tick, LOGGER);
        assert_eq!(
            controls(&out),
            vec![0],
            "malformed local snapshot must not install discovery state"
        );
        all.extend(records_stateful(&out, &mut reader));
    }
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{switch:2,tick:320,rows:run3::Rows::Destinations(v),..})if v==&vec![(0xfedcba98,12,1200)])),"previously received remote totals must drain despite malformed local counters");
    assert!(all.iter().any(|r|matches!(r,Record::Run3(run3::Report{rows:run3::Rows::SummaryEnd([385,total,written,0]),..})if total==written)));
    assert!(all.iter().any(|r|matches!(r,Record::Fine(fine_series::Report::End{flags,..})if flags&fine_series::INCOMPLETE!=0)),"local missing coverage must remain explicit");
}

#[test]
fn sync_controller_preserves_each_native_class_port_and_direction_through_collector_decode() {
    let mut source = logger(1);
    let mut collector = logger(LOGGER);
    let layout = Layout::new(DEFAULT_BUCKETS);
    let mut reader = crate::written::Written::default();
    let initial = collector.on_timer(event(0, Some(vec![0; layout.counter_len()])));
    let mut collected = records_stateful(&initial, &mut reader);
    // Unique per-bin rates identify all16 columns independently. Native/wire
    // classes are0=other,1=TCP data,2=UDP data,3=ACK; no cyclic reordering.
    for tick in 180u16..=300 {
        let mut values = vec![0; layout.counter_len()];
        for slot in 0..2 {
            for direction in 0..2 {
                for class in 0..4 {
                    let column = slot * 8 + direction * 4 + class;
                    let rate = column as u64 + 1;
                    values[layout.sync() + column] = 10_000 + rate * u64::from(tick.min(280) - 180);
                }
            }
        }
        let out = source.on_timer(event(tick, Some(values)));
        fit(&out, tick, 1);
        // Deliver one flooded copy of each envelope; decode what the actual
        // collector writes, including the Fine record wire class field.
        for action in out {
            if let Action::InjectPacket { port, payload, .. } = action {
                if port.0 != 0 {
                    continue;
                }
                let now = u64::from(tick) * TICK_NS + 500_000;
                let delivered = collector.on_punt(PuntEvent {
                    now_ns: now,
                    arrived_ns: now,
                    switch_id: LOGGER,
                    ingress_port: 0,
                    reason: PuntReason::Custom(2),
                    ip_src: REPORT_IP,
                    ip_dst: REPORT_IP,
                    ip_proto: PROTO_REPORT,
                    ip_ttl: 1,
                    packet_size: payload.len() as u64,
                    seq: 0,
                    harness_egress: None,
                    payload,
                });
                fit(&delivered, tick, LOGGER);
                collected.extend(records_stateful(&delivered, &mut reader));
            }
        }
    }
    let mut channels =
        std::collections::BTreeMap::<(u16, u8, u8), (u64, std::collections::BTreeSet<u16>)>::new();
    for record in collected {
        if let Record::Fine(fine_series::Report::ClassHistory {
            switch,
            port,
            direction,
            class,
            start,
            flags,
            total,
            bins,
        }) = record
        {
            assert_eq!(switch, 1);
            assert!([101, 102].contains(&port));
            assert!(direction < 2 && class < 4);
            let rate = u64::from(port - 101) * 8 + u64::from(direction) * 4 + u64::from(class) + 1;
            assert_eq!(
                total,
                rate * bins.len() as u64,
                "class/direction permutation at port{port},direction{direction},class{class},start{start}"
            );
            assert_eq!(flags & fine_series::INCOMPLETE, 0);
            assert!(bins.iter().all(|b| *b == Some(bursts::encode_count(rate))));
            let (sum, seen) = channels.entry((port, direction, class)).or_default();
            *sum += total;
            for i in 0..bins.len() {
                assert!(seen.insert(start + i as u16), "no duplicate Sync bin");
            }
        }
    }
    assert_eq!(
        channels.len(),
        16,
        "all classes at both ports and both directions must survive delivery"
    );
    for ((port, direction, class), (total, bins)) in channels {
        let rate = u64::from(port - 101) * 8 + u64::from(direction) * 4 + u64::from(class) + 1;
        assert_eq!(total, 100 * rate);
        assert_eq!(bins, (180..280).collect());
    }
}
