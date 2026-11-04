//! # egg23_scanner — practice egg 23, the scanner
//!
//! One host reaches fifty or more addresses in another customer's range
//! within five seconds. The near misses are many packets to a few
//! addresses, and fifty addresses spread over the whole run.
//!
//! `our_logger` sees each new (source, destination) pair twice:
//!
//! - **counted:** the data plane counts it for the source's customer
//!   (TRAFFIC class 4). Exact, but per customer, with no addresses.
//! - **sampled:** it punts the pair, and the controller writes the
//!   addresses (PAIRS). Per host, but punts share the switch's 80 events/s
//!   budget, so a busy switch loses some, and a backlog delays the rest by
//!   up to a second.
//!
//! As with sFlow, the counter gives how many and the samples say whose:
//! a host's fan-out in a window is its customer's exact count of new
//! connections, times the host's share of that customer's sampled pairs
//! (its distinct destinations outside its own range). With nothing lost
//! that is just the sampled count; with punts lost it gets them back.
//! A scan is a fan-out of at least `SCAN_MIN_DESTS` in a window.

use log_views::{Record, connections, customers};
use std::collections::{BTreeMap, BTreeSet};

/// A 5 s span that starts partway through a second touches 6 seconds.
const WINDOW_S: u16 = 6;
/// A punt behind a backlog reaches the controller up to this late, so its
/// PAIRS second can trail the counter's.
const PUNT_LAG_S: u16 = 1;
/// Halfway between what the near misses and slow scans reach and the
/// egg's 50. Measured (TRAFFIC class 4 over 6 s): every scan 50; 50
/// addresses over 8 s 37 to 40; the near misses 3 and 9. Below 50 also
/// leaves room for a few pairs hidden by a collision in the pair register,
/// which neither the counter nor the punt sees.
const SCAN_MIN_DESTS: u64 = 45;

