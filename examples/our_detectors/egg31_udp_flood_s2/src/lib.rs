//! # egg31_udp_flood_s2 — a flood of small UDP packets into the network at S2
//!
//! Our own name for an egg seen in truth run 1: UDP entering at S2 from
//! sources outside the 15 tracked ranges jumped from ~275 to ~2,275
//! pkt/s for exactly 15 s (15-29 s), at ~79 B a packet against the usual
//! ~190 B. No burst of new connections came with it. The near misses we
//! test against: steady high UDP at S2 all run, the same flood entering at
//! another switch, a 2 s burst at S2, and TCP bulk at S2.
//!
//! **What is measured.** Each second, S2 logs what entered the network on
//! its host ports, per customer and class (ingress TRAFFIC). Only the
//! `traffic` build of `our_logger` is this small: S3 logs, and only S2
//! and S8 send. The detector sums S2's UDP over every customer, tracked or
//! not: who sends the flood is not known, and ranges may be dealt out
//! afresh, so a sender that was "unknown" in run 1 can be tracked in
//! another run.
//!
//! **The rule.** S2's baseline is its `BASE_PCT`th-percentile second by
//! UDP packets, over the seconds S2 reported. A flood second carries at
//! least `RATIO` times the baseline's packets and at least `MIN_EXCESS`
//! more, and its packets above the baseline average at most `SMALL_B`
//! bytes. The egg is `MIN_RUN` such seconds in a row. A second whose
//! report never reached the log is skipped: it neither counts nor breaks
//! the run.
//!
//! Real-network analogue: per-port, per-protocol ingress counters at the
//! access switch (SNMP ifInUcastPkts, or IPFIX by protocol), polled every
//! second, with a volumetric DDoS alarm on a rate several times the port's
//! own baseline for several seconds, as flow-based DDoS detectors (e.g.
//! FastNetMon) do.

use log_views::traffic::{self, CLASS_UDP, Usage};
use log_views::Record;
use std::collections::BTreeMap;

const S2: u8 = 2;
/// The baseline is this percentile of S2's seconds by UDP packets [claude].
/// Not the median: a flood longer than half the log (a hidden seed may
/// run one longer than 15 s) would become its own baseline. The 25th
/// stays on the background while the flood is under 3/4 of the log.
const BASE_PCT: usize = 25;
/// A flood second carries at least this many times the baseline's UDP
/// packets [user: "several times its own baseline"; 2 is claude's, after
/// the worlds]. Truth run 1: 6.8x (344 to 2,345 pkt/s, every customer).
/// worlds/traffic, whose S2 background is heavier (619 pkt/s at 1.0) and
/// whose flood scales with load: the observed flood 4.2x, the half-rate
/// flood (run05) 2.6x, at every load. Every near miss reads 1.0x over
/// any 5 s at S2. 2x leaves 1.3x below the weakest positive and 2x above
/// the near misses. First 3x, which missed run05.
const RATIO: u64 = 2;
/// ... and at least this many packets a second above it [claude], so a
/// near-idle S2 doubling a trickle is not a flood. Truth run 1: ~2,000;
/// the worlds' weakest flood (run05 at 1.0) 999; near misses ~0 over
/// any 5 s.
const MIN_EXCESS: u64 = 500;
/// The packets above the baseline average at most this many bytes
/// [user: "with small packets"; 500 is claude's]. Run 1: ~64 B, and the
/// background's UDP ~190 B. None of the four near misses needs it; it
/// keeps a bulk UDP stream (~1,000 B packets) from counting.
const SMALL_B: u64 = 500;
/// The egg is this many flood seconds in a row [claude]. Run 1: 15; the
/// worlds' shortest flood (run04) 8. A 2 s burst (run11) covers at most
/// 3 whole or part seconds.
const MIN_RUN: usize = 5;
/// Fewer seconds than this from S2 is too little to know its baseline.
const MIN_SECONDS: usize = 10;

