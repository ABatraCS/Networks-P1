//! # egg33_cam_loss — one TCP customer at S6 gets under half its packets acked on an idle hop
//!
//! Our own name for an egg seen in truth run 1 (FINDINGS #6): Cam-B, a
//! TCP customer at S6 sending to a host at S7, sent 123 packets a second
//! (bursts of 184 every 19 s) and got 40 a second acked, every second of
//! the run: acks/sent 0.33. Every other TCP customer read 0.85 or more,
//! and the ones that lose back off. Meanwhile S6 -> S7 carried a flat
//! 1.57 of its 10 Mbit/s, and S6's port toward S7 refused ~84 packets a
//! second. The egg 29 claim (#25) read the same hop as interface counters;
//! this one reads the customer.
//!
//! **What is measured.** The `camloss` build of `our_logger` (S11 logs)
//! counts every contract range on its own, up to 48, so the customer is
//! never lost in "unknown" whatever range it is dealt. Each second:
//! - S6: the TCP data packets each customer sent into the network there
//!   (TRAFFIC, class tcp, with and without a sequence number);
//! - S7: the acks its hosts sent back, credited to the customer whose
//!   address they go to (TRAFFIC, class ack);
//! - S7: the bytes in on its port from S6 (LINKS), against the link's
//!   speed (CAPACITY), the port named by LATENCY (`log_views::ifcounters`).
//!
//! **The rule** [user]: some TCP customer entering at S6 has acks under
//! half of its packets sent for at least ~20 seconds, while S6 -> S7 runs
//! well under its capacity. Tuned on worlds/camloss to "under 65% for 12
//! seconds" [claude, as the coordinator advised: 0.6-0.7 for 10-15 s],
//! because the weakest positives sit at ~0.5 (see the constants). The second condition rejects "the link is
//! genuinely full", where every sender loses. In detail:
//! - A second *scores* when both S6's and S7's TRAFFIC for it reached the
//!   log [claude]: a lost report must not read as lost acks.
//! - A customer is a candidate when it sent TCP at S6 and, over the run,
//!   at least `MIN_ACK_SHARE_PCT` of it was acked at S7 [claude]. A
//!   customer at S6 talking to a host elsewhere gets its acks elsewhere,
//!   and would read as losing everything.
//! - A second is *lossy* for a candidate when it sent at least
//!   `MIN_SENT_PKTS` that second, the acks over the `WINDOW_S` seconds
//!   ending there are under `MAX_ACK_PCT` of the packets sent over them,
//!   and S7 took in under `IDLE_PCT` of the link's speed from S6 that
//!   second.
//! - The egg is a candidate with at least `MIN_LOSSY_S` lossy seconds.
//!
//! Only the S6 -> S7 direction is read [claude]: a capacity cut in this
//! simulator cuts both ways, and run 1's 7 -> 6 was idle.
//!
//! Real-network analogue: per-flow delivery ratio from TCP ack counting,
//! as an IPFIX/NetFlow collector (bidirectional flow records, RFC 5103)
//! or a passive TCP monitor (Tstat, a span-port probe) computes it,
//! joined to interface utilisation (SNMP ifInOctets over ifSpeed): one
//! flow losing most of its packets on a hop with room to spare is a
//! per-flow policer or a shallow buffer overrun by a bursty sender, not
//! congestion.

use log_views::{Record, ifcounters, traffic};
use our_logger::{CLASS_ACK, UNNUMBERED_BIT};
use std::collections::{BTreeMap, BTreeSet};

const S6: u8 = 6;
const S7: u8 = 7;
/// Acks over the window under this share of the packets sent [user:
/// "acks under half"; raised to 65 by claude]. Run 1: 33% (39 lossy
/// seconds at 50). worlds/camloss's weakest positives sit near half:
/// run04 at load 1.0 (the cut from 15 s, 36-87 acks of 123 a second) has
/// 0 lossy seconds at 50, 16 at 60, 20 at 65, 21 at 70; run01 at 1.0 has
/// 13 at 50, 38 at 65. The closest near miss, run10 (a 4 s cut), has at
/// most 5 at 65 and 6 at 70; the 10%-loss queue (run06, ~0.92) and the
/// AIMD sender (run09, 0.94-1.00) have none at 70.
const MAX_ACK_PCT: u64 = 65;
/// The window the ratio is taken over, in seconds [claude]: one second's
/// acks swing 32-88 a second in the worlds' 1-packet-queue positives.
const WINDOW_S: u16 = 5;
/// Lossy seconds needed [user: "at least ~20 seconds"; 12 is claude's].
/// Between the closest near miss (run10's 4 s cut: at most 5) and the
/// weakest positive (run04 at load 1.0: 20); run 1 has 39.
const MIN_LOSSY_S: usize = 12;
/// A second counts only if the customer sent at least this many TCP
/// packets in it [claude]: a trickle's ratio is noise. Run 1: 123.
const MIN_SENT_PKTS: u64 = 20;
/// Over the run, at least this share of a candidate's packets are acked
/// at S7 [claude]: run 1's Cam-B 33%; a customer whose peer is elsewhere, 0.
const MIN_ACK_SHARE_PCT: u64 = 10;
/// S6 -> S7 carries under this share of its speed [user: "well under its
/// capacity"; 70 is claude's]. Run 1: 16-21%; the positives 10-20% of
/// the 10 Mbit/s CAPACITY (a planted cut is not in CAPACITY, which is the
/// speed at start). A full link reads 100%: worlds/camloss run07 has
/// 30-36 seconds under 50% acked, all rejected by this alone.
const IDLE_PCT: u64 = 70;

