//! # egg28_cap_12_13 — link 12-13 loses capacity, again and again
//!
//! Our own name for an egg seen in truth run 1: S12 -> S13 carried ~9
//! Mbit/s, then a flat 3.8-4.0 Mbit/s for 4 s in every 8 (seconds 3-6,
//! 11-14, 19-22, 27-30, 35-38). Only in those flat stretches did S12's
//! port toward S13 refuse 62-405 customer packets a second, and S13's
//! keepalive p99 rise to 63-80 ms. A link that drops to a lower speed on a
//! schedule. The near misses we test against: 12-13 merely full (a heavy
//! flow, no planted drop), one capacity drop instead of a repeating one,
//! and the same repeating drop on another link.
//!
//! **What is measured.** Each second, for each direction of 12-13: the
//! customer packets the sending end's port refused (DROPS), the bytes the
//! receiving end took in on its port (LINKS), and the link's speed
//! (CAPACITY, once). Only the `portstats` build of `our_logger` is this
//! small: S12 logs, and only the ends of 12-13 and 6-7 send, only about
//! their port facing the other end (see `log_views::ifcounters`).
//!
//! **The rule.** A second is *capped* when the port refused at least
//! `MIN_DROPS` customer packets while the link carried under `CAPPED_PCT`
//! of its speed: a queue overflowing onto a link that is not full means
//! the link is not running at its speed. The *ceiling* is the median load
//! of the capped seconds. A *high* second carries at least
//! `HIGH_RATIO_PCT` of the ceiling: the link is back at speed. A *low
//! phase* is a run of capped seconds no high second interrupts (seconds
//! in neither class, or lost, do not end it), at least `MIN_RUN_S` of them
//! long. The egg, in either direction, is:
//!
//! - at least `MIN_CYCLES` low phases, each closed off by a high second
//!   (the load is bimodal and comes back each time);
//! - flat: at least `FLAT_SHARE_PCT` of their capped seconds within
//!   `FLAT_PCT` of the ceiling (a speed, not a burst);
//! - periodic: their starts evenly spaced, each gap within
//!   `PERIOD_SLACK_S` (or a quarter of the median gap, if larger) of the
//!   median gap. No second is hardcoded.
//!
//! Real-network analogue: polling SNMP IF-MIB counters (or RMON history
//! samples) on both ends of a link: ifOutDiscards rising at one end while
//! ifInOctets at the other sits flat at a fraction of ifSpeed. That is
//! how an operator spots a link that renegotiates to a lower rate on a
//! cycle: a microwave hop's adaptive modulation, a flapping LAG member, or
//! a shaper on a schedule.

use log_views::Record;
use log_views::ifcounters::{self, Direction};

const S12: u8 = 12;
const S13: u8 = 13;
/// A capped second refuses at least this many customer packets [claude].
/// Run 1's low phases refused 62-405 a second; worlds/lossy's positives
/// 20-61 in their weakest low second (their phases still count: most
/// seconds refuse far more). A busy link's stray burst refuses a few.
const MIN_DROPS: u32 = 20;
/// ... while the link carries under this share of its speed [claude].
/// Every positive's ceiling, and run 1's, is 20-40%; the negatives'
/// dropping seconds read 76% and up (worlds/lossy run01 at load 1.5: 19
/// drops at 78%; run05, steady congestion: 95-100%). First 75, then set
/// between the two.
const CAPPED_PCT: u64 = 60;
/// A second at this share of the ceiling or more is the link back at
/// speed, ending a low phase [claude]. Run 1's high phases read 150-240%
/// of the ceiling (6.0-9.5 Mbit/s against 4.0); worlds/lossy's, 220-480%.
const HIGH_RATIO_PCT: u64 = 140;
/// A low phase is at least this many capped seconds [claude]: a TCP
/// flow's on/off edge can make one capped-looking second; run 1's phases
/// are 4.
const MIN_RUN_S: usize = 2;
/// At least this many low phases [user: "repeating at least 3 times"].
const MIN_CYCLES: usize = 3;
/// Flat: this share of the capped seconds [claude] ...
const FLAT_SHARE_PCT: usize = 67;
/// ... within this of the ceiling [claude]. Run 1's sit within 9%.
const FLAT_PCT: u64 = 20;
/// Low phases start this evenly [claude]: run 1's start 8 s apart exactly.
const PERIOD_SLACK_S: u16 = 2;

fn median(mut v: Vec<u32>) -> u32 {
    v.sort_unstable();
    v[v.len() / 2]
}