/// S2's UDP each second it reported: (packets, bytes), every customer
/// together. A reported second with no UDP is (0, 0).
fn s2_udp(records: &[Record]) -> BTreeMap<u16, (u64, u64)> {
    let mine: Vec<Record> = records.iter().filter(|r| matches!(r, Record::Traffic { switch: S2, .. })).cloned().collect();
    let per_cust = traffic::per_second(&mine);
    let Some(secs) = traffic::reported(&mine).remove(&S2) else { return BTreeMap::new() };
    secs.into_iter()
        .map(|sec| {
            let udp = |u: &Usage| (u.pkts[CLASS_UDP as usize], u.bytes[CLASS_UDP as usize]);
            let sum = per_cust.values().filter_map(|s| s.get(&sec)).map(udp).fold((0, 0), |(p, b), (dp, db)| (p + dp, b + db));
            (sec, sum)
        })
        .collect()
}

/// Whether `now` is a flood second against the baseline second `base`.
fn flood(now: (u64, u64), base: (u64, u64)) -> bool {
    let (pkts, bytes) = now;
    let excess = pkts.saturating_sub(base.0);
    excess >= MIN_EXCESS && pkts >= RATIO * base.0 && bytes.saturating_sub(base.1) <= SMALL_B * excess
}

fn detect(log: &[u8]) -> bool {
    let udp = s2_udp(&log_views::decode(log));
    if udp.len() < MIN_SECONDS {
        return false;
    }
    let mut by_pkts: Vec<(u64, u64)> = udp.values().copied().collect();
    by_pkts.sort_unstable();
    let base = by_pkts[(by_pkts.len() * BASE_PCT / 100).min(by_pkts.len() - 1)];
    let mut run = 0;
    for &now in udp.values() {
        run = if flood(now, base) { run + 1 } else { 0 };
        if run >= MIN_RUN {
            return true;
        }
    }
    false
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::Cell;
    use log_views::traffic::CLASS_TCP;

    const UDP: u8 = CLASS_UDP;
    const TCP: u8 = CLASS_TCP;
    const LAST_S: u16 = 38;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn cell(cust: u8, class: u8, pkts: u64, size: u64) -> Cell {
        Cell { cust, class, pkts: pkts as u16, bytes: (pkts * size) as u32 }
    }

    /// Run 1's S2 background: unknown UDP 275 pkt/s of 190 B, a tracked
    /// UDP customer at 69 of 200, unknown TCP at 73 of 205, Jane Street's
    /// TCP at 350 of 100.
    fn background() -> Vec<Cell> {
        vec![cell(0, TCP, 73, 205), cell(0, UDP, 275, 190), cell(1, UDP, 69, 200), cell(15, TCP, 350, 100)]
    }

    /// TRAFFIC at `switch` every second 0..=38: the background, plus
    /// `extra(sec)`.
    fn seconds(switch: u8, extra: impl Fn(u16) -> Vec<Cell>) -> Vec<Record> {
        (0..=LAST_S).map(|sec| Record::Traffic { switch, sec, cells: [background(), extra(sec)].concat() }).collect()
    }

    /// `n` UDP packets of `size` B from no range, in seconds `from..to`.
    fn udp(from: u16, to: u16, n: u64, size: u64) -> impl Fn(u16) -> Vec<Cell> {
        move |sec| if (from..to).contains(&sec) { vec![cell(0, UDP, n, size)] } else { vec![] }
    }

    #[test]
    fn run_1s_flood_is_the_egg() {
        // 2,000 more UDP packets of 64 B a second for 15 s, at S2.
        assert!(detect(&log(&seconds(S2, udp(15, 30, 2_000, 64)))));
    }

    #[test]
    fn the_flood_shows_whichever_customer_it_comes_from() {
        // From a tracked range instead of "unknown".
        let tracked = |sec| if (15..30).contains(&sec) { vec![cell(4, UDP, 2_000, 64)] } else { vec![] };
        assert!(detect(&log(&seconds(S2, tracked))));
    }

    #[test]
    fn a_longer_or_later_flood_is_the_egg() {
        assert!(detect(&log(&seconds(S2, udp(5, 30, 2_000, 64)))), "25 s");
        assert!(detect(&log(&seconds(S2, udp(31, 39, 2_000, 64)))), "8 s at the end");
    }

    #[test]
    fn the_flood_at_load_one_and_a_half_is_the_egg() {
        // The background 1.5x, the flood not.
        let records: Vec<Record> = seconds(S2, udp(15, 30, 2_000, 64))
            .into_iter()
            .map(|r| match r {
                Record::Traffic { switch, sec, cells } => {
                    let cells = cells.into_iter().map(|c| if (15..30).contains(&sec) && c.pkts == 2_000 { c } else { Cell { pkts: c.pkts * 3 / 2, bytes: c.bytes * 3 / 2, ..c } }).collect();
                    Record::Traffic { switch, sec, cells }
                }
                r => r,
            })
            .collect();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_half_rate_flood_is_the_egg() {
        // worlds/traffic run05: 1,000 more of 64 B on a 619 pkt/s background.
        let records: Vec<Record> = (0..=LAST_S)
            .map(|sec| {
                let mut cells = vec![cell(0, UDP, 619, 190)];
                if (15..30).contains(&sec) {
                    cells.push(cell(0, UDP, 1_000, 64));
                }
                Record::Traffic { switch: S2, sec, cells }
            })
            .collect();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn the_background_alone_is_not_the_egg() {
        assert!(!detect(&log(&seconds(S2, |_| vec![]))));
    }

    #[test]
    fn steady_high_udp_all_run_is_not_the_egg() {
        assert!(!detect(&log(&seconds(S2, udp(0, 39, 2_000, 64)))));
    }

    #[test]
    fn the_same_flood_at_another_switch_is_not_the_egg() {
        let records = [seconds(S2, |_| vec![]), seconds(8, udp(15, 30, 2_000, 64))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_two_second_burst_is_not_the_egg() {
        // Straddling three seconds at most.
        let burst = |sec| match sec {
            15 => vec![cell(0, UDP, 1_000, 64)],
            16 => vec![cell(0, UDP, 2_000, 64)],
            17 => vec![cell(0, UDP, 1_000, 64)],
            _ => vec![],
        };
        assert!(!detect(&log(&seconds(S2, burst))));
    }

    #[test]
    fn tcp_bulk_at_s2_is_not_the_egg() {
        let bulk = |sec| if (15..30).contains(&sec) { vec![cell(0, TCP, 1_200, 1_000)] } else { vec![] };
        assert!(!detect(&log(&seconds(S2, bulk))));
    }

    #[test]
    fn a_bulk_udp_stream_of_big_packets_is_not_the_egg() {
        assert!(!detect(&log(&seconds(S2, udp(15, 30, 1_000, 1_000)))));
    }

    #[test]
    fn a_small_rise_is_not_the_egg() {
        // 350 more on 344 (2x), and 400 more on 50 (9x): too few packets.
        assert!(!detect(&log(&seconds(S2, udp(15, 30, 350, 64)))));
        let quiet = |sec| {
            let mut c = vec![cell(0, UDP, 50, 100)];
            if (15..30).contains(&sec) {
                c.push(cell(0, UDP, 400, 64));
            }
            c
        };
        let records: Vec<Record> = (0..=LAST_S).map(|sec| Record::Traffic { switch: S2, sec, cells: quiet(sec) }).collect();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_lost_second_does_not_break_the_flood() {
        let mut records = seconds(S2, udp(15, 21, 2_000, 64));
        records.retain(|r| !matches!(r, Record::Traffic { sec: 18, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_quiet_second_breaks_the_flood() {
        // 15-18 and 20-23: two runs of four.
        let gapped = |sec| if (15..19).contains(&sec) || (20..24).contains(&sec) { vec![cell(0, UDP, 2_000, 64)] } else { vec![] };
        assert!(!detect(&log(&seconds(S2, gapped))));
    }

    #[test]
    fn a_log_cut_short_or_empty_is_not_the_egg() {
        let mut records = seconds(S2, udp(5, 30, 2_000, 64));
        records.retain(|r| matches!(r, Record::Traffic { sec: ..9, .. }));
        assert!(!detect(&log(&records)), "9 seconds");
        assert!(!detect(&[]));
        // Cut 3 bytes into second 19: seconds 15-18 whole, four flood
        // seconds, and the cut record dropped rather than misread.
        let records = seconds(S2, udp(15, 30, 2_000, 64));
        let mut cut = log(&records[..19]);
        cut.extend_from_slice(&records[19].encode()[..3]);
        assert!(!detect(&cut), "cut mid-flood");
        cut.extend_from_slice(&records[19].encode()[3..]);
        assert!(detect(&cut), "and with second 19 whole, five");
    }
}