/// customer -> second -> packets of `class` counted at `switch`.
fn per_second_at(records: &[Record], switch: u8, class: u8) -> BTreeMap<u8, BTreeMap<u16, u64>> {
    let mut out: BTreeMap<u8, BTreeMap<u16, u64>> = BTreeMap::new();
    for r in records {
        if let Record::Traffic { switch: s, sec, cells } = r {
            if *s != switch {
                continue;
            }
            for c in cells.iter().filter(|c| c.class & !UNNUMBERED_BIT == class) {
                *out.entry(c.cust).or_default().entry(*sec).or_default() += c.pkts as u64;
            }
        }
    }
    out
}

/// The most lossy seconds any candidate customer had.
fn most_lossy_seconds(records: &[Record]) -> usize {
    lossy_seconds_under(records, MAX_ACK_PCT, IDLE_PCT)
}

/// `most_lossy_seconds` with the ack share and the idle bound given.
fn lossy_seconds_under(records: &[Record], max_ack_pct: u64, idle_pct: u64) -> usize {
    let reported = traffic::reported(records);
    let (Some(at6), Some(at7)) = (reported.get(&S6), reported.get(&S7)) else { return 0 };
    let scored: BTreeSet<u16> = at6.intersection(at7).copied().collect();
    let Some(link) = ifcounters::direction(records, S6, S7) else { return 0 };
    let sent = per_second_at(records, S6, traffic::CLASS_TCP);
    let acks = per_second_at(records, S7, CLASS_ACK);
    let none = BTreeMap::new();
    sent.iter()
        .filter(|&(&cust, _)| cust != 0)
        .map(|(cust, sent)| {
            let acked = acks.get(cust).unwrap_or(&none);
            let get = |m: &BTreeMap<u16, u64>, s: u16| if scored.contains(&s) { m.get(&s).copied().unwrap_or(0) } else { 0 };
            let total_sent: u64 = scored.iter().map(|&s| get(sent, s)).sum();
            let total_acks: u64 = scored.iter().map(|&s| get(acked, s)).sum();
            if total_sent == 0 || total_acks * 100 < total_sent * MIN_ACK_SHARE_PCT {
                return 0;
            }
            scored
                .iter()
                .filter(|&&s| {
                    if get(sent, s) < MIN_SENT_PKTS {
                        return false;
                    }
                    let from = s.saturating_sub(WINDOW_S - 1);
                    let (w_sent, w_acks) = (from..=s).fold((0, 0), |(a, b), t| (a + get(sent, t), b + get(acked, t)));
                    let idle = link.seconds.get(&s).is_some_and(|sec| sec.load_pct(link.kbps) < idle_pct);
                    w_acks * 100 < w_sent * max_ack_pct && idle
                })
                .count()
        })
        .max()
        .unwrap_or(0)
}

