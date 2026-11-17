//! The per-port fair rate: cut on big-queue drops or a full link, probe
//! when quiet, and the T_LINE entries every timer installs.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use super::{customer, greeting, timer};
use crate::OurSwitch;
use crate::classes::{Q_BIG_AIMD, Q_BIG_RM, Q_CONTROL, Q_SMALL_RM};
use crate::control::{TICK_NS, control_address};
use crate::dataplane::{M_GREEN, M_LINE, T_LINE, green_entry_id, port_key, readout_entry_id};
use crate::fairrate::{CUT_HOLD_NS, FairRate, MEASURE_NS, PROBE_EVERY_NS, burst_bytes, green_burst_bytes};

const MBPS: u64 = 1_000_000;
const MS: u64 = 1_000_000;

/// Ports 0 (10 Mbit/s) and 1 (2 Mbit/s). The two 0.3 Mbit/s asks fit
/// under port 1's 2 Mbit/s, which leaves (2 - 0.6) / 2 = 0.7 Mbit/s each
/// for the other two: port 1's floor. Port 0's is 10 - 4.6 = 5.4.
fn two_ports() -> FairRate {
    FairRate::new(&[0, 1], &[10 * MBPS, 2 * MBPS], &[Some(300_000), Some(300_000), Some(4 * MBPS), None])
}

/// One timer's report: `n` drops on `port`, all in queue `queue`.
fn drops(port: u16, queue: u16, n: u32) -> PortDrops {
    let mut queues = vec![0; 5];
    queues[queue as usize] = n;
    PortDrops { port, dropped: n, policy: 0, queues }
}

fn alpha(f: &FairRate, port: u16) -> u64 {
    f.ports[&port].alpha_bps
}

#[test]
fn every_port_starts_at_its_link_rate_on_a_zero_line() {
    let f = two_ports();
    assert_eq!((alpha(&f, 0), alpha(&f, 1)), (10 * MBPS, 2 * MBPS));
    assert_eq!((f.ports[&0].floor_bps, f.ports[&1].floor_bps), (5_400_000, 700_000));
    assert!(f.ports.values().all(|p| p.line_bytes == 0));
}

#[test]
fn a_big_queue_drop_cuts_that_ports_rate_by_a_quarter() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.tick(TICK_NS, &[drops(0, Q_BIG_RM, 3)]);
    assert_eq!(alpha(&f, 0), 7_500_000);
    assert_eq!(alpha(&f, 1), 2 * MBPS);

    let mut g = two_ports();
    g.tick(0, &[drops(1, Q_BIG_AIMD, 1)]);
    assert_eq!(alpha(&g, 1), 1_500_000);
}

/// One burst of drops spread over a few timers is one cut, not several.
#[test]
fn drops_within_the_hold_after_a_cut_do_not_cut_again() {
    let mut f = two_ports();
    f.tick(0, &[drops(0, Q_BIG_RM, 1)]);
    f.tick(CUT_HOLD_NS - TICK_NS, &[drops(0, Q_BIG_RM, 1)]);
    assert_eq!(alpha(&f, 0), 7_500_000);
    f.tick(CUT_HOLD_NS, &[drops(0, Q_BIG_RM, 1)]);
    assert_eq!(alpha(&f, 0), 5_625_000);
}

#[test]
fn the_rate_never_falls_below_the_ports_water_level() {
    let mut f = two_ports();
    (0..20).for_each(|k| f.tick(k * CUT_HOLD_NS, &[drops(1, Q_BIG_RM, 1)]));
    assert_eq!(alpha(&f, 1), 700_000);
}

#[test]
fn drops_outside_the_big_queues_leave_the_rate_alone() {
    let mut f = two_ports();
    f.tick(0, &[drops(0, Q_CONTROL, 2), drops(1, Q_SMALL_RM, 2)]);
    assert_eq!((alpha(&f, 0), alpha(&f, 1)), (10 * MBPS, 2 * MBPS));
}

/// After a cut, a port that stays quiet for the probe interval climbs by a
/// sixteenth of its link per interval, up to the link and no further.
#[test]
fn a_quiet_port_probes_up_by_a_sixteenth_of_its_link() {
    let mut f = two_ports();
    f.tick(0, &[drops(0, Q_BIG_RM, 1)]);
    f.tick(PROBE_EVERY_NS - TICK_NS, &[]);
    assert_eq!(alpha(&f, 0), 7_500_000);
    f.tick(PROBE_EVERY_NS, &[]);
    assert_eq!(alpha(&f, 0), 8_125_000);

    (2..10).for_each(|k| f.tick(k * PROBE_EVERY_NS, &[]));
    assert_eq!(alpha(&f, 0), 10 * MBPS);
}