/// The low phases of one direction: each a run of (second, bytes).
fn low_phases(d: &Direction) -> Vec<Vec<(u16, u32)>> {
    let capped = |s: &ifcounters::Second| s.drops >= MIN_DROPS && s.load_pct(d.kbps) < CAPPED_PCT;
    let capped_bytes: Vec<u32> = d.seconds.values().filter(|s| capped(s)).map(|s| s.bytes).collect();
    if capped_bytes.is_empty() {
        return Vec::new();
    }
    let ceiling = u64::from(median(capped_bytes));
    let mut phases = Vec::new();
    let mut run: Vec<(u16, u32)> = Vec::new();
    for (&sec, s) in &d.seconds {
        if capped(s) {
            run.push((sec, s.bytes));
        } else if u64::from(s.bytes) * 100 >= ceiling * HIGH_RATIO_PCT {
            phases.push(std::mem::take(&mut run));
        }
    }
    // A phase still open at the end of the log was never seen to end, so
    // it does not count as a cycle.
    phases.retain(|p| p.len() >= MIN_RUN_S);
    phases
}

/// One direction shows the egg.
fn periodic_cap(d: &Direction) -> bool {
    let phases = low_phases(d);
    if phases.len() < MIN_CYCLES {
        return false;
    }
    let loads: Vec<u32> = phases.iter().flatten().map(|&(_, b)| b).collect();
    let ceiling = u64::from(median(loads.clone()));
    let near = loads.iter().filter(|&&b| u64::from(b).abs_diff(ceiling) * 100 <= ceiling * FLAT_PCT).count();
    if near * 100 < loads.len() * FLAT_SHARE_PCT {
        return false;
    }
    let starts: Vec<u16> = phases.iter().map(|p| p[0].0).collect();
    let gaps: Vec<u32> = starts.windows(2).map(|w| u32::from(w[1] - w[0])).collect();
    let period = median(gaps.clone());
    let slack = u32::from(PERIOD_SLACK_S).max(period / 4);
    gaps.iter().all(|&g| g.abs_diff(period) <= slack)
}

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    [(S12, S13), (S13, S12)]
        .into_iter()
        .filter_map(|(from, to)| ifcounters::direction(&records, from, to))
        .any(|d| periodic_cap(&d))
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::{Dropped, PortLatency};

    const LAST_S: u16 = 38;
    const KBPS: u32 = 10_000;
    /// S12's port toward S13, and S13's toward S12 (as in truth run 1).
    const S12_PORT: u16 = 2;
    const S13_PORT: u16 = 1;

    /// Megabits a second as bytes a second.
    fn mbps(m: f64) -> u32 {
        (m * 1e6 / 8.0) as u32
    }

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn ports() -> Vec<Record> {
        let heard = |switch, port, neighbour| Record::Latency {
            switch,
            end_s: 1,
            ports: vec![PortLatency { port, neighbour, count: 10, p1: 550, p50: 560, p99: 600 }],
        };
        vec![
            Record::Capacity { switch: S12, ports: vec![(0, KBPS), (1, KBPS), (S12_PORT, KBPS), (100, 10_000)] },
            Record::Capacity { switch: S13, ports: vec![(0, KBPS), (S13_PORT, KBPS), (2, KBPS)] },
            heard(S12, S12_PORT, S13),
            heard(S13, S13_PORT, S12),
        ]
    }

    /// Link `from` -> `to` (12 -> 13 or 13 -> 12): each second's load and
    /// the sender's customer drops, from `per_sec`.
    fn direction(from: u8, per_sec: impl Fn(u16) -> (f64, u32)) -> Vec<Record> {
        let (from_port, to_port) = if from == S12 { (S12_PORT, S13_PORT) } else { (S13_PORT, S12_PORT) };
        let to = if from == S12 { S13 } else { S12 };
        (0..=LAST_S)
            .flat_map(|sec| {
                let (m, drops) = per_sec(sec);
                let mut r = vec![Record::Links { switch: to, sec, ports: vec![(to_port, mbps(m))] }];
                if drops > 0 {
                    r.push(Record::Drops { switch: from, sec, ports: vec![Dropped { port: from_port, customer: drops, report: 0 }] });
                }
                r
            })
            .collect()
    }

    /// Low for `low` seconds in every `period`, from `first`.
    fn is_low(sec: u16, first: u16, low: u16, period: u16) -> bool {
        sec >= first && (sec - first) % period < low
    }

    /// Run 1 as measured: 4.0 Mbit/s and ~100 drops in the low phases,
    /// ~9 Mbit/s and a few stray drops otherwise.
    fn run1(sec: u16) -> (f64, u32) {
        if is_low(sec, 3, 4, 8) { (3.9, 100) } else { (9.1, if sec % 6 == 2 { 25 } else { 0 }) }
    }

    fn world(from: u8, per_sec: impl Fn(u16) -> (f64, u32)) -> Vec<u8> {
        log(&[ports(), direction(from, per_sec)].concat())
    }

    #[test]
    fn run_1s_shape_is_the_egg() {
        assert!(detect(&world(S12, run1)));
    }

    #[test]
    fn the_other_direction_counts_too() {
        assert!(detect(&world(S13, run1)));
    }

    #[test]
    fn another_period_and_ceiling_count() {
        // 2 s at 5.5 Mbit/s in every 5, from second 7.
        assert!(detect(&world(S12, |s| if is_low(s, 7, 2, 5) { (5.5, 60) } else { (9.5, 0) })));
    }

    #[test]
    fn a_cut_to_60_percent_is_too_shallow() {
        // At 6 of 10 Mbit/s a dropping second reads like a busy link.
        assert!(!detect(&world(S12, |s| if is_low(s, 7, 2, 5) { (6.0, 60) } else { (9.5, 0) })));
    }

    #[test]
    fn three_cycles_are_enough_and_two_are_not() {
        let cycles = |n: u16| move |s: u16| if s < 3 + 8 * n && is_low(s, 3, 4, 8) { (4.0, 100) } else { (9.0, 0) };
        assert!(detect(&world(S12, cycles(3))));
        assert!(!detect(&world(S12, cycles(2))));
    }

    #[test]
    fn a_full_link_is_not_the_egg() {
        // A heavy flow: 9.7-10 Mbit/s and drops every second.
        assert!(!detect(&world(S12, |s| (9.7 + f64::from(s % 3) * 0.1, 150))));
    }

    #[test]
    fn a_full_link_with_tcp_sawtooth_is_not_the_egg() {
        // The load dips to 8 Mbit/s after each loss, still far over 75%.
        assert!(!detect(&world(S12, |s| if s % 4 == 0 { (8.0, 0) } else { (9.9, 200) })));
    }

    #[test]
    fn one_capacity_drop_is_not_the_egg() {
        assert!(!detect(&world(S12, |s| if (10..30).contains(&s) { (4.0, 100) } else { (9.0, 0) })));
    }

    #[test]
    fn one_drop_with_quiet_seconds_inside_is_still_one() {
        // TCP backing off inside one long drop: seconds with no drops at
        // the same ceiling do not end the phase.
        assert!(!detect(&world(S12, |s| if (10..30).contains(&s) { (3.8, if s % 3 == 0 { 0 } else { 100 }) } else { (9.0, 0) })));
    }

    #[test]
    fn the_drop_on_another_link_is_not_the_egg() {
        // 12-13 busy but at speed; the drops are on 6-7's ports.
        let mut records = [ports(), direction(S12, |_| (9.0, 0))].concat();
        for sec in 0..=LAST_S {
            if is_low(sec, 3, 4, 8) {
                records.push(Record::Links { switch: 7, sec, ports: vec![(1, mbps(4.0))] });
                records.push(Record::Drops { switch: 6, sec, ports: vec![Dropped { port: 2, customer: 100, report: 0 }] });
            }
        }
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn drops_on_s12s_other_ports_are_not_12_13s() {
        let mut records = [ports(), direction(S12, |s| if is_low(s, 3, 4, 8) { (4.0, 0) } else { (9.0, 0) })].concat();
        for sec in 0..=LAST_S {
            records.push(Record::Drops { switch: S12, sec, ports: vec![Dropped { port: 0, customer: 100, report: 0 }] });
        }
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn an_idle_link_that_loses_packets_is_not_the_egg() {
        // A lossy hop: drops every second at 2 Mbit/s, never back at speed.
        assert!(!detect(&world(S12, |_| (2.0, 84))));
    }

    #[test]
    fn on_off_bursts_with_lossy_edges_are_not_the_egg() {
        // A flow 2 s on, 4 s off: each on-edge second half full with drops.
        assert!(!detect(&world(S12, |s| match s % 6 {
            0 => (5.0, 80),
            1 => (9.9, 100),
            _ => (0.2, 0),
        })));
    }

    #[test]
    fn a_wandering_ceiling_is_not_flat() {
        let wander = |s: u16| if is_low(s, 3, 4, 8) { (1.0 + f64::from(s % 4) * 1.6, 100) } else { (9.5, 0) };
        assert!(!detect(&world(S12, wander)));
    }

    #[test]
    fn uneven_drops_are_not_periodic() {
        let starts = [2u16, 6, 20, 25];
        let low = |s: u16| starts.iter().any(|&a| (a..a + 2).contains(&s));
        assert!(!detect(&world(S12, move |s| if low(s) { (4.0, 100) } else { (9.0, 0) })));
    }

    #[test]
    fn a_lost_second_inside_a_phase_does_not_split_it() {
        let mut records = [ports(), direction(S12, run1)].concat();
        records.retain(|r| !matches!(r, Record::Links { sec: 12 | 20, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn without_the_ports_or_the_speed_it_says_no() {
        let mut no_latency = [ports(), direction(S12, run1)].concat();
        no_latency.retain(|r| !matches!(r, Record::Latency { .. }));
        assert!(!detect(&log(&no_latency)));
        let mut no_capacity = [ports(), direction(S12, run1)].concat();
        no_capacity.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert!(!detect(&log(&no_capacity)));
    }

    #[test]
    fn a_log_cut_short_still_reads() {
        let full = world(S12, run1);
        // Cut mid-record, after the fourth phase.
        let records = Record::decode(&full);
        let keep = records.iter().position(|r| matches!(r, Record::Links { sec: 30, .. })).unwrap();
        let mut cut = log(&records[..keep]);
        cut.extend_from_slice(&[9, 13, 0]);
        assert!(detect(&cut));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