fn detect(log: &[u8]) -> bool {
    most_lossy_seconds(&Record::decode(log)) >= MIN_LOSSY_S
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::{Cell, Dropped, PortLatency};

    const LAST_S: u16 = 38;
    const KBPS: u32 = 10_000;
    const S6_PORT: u16 = 2;
    const S7_PORT: u16 = 1;
    const CAM_B: u8 = 9;
    const TCP: u8 = traffic::CLASS_TCP;
    const ACK: u8 = CLASS_ACK;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn mbps(m: f64) -> u32 {
        (m * 1e6 / 8.0) as u32
    }

    /// The 6-7 port speeds and the keepalives that name the ports.
    fn link() -> Vec<Record> {
        let row = |port, neighbour| PortLatency { port, neighbour, count: 10, p1: 550, p50: 560, p99: 8_650 };
        vec![
            Record::Capacity { switch: S6, ports: vec![(0, KBPS), (1, KBPS), (S6_PORT, KBPS), (3, KBPS), (100, KBPS)] },
            Record::Capacity { switch: S7, ports: vec![(0, KBPS), (S7_PORT, KBPS), (2, KBPS), (3, KBPS)] },
            Record::Latency { switch: S6, end_s: 1, ports: vec![row(S6_PORT, S7)] },
            Record::Latency { switch: S7, end_s: 1, ports: vec![row(S7_PORT, S6)] },
        ]
    }

    /// A run: each second, `per_sec(sec)` gives (S6 -> S7 Mbit/s, then
    /// each customer's (cust, TCP sent at S6, acks at S7)).
    fn run(per_sec: impl Fn(u16) -> (f64, Vec<(u8, u16, u16)>)) -> Vec<Record> {
        let mut records = link();
        for sec in 0..=LAST_S {
            let (m, custs) = per_sec(sec);
            let sent = custs.iter().filter(|c| c.1 > 0).map(|&(cust, n, _)| Cell { cust, class: TCP, pkts: n, bytes: n as u32 * 1_000 }).collect();
            let acked = custs.iter().filter(|c| c.2 > 0).map(|&(cust, _, n)| Cell { cust, class: ACK, pkts: n, bytes: n as u32 * 40 }).collect();
            records.push(Record::Traffic { switch: S6, sec, cells: sent });
            records.push(Record::Drops { switch: S6, sec, ports: vec![Dropped { port: S6_PORT, customer: 84, report: 0 }] });
            records.push(Record::Traffic { switch: S7, sec, cells: acked });
            records.push(Record::Links { switch: S7, sec, ports: vec![(S7_PORT, mbps(m))] });
        }
        records
    }

    /// Run 1 as measured: Cam-B 123 sent, 40 acked, 1.57 Mbit/s; Vault-like
    /// customer 3 whole.
    fn run1() -> Vec<Record> {
        run(|_| (1.57, vec![(CAM_B, 123, 40), (3, 100, 100)]))
    }

    #[test]
    fn run1_as_measured_is_the_egg() {
        assert_eq!(most_lossy_seconds(&run1()), 39);
        assert!(detect(&log(&run1())));
    }

    #[test]
    fn a_full_link_is_not_the_egg() {
        let records = run(|_| (9.99, vec![(CAM_B, 123, 40), (3, 100, 60)]));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_responsive_sender_with_small_loss_is_not_the_egg() {
        let records = run(|_| (3.0, vec![(CAM_B, 123, 112), (3, 300, 290)]));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn two_thirds_acked_is_not_lossy() {
        let records = run(|_| (1.57, vec![(CAM_B, 120, 80)]));
        assert_eq!(most_lossy_seconds(&records), 0);
    }

    #[test]
    fn loss_at_another_switch_is_not_the_egg() {
        // A customer entering elsewhere loses 2/3: S6 never counts it, and
        // its acks at S7 are all S7 sees of it.
        let records = run(|_| (1.0, vec![(CAM_B, 123, 120), (5, 0, 40)]));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_customer_whose_peer_is_elsewhere_is_not_the_egg() {
        // Its acks come back at another switch: none at S7.
        let records = run(|_| (1.57, vec![(CAM_B, 123, 0), (3, 100, 100)]));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_short_burst_of_loss_is_not_the_egg() {
        let records = run(|s| (1.57, vec![(CAM_B, 123, if (20..24).contains(&s) { 40 } else { 122 })]));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn loss_from_mid_run_on_for_long_enough_is_the_egg() {
        let records = run(|s| (1.0, vec![(CAM_B, 123, if s >= 15 { 40 } else { 122 })]));
        assert!(most_lossy_seconds(&records) >= MIN_LOSSY_S);
        assert!(detect(&log(&records)));
    }

    #[test]
    fn noisy_acks_averaging_under_half_are_the_egg() {
        // A 1-packet queue: 32-88 acks a second, ~45 on average.
        let records = run(|s| (1.0, vec![(CAM_B, 123, if s % 2 == 0 { 32 } else { 58 })]));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn seconds_whose_s7_report_was_lost_do_not_count_as_lost_acks() {
        let mut records = run(|_| (1.57, vec![(CAM_B, 123, 120)]));
        records.retain(|r| !matches!(r, Record::Traffic { switch: S7, sec, .. } if sec % 3 != 0));
        assert_eq!(most_lossy_seconds(&records), 0);
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let full = log(&run1());
        assert!(!detect(&full[..full.len() / 8]));
        assert!(!detect(&full[..7]));
    }

    #[test]
    fn without_the_links_speed_it_says_no() {
        let mut records = run1();
        records.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn truth_run_1_is_the_egg() {
        // S7 logged everything there; Cam-B was tracked (c9).
        let records = Record::decode(include_bytes!("../../../../submissions/run1/team.log"));
        let n = most_lossy_seconds(&records);
        eprintln!("truth run 1: {n} lossy seconds");
        assert!(n >= MIN_LOSSY_S, "{n}");
    }
}
