//! Link load: the `LINKS` record, bytes in on each switch port per second.

use our_logger::Record;
use std::collections::BTreeMap;

/// (switch, port) -> second -> bytes in, reports left out. A second whose
/// record was lost is absent, not zero.
pub fn per_port(records: &[Record]) -> BTreeMap<(u8, u16), BTreeMap<u16, u32>> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Links { switch, sec, ports } => Some(ports.iter().map(move |&(port, bytes)| (*switch, port, *sec, bytes))),
            _ => None,
        })
        .flatten()
        .fold(BTreeMap::new(), |mut load: BTreeMap<(u8, u16), BTreeMap<u16, u32>>, (switch, port, sec, bytes)| {
            load.entry((switch, port)).or_default().insert(sec, bytes);
            load
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_port_files_each_seconds_bytes_under_its_switch_and_port() {
        let records = [
            Record::Links { switch: 2, sec: 4, ports: vec![(0, 1_000), (1, 0)] },
            Record::Links { switch: 2, sec: 5, ports: vec![(0, 3_000)] },
            Record::Links { switch: 7, sec: 4, ports: vec![(0, 9)] },
        ];
        let expected = BTreeMap::from([
            ((2, 0), BTreeMap::from([(4, 1_000), (5, 3_000)])),
            ((2, 1), BTreeMap::from([(4, 0)])),
            ((7, 0), BTreeMap::from([(4, 9)])),
        ]);
        assert_eq!(per_port(&records), expected);
    }

    #[test]
    fn per_port_is_empty_without_a_links_record() {
        assert_eq!(per_port(&[Record::Customers(vec![])]), BTreeMap::new());
    }
}
