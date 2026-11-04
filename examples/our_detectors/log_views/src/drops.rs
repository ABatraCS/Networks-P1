//! Refused packets: the `DROPS` record, per egress port per second.

use our_logger::{Dropped, Record};
use std::collections::BTreeMap;

/// (switch, port) -> second -> what that port refused. Seconds with no
/// drops are absent.
pub fn per_port(records: &[Record]) -> BTreeMap<(u8, u16), BTreeMap<u16, Dropped>> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Drops { switch, sec, ports } => Some(ports.iter().map(move |&d| (*switch, *sec, d))),
            _ => None,
        })
        .flatten()
        .fold(BTreeMap::new(), |mut drops: BTreeMap<(u8, u16), BTreeMap<u16, Dropped>>, (switch, sec, d)| {
            drops.entry((switch, d.port)).or_default().insert(sec, d);
            drops
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dropped(port: u16, customer: u32, report: u32) -> Dropped {
        Dropped { port, customer, report }
    }

    #[test]
    fn per_port_files_each_seconds_drops_under_its_switch_and_port() {
        let records = [
            Record::Drops { switch: 3, sec: 10, ports: vec![dropped(1, 40, 2), dropped(100, 5, 0)] },
            Record::Drops { switch: 3, sec: 12, ports: vec![dropped(1, 7, 0)] },
        ];
        let expected = BTreeMap::from([
            ((3, 1), BTreeMap::from([(10, dropped(1, 40, 2)), (12, dropped(1, 7, 0))])),
            ((3, 100), BTreeMap::from([(10, dropped(100, 5, 0))])),
        ]);
        assert_eq!(per_port(&records), expected);
    }

    #[test]
    fn per_port_is_empty_without_a_drops_record() {
        assert_eq!(per_port(&[Record::Customers(vec![])]), BTreeMap::new());
    }
}
