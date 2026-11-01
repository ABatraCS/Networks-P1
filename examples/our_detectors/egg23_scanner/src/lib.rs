//! # egg23_scanner — practice egg 23, the scanner
//!
//! One host reaches fifty or more addresses in another customer's range
//! within five seconds. `our_logger` writes each new source-destination
//! pair as a PAIRS record, stamped with its second, so the egg is a source
//! with many distinct destinations outside its own range in a few
//! consecutive seconds. The near misses are many packets to a few
//! addresses, and fifty addresses spread over the whole run.

use log_views::{Record, connections, customers};

/// A 5 s span that starts partway through a second touches 6 seconds.
const SCAN_WINDOW_S: u16 = 6;
/// Below the egg's 50 to absorb punts lost to the budget and collisions
/// in the pair register; the near misses reach 3 and about 8.
const SCAN_MIN_DESTS: usize = 40;

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let ranges = customers::ranges(&records);
    let outward: Vec<connections::Pair> = connections::pairs(&records)
        .into_iter()
        .filter(|pair| customers::owner(&ranges, pair.dst) != customers::owner(&ranges, pair.src))
        .collect();
    connections::busiest_window(&outward, SCAN_WINDOW_S).values().any(|&dests| dests >= SCAN_MIN_DESTS)
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: u32 = 0x0a21_b200; // 10.33.178.0/24, the scanner's own range
    const AWAY: u32 = 0x0a06_7e00; // 10.6.126.0/24, another customer's
    const SCANNER: u32 = HOME + 7;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn customers() -> Record {
        Record::Customers(vec![(AWAY, 24), (HOME, 24)])
    }

    /// One PAIRS record per second, from `SCANNER` to each destination in
    /// that second's slice.
    fn reaching(base: u32, per_sec: usize, from_sec: u16, count: u32) -> Vec<Record> {
        let dests: Vec<u32> = (1..=count).map(|host| base + host).collect();
        dests
            .chunks(per_sec)
            .zip(from_sec..)
            .map(|(chunk, sec)| Record::Pairs { switch: 3, sec, pairs: chunk.iter().map(|&dst| (SCANNER, dst)).collect() })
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
}
