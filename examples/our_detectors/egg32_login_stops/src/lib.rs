//! # egg32_login_stops — the second Login, at S8, stops sending for good
//!
//! Our own name for an egg seen in truth run 1: the second Login
//! (10.11.92.0/24, at S8) sent TCP at 25 pkt/s of 100 B, then stopped at
//! 18 s and never sent again. The near misses we test against: Login
//! pausing 8 s and resuming, another S8 customer stopping, Login slowing
//! without stopping, and Sync's late start (10.23.92.0/24 at S1, silent
//! until 19 s).
//!
//! **What is measured.** Each second, S8 logs what entered the network on
//! its host ports, per customer and class (ingress TRAFFIC). Only the
//! `traffic` build of `our_logger` is this small: S3 logs, and only S2
//! and S8 send. That build counts 10.11.92.0/24 as a customer of its own
//! (`TRAFFIC_PINNED`): the second Login is not in the contract, so
//! otherwise it is only "unknown".
//!
//! **Which counter is Login.** The customer whose CUSTOMERS range holds
//! 10.11.92.0, if that customer sent TCP at S8. Otherwise S8's "unknown"
//! customer (sources in no range): where Login is in a log without the
//! pin (truth run 1's), or if a hidden run deals 10.11.92.0/24 to someone
//! else and Login another range. In run 1 nothing else sent from S8.
//! **[user]** by prefix; the fallback is **[claude]**'s.
//!
//! **The rule.** A second Login sent no TCP data packet is silent (a
//! stopped sender sends nothing; a slowed one still sends). Only seconds
//! whose S8 TRAFFIC reached the log count; a lost one is unknown. The egg
//! is Login sending TCP in at least `MIN_ACTIVE` seconds, then silent in
//! every reported second from its last send to the end of the log, at
//! least `MIN_TAIL` of them.
//!
//! Real-network analogue: a per-prefix ingress counter at the access
//! switch (an ACL counter, or IPFIX aggregated by source prefix) with a
//! "customer gone quiet" alarm: a flow-inactivity timeout that fires on
//! a prefix that sent nothing for N seconds, as an ISP's NOC watches an
//! enterprise uplink.

use log_views::traffic::{self, CLASS_TCP};
use log_views::{Record, customers};
use std::collections::BTreeSet;

const S8: u8 = 8;
/// The second Login's range in truth run 1, 10.11.92.0/24.
const LOGIN: u32 = 0x0a0b_5c00;
/// Login sent in at least this many seconds before it stopped [claude]: a
/// customer that never really sent did not stop. Run 1: 18; the worlds'
/// earliest stop (run07, 10 s) 10.
const MIN_ACTIVE: usize = 5;
/// ... and was silent in at least this many reported seconds, to the
/// end of the log [claude, after the worlds; first 10]. Truth run 1: 21
/// (18-38 s). worlds/traffic: the latest stop (run08, at 30 s) 9; every
/// near miss 0, since each one sends again before the log ends (the
/// pause resumes, the slowed Login still sends, the late starter sends
/// to the end). 5 sits midway. The cost: an 8 s pause beginning after
/// ~33 s runs past the log's end and would read as a stop; the worlds
/// have none, and Login sends all run in run 1 apart from the egg.
const MIN_TAIL: usize = 5;

/// The seconds S8's TRAFFIC reached the log, and those in which Login
/// sent TCP there.
fn login_at_s8(records: &[Record]) -> (BTreeSet<u16>, BTreeSet<u16>) {
    let mine: Vec<Record> = records.iter().filter(|r| matches!(r, Record::Traffic { switch: S8, .. })).cloned().collect();
    let reported = traffic::reported(&mine).remove(&S8).unwrap_or_default();
    let per_cust = traffic::per_second(&mine);
    let sent = |cust: u8| -> BTreeSet<u16> {
        per_cust.get(&cust).map(|s| s.iter().filter(|(_, u)| u.pkts[CLASS_TCP as usize] > 0).map(|(&sec, _)| sec).collect()).unwrap_or_default()
    };
    let pinned = customers::owner(&customers::ranges(records), LOGIN).map(sent).filter(|s| !s.is_empty());
    (reported, pinned.unwrap_or_else(|| sent(0)))
}