/// A drop resets the quiet clock even when the hold stops it cutting.
#[test]
fn a_drop_inside_the_hold_still_delays_the_next_probe() {
    let mut f = two_ports();
    f.tick(0, &[drops(0, Q_BIG_RM, 1)]);
    f.tick(50 * MS, &[drops(0, Q_BIG_RM, 1)]);
    f.tick(PROBE_EVERY_NS, &[]);
    assert_eq!(alpha(&f, 0), 7_500_000);
    f.tick(50 * MS + PROBE_EVERY_NS, &[]);
    assert_eq!(alpha(&f, 0), 8_125_000);
}

/// The line is what one customer may have sent through the port so far:
/// it grows by alpha x elapsed / 8 bytes, at the rate in force over that
/// time, and the first timer only starts the clock.
#[test]
fn the_line_grows_by_what_the_rate_allowed_since_the_last_timer() {
    let mut f = two_ports();
    f.tick(5 * MS, &[]);
    assert_eq!(f.ports[&0].line_bytes, 0);
    f.tick(15 * MS, &[drops(0, Q_BIG_RM, 1)]);
    assert_eq!(f.ports[&0].line_bytes, 12_500); // 10 Mbit/s for 10 ms
    f.tick(25 * MS, &[]);
    assert_eq!(f.ports[&0].line_bytes, 12_500 + 9_375); // 7.5 Mbit/s
    assert_eq!(f.ports[&1].line_bytes, 2 * 2_500);
}

/// Every port's line and green line are replaced as delete-then-install
/// pairs: the line keyed on the port's key into M_LINE, the green line on
/// the key with bit 8 set into M_GREEN, under distinct nonzero ids.
#[test]
fn each_timer_replaces_every_ports_two_lines_with_delete_install_pairs() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.tick(TICK_NS, &[]);
    let out = f.line_actions();
    assert_eq!(out.len(), 8);
    let mut ids = Vec::new();
    for (pair, (port, green)) in out.chunks(2).zip([(0u16, false), (0, true), (1, false), (1, true)]) {
        let (Action::DeleteTableEntry { table_id: dt, entry_id }, Action::InstallTableEntry { table_id: it, entry }) =
            (&pair[0], &pair[1])
        else {
            panic!("expected a delete then an install, got {pair:?}");
        };
        let rate = &f.ports[&port];
        let (id, key, meta, value) = if green {
            (green_entry_id(rate.line_index), port_key(port) | 256, M_GREEN, rate.green_bytes)
        } else {
            (rate.line_index, port_key(port), M_LINE, rate.line_bytes)
        };
        assert_eq!((dt.0, it.0), (T_LINE, T_LINE));
        assert_eq!((entry_id.0, entry.id.0, entry.key), (id, id, key));
        match entry.action {
            TableAction::SetMeta { key, value: v } => assert_eq!((key.0, v), (meta, value)),
            ref other => panic!("expected SetMeta, got {other:?}"),
        }
        ids.push(id);
    }
    ids.extend(f.ports.values().map(|r| readout_entry_id(r.line_index)));
    let distinct: std::collections::BTreeSet<u64> = ids.iter().copied().collect();
    assert!(!distinct.contains(&0) && distinct.len() == ids.len(), "{ids:?}");
}

/// The green line is what one customer may have sent through the port at
/// 3/4 of the floor: the share no customer is ever dropped below, which
/// together with everyone else's fills at most 3/4 of the link.
#[test]
fn the_green_line_grows_at_three_quarters_of_the_floor() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.tick(10 * MS, &[drops(0, Q_BIG_RM, 1)]);
    f.tick(20 * MS, &[]);
    assert_eq!(f.ports[&0].green_bytes, 2 * 5_062); // 4.05 Mbit/s for 10 ms, twice
    assert_eq!(f.ports[&1].green_bytes, 2 * 656); // 0.525 Mbit/s
}

/// The green bucket holds one timer's step of the highest green line, or
/// it would hold a customer under it, plus two full-size packets.
#[test]
fn the_green_burst_covers_one_tick_of_the_highest_green_line_plus_two_packets() {
    let asks = [Some(300_000), Some(300_000), Some(4 * MBPS), None];
    assert_eq!(green_burst_bytes(&[10 * MBPS, 2 * MBPS], &asks), 5_062 + 2_000);
    assert_eq!(green_burst_bytes(&[], &asks), 2_000);
}

/// The bucket must hold one timer's step of the fastest port, or it would
/// cap a customer below alpha; two more full-size packets ride on top.
#[test]
fn the_burst_covers_one_tick_of_the_fastest_port_plus_two_packets() {
    assert_eq!(burst_bytes(&[2 * MBPS, 10 * MBPS, 6 * MBPS]), 12_500 + 2_000);
    assert_eq!(burst_bytes(&[]), 2_000);
}

