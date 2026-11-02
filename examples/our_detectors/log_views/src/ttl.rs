//! Lowest TTL in: the `MINTTL` record, per (switch, port), per window.
//! Port `HOST_PORT` stands for every host port of the switch together.

use our_logger::{APP_PORT, Record};
use std::collections::BTreeMap;

/// The port `MINTTL` gives for "any host port".
pub const HOST_PORT: u16 = APP_PORT;

/// (switch, port) -> window end (s) -> the lowest TTL in on that port in
/// that window. A window logged twice keeps its lower TTL.
pub fn per_port(records: &[Record]) -> BTreeMap<(u8, u16), BTreeMap<u16, u8>> {
    let mut by_port: BTreeMap<(u8, u16), BTreeMap<u16, u8>> = BTreeMap::new();
    for r in records {
        let Record::MinTtl { switch, end_s, ports } = r else { continue };
        for &(port, ttl) in ports {
            let low = by_port.entry((*switch, port)).or_default().entry(*end_s).or_insert(ttl);
            *low = (*low).min(ttl);
        }
    }
    by_port
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_port_keys_rows_by_switch_and_port() {
        let records = [
            Record::MinTtl { switch: 4, end_s: 1, ports: vec![(HOST_PORT, 0)] },
            Record::MinTtl { switch: 3, end_s: 1, ports: vec![(1, 0), (HOST_PORT, 63)] },
        ];
        let p = per_port(&records);
        assert_eq!(p[&(4, HOST_PORT)][&1], 0);
        assert_eq!((p[&(3, 1)][&1], p[&(3, HOST_PORT)][&1]), (0, 63));
    }

    #[test]
    fn a_window_logged_twice_keeps_its_lower_ttl() {
        let records = [
            Record::MinTtl { switch: 4, end_s: 7, ports: vec![(HOST_PORT, 5)] },
            Record::MinTtl { switch: 4, end_s: 7, ports: vec![(HOST_PORT, 2)] },
        ];
        assert_eq!(per_port(&records)[&(4, HOST_PORT)][&7], 2);
    }

    #[test]
    fn other_records_are_ignored() {
        assert!(per_port(&[Record::Customers(vec![])]).is_empty());
    }
}