fn detect(log: &[u8]) -> bool {
    let (reported, sent) = login_at_s8(&Record::decode(log));
    let Some(&last_sent) = sent.last() else { return false };
    let tail = reported.range(last_sent + 1..).count();
    sent.len() >= MIN_ACTIVE && tail >= MIN_TAIL
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::Cell;
    use log_views::traffic::CLASS_UDP;

    /// Our_logger's TRAFFIC class bits: no sequence number, and an ack.
    const UNNUMBERED: u8 = 0x80;
    const ACK: u8 = 3;

    const TCP: u8 = CLASS_TCP;
    const LAST_S: u16 = 38;
    /// The pinned build's CUSTOMERS: Login first, then the contract.
    const PINNED: [(u32, u8); 3] = [(LOGIN, 24), (0x0a03_a400, 24), (0x0a16_3b00, 24)];
    /// Truth run 1's: no Login range.
    const UNPINNED: [(u32, u8); 2] = [(0x0a03_a400, 24), (0x0a16_3b00, 24)];

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// Login's 25 TCP packets of 100 B, every one unnumbered, as run 1
    /// logged them.
    fn login(cust: u8) -> Cell {
        Cell { cust, class: TCP | UNNUMBERED, pkts: 25, bytes: 2_500 }
    }

    /// S8's acks for others, every second (run 1: Netflix, Netflix live,
    /// Login 1).
    fn acks() -> Vec<Cell> {
        vec![Cell { cust: 2, class: ACK, pkts: 325, bytes: 13_000 }, Cell { cust: 0, class: ACK, pkts: 37, bytes: 1_480 }]
    }

    /// CUSTOMERS, then S8's TRAFFIC each second 0..=38 with the acks and
    /// `extra(sec)`.
    fn run(ranges: &[(u32, u8)], extra: impl Fn(u16) -> Vec<Cell>) -> Vec<Record> {
        let traffic = (0..=LAST_S).map(|sec| Record::Traffic { switch: S8, sec, cells: [acks(), extra(sec)].concat() });
        std::iter::once(Record::Customers(ranges.to_vec())).chain(traffic).collect()
    }

    /// Login (customer `cust`) sending in the seconds `on` holds.
    fn sends(cust: u8, on: impl Fn(u16) -> bool) -> impl Fn(u16) -> Vec<Cell> {
        move |sec| if on(sec) { vec![login(cust)] } else { vec![] }
    }

    #[test]
    fn login_stopping_at_18_s_is_the_egg() {
        assert!(detect(&log(&run(&PINNED, sends(1, |s| s < 18)))));
    }

    #[test]
    fn run_1s_log_without_the_pin_is_the_egg() {
        // Login is "unknown" there.
        assert!(detect(&log(&run(&UNPINNED, sends(0, |s| s < 18)))));
    }

    #[test]
    fn an_earlier_or_later_stop_is_the_egg() {
        assert!(detect(&log(&run(&PINNED, sends(1, |s| s < 8)))));
        // worlds/traffic run08: the last packet at 29 s, 9 silent seconds.
        assert!(detect(&log(&run(&PINNED, sends(1, |s| s < 30)))));
        // The edge: 5 silent seconds, 34-38.
        assert!(detect(&log(&run(&PINNED, sends(1, |s| s < 34)))));
    }

    #[test]
    fn login_sending_all_run_is_not_the_egg() {
        assert!(!detect(&log(&run(&PINNED, sends(1, |_| true)))));
    }

    #[test]
    fn login_pausing_8_s_and_resuming_is_not_the_egg() {
        assert!(!detect(&log(&run(&PINNED, sends(1, |s| !(18..26).contains(&s))))));
        // Late: from 35 s to past the log's end, 4 silent seconds.
        assert!(!detect(&log(&run(&PINNED, sends(1, |s| s < 35)))));
    }

    #[test]
    fn login_slowing_is_not_the_egg() {
        let slows = |sec| vec![Cell { pkts: if sec < 18 { 25 } else { 2 }, bytes: if sec < 18 { 2_500 } else { 200 }, ..login(1) }];
        assert!(!detect(&log(&run(&PINNED, slows))));
    }

    #[test]
    fn another_s8_customer_stopping_is_not_the_egg() {
        // A tracked one, and an untracked one, while Login goes on.
        let other = |cust: u8| move |sec| {
            let mut c = vec![login(1)];
            if sec < 18 {
                c.push(Cell { cust, class: TCP, pkts: 25, bytes: 2_500 });
            }
            c
        };
        assert!(!detect(&log(&run(&PINNED, other(3)))));
        assert!(!detect(&log(&run(&PINNED, other(0)))));
    }

    #[test]
    fn another_s8_customer_stopping_is_not_the_egg_without_the_pin_either() {
        // Login unknown and going on; another unknown sender stops.
        let other = |sec| {
            let mut c = vec![login(0)];
            if sec < 18 {
                c.push(Cell { cust: 0, class: TCP, pkts: 40, bytes: 40_000 });
            }
            c
        };
        assert!(!detect(&log(&run(&UNPINNED, other))));
    }

    #[test]
    fn a_late_start_is_not_the_egg() {
        // Silent until 19 s, then sending: Sync's shape, at S8.
        assert!(!detect(&log(&run(&PINNED, sends(1, |s| s >= 19)))));
        assert!(!detect(&log(&run(&UNPINNED, sends(0, |s| s == 0 || s >= 19)))));
    }

    #[test]
    fn login_stopping_at_another_switch_is_not_seen() {
        let elsewhere: Vec<Record> = run(&PINNED, sends(1, |s| s < 18))
            .into_iter()
            .map(|r| if let Record::Traffic { sec, cells, .. } = r { Record::Traffic { switch: 1, sec, cells } } else { r })
            .collect();
        assert!(!detect(&log(&elsewhere)));
    }

    #[test]
    fn udp_from_logins_range_is_not_login_sending() {
        // Login stops its TCP at 18; UDP from its range goes on.
        let udp = |sec| {
            let mut c = vec![Cell { cust: 1, class: CLASS_UDP, pkts: 5, bytes: 500 }];
            if sec < 18 {
                c.push(login(1));
            }
            c
        };
        assert!(detect(&log(&run(&PINNED, udp))));
    }

    #[test]
    fn lost_seconds_are_unknown_not_silent() {
        // Login stops at 18, but S8's reports from 22 on never arrived:
        // 4 silent seconds known.
        let mut records = run(&PINNED, sends(1, |s| s < 18));
        records.retain(|r| !matches!(r, Record::Traffic { sec: 22.., .. }));
        assert!(!detect(&log(&records)));
        // A lost second mid-tail is skipped.
        let mut records = run(&PINNED, sends(1, |s| s < 18));
        records.retain(|r| !matches!(r, Record::Traffic { sec: 20 | 30, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_pinned_range_that_sent_nothing_at_s8_falls_back_to_unknown() {
        // 10.11.92.0/24 dealt to someone elsewhere; Login unknown.
        assert!(detect(&log(&run(&PINNED, sends(0, |s| s < 18)))));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        assert!(!detect(&log(&[Record::Customers(PINNED.to_vec())])));
        let records = run(&PINNED, sends(1, |s| s < 18));
        assert!(!detect(&log(&records[..20])), "the log ends at 18 s");
    }
}