/// Rate-matching senders keep their bytes in flight under the queue's
/// depth, so a link they fill need not drop anything. A port that let out
/// 9/10 of its link or more over a window is cut all the same.
#[test]
fn a_port_sending_near_its_link_rate_is_cut_without_drops() {
    let mut f = two_ports();
    f.tick(0, &[]);
    // 2 Mbit/s for 100 ms is 25_000 bytes; 9/10 of it is 22_500. The
    // greeting carries the count as a u32, so it may wrap in between.
    f.record_sent(1, 0, u32::MAX - 999);
    f.record_sent(1, MEASURE_NS, 21_500);
    f.tick(MEASURE_NS, &[]);
    assert_eq!(alpha(&f, 1), 1_500_000);
    assert_eq!(alpha(&f, 0), 10 * MBPS);
}

#[test]
fn a_port_under_nine_tenths_of_its_link_is_left_alone() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.record_sent(1, 0, 1_000);
    f.record_sent(1, MEASURE_NS, 1_000 + 22_499);
    f.tick(MEASURE_NS, &[]);
    assert_eq!(alpha(&f, 1), 2 * MBPS);
}

/// Readings closer together than a window decide nothing, and the window
/// keeps its start until one is long enough.
#[test]
fn the_send_rate_is_judged_over_a_whole_window() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.record_sent(1, 0, 1_000);
    f.record_sent(1, MEASURE_NS / 2, 1_000 + 12_500);
    f.tick(MEASURE_NS / 2, &[]);
    assert_eq!(alpha(&f, 1), 2 * MBPS);
    f.record_sent(1, MEASURE_NS, 1_000 + 25_000);
    f.tick(MEASURE_NS, &[]);
    assert_eq!(alpha(&f, 1), 1_500_000);
}

/// A zero is a greeting that found no counter (its sender not mapped to a
/// line yet): taken as a reading it would credit the whole history to one
/// window.
#[test]
fn a_zero_reading_is_skipped() {
    let mut f = two_ports();
    f.tick(0, &[]);
    f.record_sent(1, 0, 0);
    f.record_sent(1, MEASURE_NS, 900_000);
    f.record_sent(1, 2 * MEASURE_NS, 900_000 + 1_000);
    f.tick(2 * MEASURE_NS, &[]);
    assert_eq!(alpha(&f, 1), 2 * MBPS);
}

/// The greeting that reads a port's counter is the neighbour's, and the
/// data plane only knows it by its control address: each timer maps every
/// live neighbour to the line of the port it is on. Ports with none get
/// the delete only.
#[test]
fn each_timer_maps_every_live_neighbour_to_its_ports_line() {
    let f = two_ports();
    let out = f.readout_actions(&BTreeMap::from([(1, 7)]));
    let deleted: Vec<u64> = out
        .iter()
        .filter_map(|a| match a {
            Action::DeleteTableEntry { table_id, entry_id } if table_id.0 == T_LINE => Some(entry_id.0),
            _ => None,
        })
        .collect();
    let line_ids = [f.ports[&0].line_index, f.ports[&1].line_index];
    assert_eq!(deleted, line_ids.map(readout_entry_id).to_vec());
    let installed: Vec<&TableEntry> = out
        .iter()
        .filter_map(|a| match a {
            Action::InstallTableEntry { table_id, entry } if table_id.0 == T_LINE => Some(entry),
            _ => None,
        })
        .collect();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].key, control_address(7) as u64);
    assert_eq!(installed[0].id.0, readout_entry_id(f.ports[&1].line_index));
}

/// End to end through the handlers: neighbour 7's greetings on port 0 read
/// back a full 2 Mbit/s, and the timer after them cuts the port. Two
/// unlimited asks put the floor at 1 Mbit/s, below the cut.
#[test]
fn greetings_that_read_back_a_full_link_cut_its_rate() {
    let (mut me, _) = OurSwitch::init_with(InitInput {
        observe: None,
        harness: None,
        a4: None,
        switch_id: 1,
        local_ports: vec![0],
        port_capacity_bps: vec![2 * MBPS],
        customers: vec![customer(0x0a00_0100, Cca::RateMatch, None), customer(0x0a00_0200, Cca::Aimd, None)],
    });
    me.on_timer(timer(0));
    me.on_punt(PuntEvent { ip_dst: 1_000, ..greeting(0, 7, 0) });
    me.on_punt(PuntEvent { ip_dst: 1_000 + 25_000, ..greeting(0, 7, MEASURE_NS) });
    me.on_timer(timer(MEASURE_NS));
    assert_eq!(me.fair_rate.ports[&0].alpha_bps, 1_500_000);
}