fn detect(log: &[u8]) -> bool {
    let records = log_views::decode(log);
    let ranges = customers::ranges(&records);
    let owner = |addr| customers::owner(&ranges, addr).unwrap_or(0);
    let pairs = connections::pairs(&records);
    let counted = connections::new_per_second(&records);

    // Sampled alone: a host's distinct outward destinations in any window.
    // This stands if the counters are missing; it can only undercount.
    let outward: Vec<connections::Pair> = pairs.iter().copied().filter(|p| owner(p.dst) != owner(p.src)).collect();
    if connections::busiest_window(&outward, WINDOW_S).values().any(|&d| d as u64 >= SCAN_MIN_DESTS) {
        return true;
    }

    // Counted, shared out by the samples. Each window starts at a second
    // the customer opened something.
    counted.keys().any(|&(cust, start)| {
        let end = u32::from(start) + u32::from(WINDOW_S);
        let n: u64 = (start..).take_while(|&s| u32::from(s) < end).map(|s| counted.get(&(cust, s)).copied().unwrap_or(0)).sum();
        if n < SCAN_MIN_DESTS {
            return false;
        }
        // This customer's sampled pairs over the same seconds, a punt's lag
        // later at the end.
        let sampled: BTreeSet<(u32, u32)> = pairs
            .iter()
            .filter(|p| owner(p.src) == cust && p.sec >= start && u32::from(p.sec) < end + u32::from(PUNT_LAG_S))
            .map(|p| (p.src, p.dst))
            .collect();
        // host -> its distinct destinations outside its own range.
        let by_host = sampled.iter().filter(|&&(src, dst)| owner(dst) != owner(src)).fold(BTreeMap::new(), |mut m, &(src, _)| {
            *m.entry(src).or_insert(0u64) += 1;
            m
        });
        let top = by_host.values().copied().max().unwrap_or(0);
        // n * top / sampled >= SCAN_MIN_DESTS, without dividing.
        top > 0 && n * top >= SCAN_MIN_DESTS * sampled.len() as u64
    })
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::Cell;
    use our_logger::CLASS_NEW;

    const HOME: u32 = 0x0a21_b200; // 10.33.178.0/24, the scanner's own range
    const AWAY: u32 = 0x0a06_7e00; // 10.6.126.0/24, another customer's
    const SCANNER: u32 = HOME + 7;
    /// The scanner's customer, as TRAFFIC numbers it (row 1 of CUSTOMERS).
    const HOME_CUST: u8 = 2;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn customers() -> Record {
        Record::Customers(vec![(AWAY, 24), (HOME, 24)])
    }

    /// One PAIRS record per second, from `src` to each destination in
    /// that second's slice.
    fn reaching_from(src: u32, base: u32, per_sec: usize, from_sec: u16, count: u32) -> Vec<Record> {
        let dests: Vec<u32> = (1..=count).map(|host| base + host).collect();
        dests
            .chunks(per_sec)
            .zip(from_sec..)
            .map(|(chunk, sec)| Record::Pairs { switch: 3, sec, pairs: chunk.iter().map(|&dst| (src, dst)).collect() })
            .collect()
    }

    fn reaching(base: u32, per_sec: usize, from_sec: u16, count: u32) -> Vec<Record> {
        reaching_from(SCANNER, base, per_sec, from_sec, count)
    }

    /// The data plane's count of new connections for `cust`, `per_sec[k]`
    /// in second `from_sec + k`.
    fn counted(cust: u8, from_sec: u16, per_sec: &[u16]) -> Vec<Record> {
        per_sec
            .iter()
            .zip(from_sec..)
            .map(|(&pkts, sec)| Record::Traffic { switch: 3, sec, cells: vec![Cell { cust, class: CLASS_NEW, pkts, bytes: 0 }] })
            .collect()
    }

    #[test]
    fn fifty_addresses_in_4_s_is_the_egg() {
        let link_down = Record::Link { silent: true, switch: 1, neighbour: 2, port: 1, at_ms: 9_000 };
        let records = [vec![customers(), link_down], reaching(AWAY, 13, 20, 50)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn many_packets_to_a_few_addresses_is_not_the_egg() {
        let records = [vec![customers()], (20..25).flat_map(|sec| reaching(AWAY, 3, sec, 3)).collect()].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn fifty_addresses_spread_over_the_run_is_not_the_egg() {
        let records = [vec![customers()], reaching(AWAY, 2, 0, 50)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn fifty_addresses_in_its_own_range_is_not_the_egg() {
        let records = [vec![customers()], reaching(HOME + 100, 13, 20, 50)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }

    #[test]
    fn the_counter_makes_up_punts_lost_to_the_budget() {
        // 40 of 50 pairs sampled, a second late; the counter has all 50.
        let records = [vec![customers()], counted(HOME_CUST, 20, &[13, 13, 13, 11]), reaching(AWAY, 10, 21, 40)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_slow_scan_stays_below_with_the_counter() {
        // 50 addresses over 8 s, ~6 a second: at most 38 in any 6 s.
        let per_sec = [6, 6, 7, 6, 6, 7, 6, 6];
        let records = [vec![customers()], counted(HOME_CUST, 20, &per_sec), reaching(AWAY, 6, 20, 50)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn the_counter_is_not_credited_to_a_host_with_a_small_share() {
        // The customer opens 50, but the samples show ten hosts with five
        // destinations each: no one host scanned.
        let hosts: Vec<Record> = (0..10).flat_map(|h| reaching_from(HOME + 10 + h, AWAY + 5 * h, 5, 20, 5)).collect();
        let records = [vec![customers()], counted(HOME_CUST, 20, &[50]), hosts].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_counter_with_no_samples_is_not_the_egg() {
        let records = [vec![customers()], counted(HOME_CUST, 20, &[13, 13, 13, 11])].concat();
        assert!(!detect(&log(&records)));
    }
}
