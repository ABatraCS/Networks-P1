//! # egg21_broken_link — practice egg 21, the broken link
//!
//! Partway through, link 1-2 goes down and stays down. `our_logger` writes
//! `SILENT` when a port has heard no keepalive for a second and `HEARD`
//! when it speaks again, so the egg is both ends of 1-2 silent when the log
//! ends. The near misses fail one half of that: another link goes down, or
//! 1-2 goes down and is heard again.

use log_views::{Record, links};

fn detect(log: &[u8]) -> bool {
    links::down_at_end(&Record::decode(log), 1, 2)
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn link(silent: bool, switch: u8, neighbour: u8, at_ms: u32) -> Record {
        Record::Link { silent, switch, neighbour, port: 1, at_ms }
    }

    /// What every run's log holds around the link records.
    fn background() -> Vec<Record> {
        vec![
            Record::Customers(vec![(0x0a21_b200, 24)]),
            Record::Pairs { switch: 0, sec: 3, pairs: vec![(0x0a21_b201, 0x0a21_c201)] },
            Record::Capacity { switch: 1, ports: vec![(1, 10_000)] },
        ]
    }

    #[test]
    fn link_1_2_down_for_good_is_the_egg() {
        let records = [background(), vec![link(true, 1, 2, 16_000), link(true, 2, 1, 16_000)], background()].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn no_link_down_is_not_the_egg() {
        assert!(!detect(&log(&background())));
    }

    #[test]
    fn another_link_down_is_not_the_egg() {
        let records = [background(), vec![link(true, 3, 4, 16_000), link(true, 4, 3, 16_000)]].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn link_1_2_down_and_back_is_not_the_egg() {
        let down_and_back =
            vec![link(true, 1, 2, 16_000), link(true, 2, 1, 16_000), link(false, 1, 2, 21_000), link(false, 2, 1, 21_000)];
        assert!(!detect(&log(&[background(), down_and_back].concat())));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
