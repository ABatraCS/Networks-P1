//! # egg29_lossy_6_7 — hop S6 -> S7 loses packets on an idle link
//!
//! Our own name for an egg seen in truth run 1: Cam-B sends 123 packets a
//! second across S6 -> S7 and exactly 40 a second arrive, every second.
//! S6's port toward S7 refused 84 customer packets a second (107-145 in a
//! few seconds) all run, while the link carried only 1.57-2.07 of its 10
//! Mbit/s, and S7 heard S6's keepalives with no queueing (p1 and p50 0.55
//! ms, p99 at most 8.65 ms). A port that refuses traffic its link has
//! room for. The near misses we test against: S6 -> S7 dropping because
//! the link is truly full, the same loss on another hop, and a loss too
//! small to matter.
//!
//! **What is measured.** Each second, for each direction of 6-7: the
//! customer packets the sending end's port refused (DROPS), the bytes the
//! receiving end took in on its port (LINKS) and the link's speed
//! (CAPACITY); each window, the receiving end's keepalive delay (LATENCY).
//! The `portstats` build of `our_logger` sends exactly these (see
//! `log_views::ifcounters`).
//!
//! **The rule.** A second is *lossy* when the port refused at least
//! `MIN_DROPS` customer packets while the link carried under `IDLE_PCT`
//! of its speed. The egg, on S6 -> S7, is lossy seconds in at
//! least `MIN_LOSSY_SHARE_PCT` of the seconds logged, and at least
//! `MIN_LOSSY_S` of them, with a shallow queue behind it: no window's
//! keepalive p99 reaches `DEEP_QUEUE_P99_US`. A link cut to a lower speed
//! also refuses packets below its old speed, but its full queue then
//! holds every keepalive back (80 ms at 4 Mbit/s). Bursts big enough to
//! overflow the default 40 KB queue also drop at an idle link, but fill
//! it to 33 ms first.
//!
//! **The likely cause.** Truth run 2 shows the same hop: 114 refused a
//! second at 1.63-2.14 Mbit/s, p99 never past 15.05 ms (19 packets of
//! 1,000 B), and the camera that starves is Cam-A this time, not Cam-B.
//! Both cameras send 1,000 B frames as line-rate bursts in the same
//! instants; a queue capped at 10-24 packets at S6 toward S7 (worlds/lossy
//! run16-19) reproduces it, one camera losing most of each burst. The
//! seed picks which camera that is, so the rule keys on the port, not on
//! a camera. Wire loss never shows in a port's drop counter, so it is
//! ruled out.
//!
//! Real-network analogue: SNMP IF-MIB polling, ifOutDiscards at one end
//! against ifInOctets / ifSpeed at the other (RMON history for
//! per-interval samples). Discards on an interface far below its speed are
//! the classic sign of a microburst overrunning a shallow buffer, or a
//! misapplied policer, rather than congestion.

use log_views::ifcounters::{self, Direction};
use log_views::{Record, latency};

const S6: u8 = 6;
const S7: u8 = 7;
/// A lossy second refuses at least this many customer packets [claude].
/// Run 1 refused 84-145 a second, never fewer than 84; worlds/lossy's
/// positives 115-527. The small-share near miss (run12) refuses a median
/// of 13-35 a second at loads 1.0-1.5, at most 83 in any one. First 20,
/// which run12 at load 1.5 passed in every second; 60 sits between its
/// median and run 1's floor.
const MIN_DROPS: u32 = 60;
/// ... while the link carries under this share of its speed [user: "far
/// under capacity"; 70 is claude's]. Run 1 carried 16-21%, the positives
/// at most 56% in any second (run08 at load 1.5); a full link (run11)
/// reads 100%. First 50, raised for the positives' margin.
const IDLE_PCT: u64 = 70;
/// Lossy seconds are at least this share of the seconds logged [claude]:
/// run 1's egg and the positives are 97-100% of seconds. The periodic cut
/// on 6-7 (run14), 4 s in 8, reaches 51%, so with 50 only the keepalive
/// check said no; 75 says no on its own.
const MIN_LOSSY_SHARE_PCT: usize = 75;
/// ... and at least this many [claude].
const MIN_LOSSY_S: usize = 8;
/// Keepalives through the hop never queue past this, as the worst p99 of
/// any window [claude]. Truth runs: 8.65 ms (run 1), 15.05 ms (run 2);
/// worlds/lossy's deepest positive (run19, 24 packets) 20.35 ms. A full
/// default 40 KB queue at 10 Mbit/s reads 32.5-33 ms (run11, run20-21),
/// at a reduced speed more (run14: 69-159 ms).
const DEEP_QUEUE_P99_US: u32 = 25_000;

/// The direction `from` -> `to` loses packets while idle, its queue shallow.
fn lossy_idle(records: &[Record], from: u8, to: u8, d: &Direction) -> bool {
    let lossy = d.seconds.values().filter(|s| s.drops >= MIN_DROPS && s.load_pct(d.kbps) < IDLE_PCT).count();
    if lossy < MIN_LOSSY_S || lossy * 100 < d.seconds.len() * MIN_LOSSY_SHARE_PCT {
        return false;
    }
    // Every keepalive lost says nothing about queueing, so does not veto.
    let rows = latency::per_link(records).remove(&(to, from)).unwrap_or_default();
    rows.iter().filter(|(_, p)| p.count > 0).map(|(_, p)| p.p99).max().is_none_or(|p99| p99 < DEEP_QUEUE_P99_US)
}

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    // S6 -> S7 only [claude]: in every test world S7 refuses a few hundred
    // packets toward S6 over a run, from traffic rerouted around the
    // planted outages, and run 1's egg is the S6 -> S7 direction.
    ifcounters::direction(&records, S6, S7).is_some_and(|d| lossy_idle(&records, S6, S7, &d))
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::{Dropped, PortLatency};

    const LAST_S: u16 = 38;
    const KBPS: u32 = 10_000;
    /// S6's port toward S7, and S7's toward S6 (as in truth run 1).
    const S6_PORT: u16 = 2;
    const S7_PORT: u16 = 1;

    fn mbps(m: f64) -> u32 {
        (m * 1e6 / 8.0) as u32
    }

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn capacities() -> Vec<Record> {
        vec![
            Record::Capacity { switch: S6, ports: vec![(0, KBPS), (1, KBPS), (S6_PORT, KBPS), (3, KBPS), (100, 10_000)] },
            Record::Capacity { switch: S7, ports: vec![(0, KBPS), (S7_PORT, KBPS), (2, KBPS), (3, KBPS)] },
        ]
    }

    /// Keepalives both ways every window: `count` heard, p50 `p50_us`.
    fn keepalives(count: u16, p50_us: u32) -> Vec<Record> {
        let row = |port, neighbour| PortLatency { port, neighbour, count, p1: 550.min(p50_us), p50: p50_us, p99: p50_us + 100 };
        (1..=LAST_S)
            .flat_map(|end_s| {
                [
                    Record::Latency { switch: S6, end_s, ports: vec![row(S6_PORT, S7)] },
                    Record::Latency { switch: S7, end_s, ports: vec![row(S7_PORT, S6)] },
                ]
            })
            .collect()
    }

    /// Link `from` -> `to`: each second's load and the sender's drops.
    fn direction(from: u8, per_sec: impl Fn(u16) -> (f64, u32)) -> Vec<Record> {
        let (from_port, to, to_port) = if from == S6 { (S6_PORT, S7, S7_PORT) } else { (S7_PORT, S6, S6_PORT) };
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

    /// Run 1 as measured: 1.57 Mbit/s and 84 drops, 2.06 and 107-145 in
    /// a few seconds; keepalives unqueued.
    fn run1(sec: u16) -> (f64, u32) {
        if sec % 19 < 2 { (2.06, 120) } else { (1.57, 84) }
    }

    fn world(from: u8, per_sec: impl Fn(u16) -> (f64, u32)) -> Vec<Record> {
        [capacities(), keepalives(10, 550), direction(from, per_sec)].concat()
    }

    /// Keepalives unqueued at p50, S7's p99 from S6 at `p99_us` in the
    /// windows `peaks` picks (run 2: 15.05 ms in every other window).
    fn keepalives_peaking(p99_us: u32, peaks: impl Fn(u16) -> bool) -> Vec<Record> {
        (1..=LAST_S)
            .map(|end_s| {
                let p99 = if peaks(end_s) { p99_us } else { 550 };
                Record::Latency { switch: S7, end_s, ports: vec![PortLatency { port: S7_PORT, neighbour: S6, count: 10, p1: 550, p50: 550, p99 }] }
            })
            .chain(keepalives(10, 550).into_iter().filter(|r| matches!(r, Record::Latency { switch: S6, .. })))
            .collect()
    }

    /// Truth run 2: 114 refused a second (139-176 in seconds 0-2 and
    /// 19-21) at 1.63-2.14 Mbit/s.
    fn run2(sec: u16) -> (f64, u32) {
        if sec % 19 < 3 { (2.14, 150) } else { (1.73, 114) }
    }

    #[test]
    fn run_1s_shape_is_the_egg() {
        assert!(detect(&log(&world(S6, run1))));
    }

    #[test]
    fn run_2s_shape_is_the_egg() {
        let records = [capacities(), keepalives_peaking(15_050, |end_s| end_s % 2 == 0), direction(S6, run2)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_24_packet_queue_is_still_shallow() {
        // worlds/lossy run19: worst p99 20.35 ms.
        let records = [capacities(), keepalives_peaking(20_350, |end_s| end_s % 5 == 0), direction(S6, run2)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn bursts_overflowing_a_default_queue_are_not_the_egg() {
        // worlds/lossy run20-21: the cameras' bursts fill the default
        // 40 KB queue, 33 ms at 10 Mbit/s, and drop at an idle link.
        let records = [capacities(), keepalives_peaking(32_990, |end_s| end_s % 2 == 0), direction(S6, |_| (2.6, 110))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn one_window_at_a_full_default_queue_says_it_is_not_shallow() {
        let records = [capacities(), keepalives_peaking(32_530, |end_s| end_s == 17), direction(S6, run2)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn the_other_direction_is_not_read() {
        assert!(!detect(&log(&world(S7, run1))));
    }

    #[test]
    fn three_quarters_of_the_run_is_enough_and_half_is_not() {
        assert!(detect(&log(&world(S6, |s| if s >= 9 { (1.6, 84) } else { (1.6, 0) }))));
        assert!(!detect(&log(&world(S6, |s| if s >= 19 { (1.6, 84) } else { (1.6, 0) }))));
    }

    #[test]
    fn a_small_share_like_worlds_lossy_run12_is_not_the_egg() {
        // 35 a second, 79 at worst, at up to 49% of the link.
        assert!(!detect(&log(&world(S6, |s| (4.9, if s % 13 == 0 { 79 } else { 35 })))));
    }

    #[test]
    fn a_full_link_is_not_the_egg() {
        assert!(!detect(&log(&world(S6, |_| (9.8, 300)))));
    }

    #[test]
    fn a_loss_too_small_is_not_the_egg() {
        assert!(!detect(&log(&world(S6, |_| (1.6, 5)))));
        assert!(!detect(&log(&world(S6, |_| (1.6, 59)))));
    }

    #[test]
    fn a_short_loss_is_not_the_egg() {
        assert!(!detect(&log(&world(S6, |s| if (10..16).contains(&s) { (1.6, 84) } else { (1.6, 0) }))));
    }

    #[test]
    fn the_loss_on_another_hop_is_not_the_egg() {
        let mut records = world(S6, |_| (1.6, 0));
        for sec in 0..=LAST_S {
            records.push(Record::Drops { switch: S6, sec, ports: vec![Dropped { port: 0, customer: 84, report: 0 }] });
            records.push(Record::Drops { switch: S7, sec, ports: vec![Dropped { port: 3, customer: 84, report: 0 }] });
        }
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn report_drops_do_not_count() {
        let mut records = world(S6, |_| (1.6, 0));
        for sec in 0..=LAST_S {
            records.push(Record::Drops { switch: S6, sec, ports: vec![Dropped { port: S6_PORT, customer: 0, report: 84 }] });
        }
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_link_cut_to_a_lower_speed_queues_and_is_not_the_egg() {
        // Steady 4 Mbit/s cap: the same drops at 40%, keepalives 80 ms late.
        let records = [capacities(), keepalives(10, 80_000), direction(S6, |_| (4.0, 600))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn keepalives_all_lost_do_not_veto() {
        let records = [capacities(), keepalives(0, 0), direction(S6, run1)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn periodic_full_seconds_with_drops_are_not_the_egg() {
        // On/off flow: full and dropping 2 s in 6, idle otherwise.
        assert!(!detect(&log(&world(S6, |s| if s % 6 < 2 { (9.9, 200) } else { (0.3, 0) }))));
    }

    #[test]
    fn without_capacity_it_says_no() {
        let mut records = world(S6, run1);
        records.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_log_cut_short_still_reads() {
        let records = world(S6, run1);
        let keep = records.iter().position(|r| matches!(r, Record::Links { sec: 20, .. })).unwrap();
        let mut cut = log(&records[..keep]);
        cut.extend_from_slice(&[8, 6]);
        assert!(detect(&cut));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
