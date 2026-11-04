//! Lowest observed TTL from MINTTL windows or sampled LOW_TTL events.
//! Missing events do not establish that a port saw no low-TTL traffic.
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
        if let Record::LowTtl { at_ms, switch, port, ttl, .. } | Record::LowTtlHosts { at_ms, switch, port, ttl, .. } = r {
            let port = if *port >= HOST_PORT { HOST_PORT } else { *port };
            let end_s = at_ms / 1000 + 1;
            let low = by_port.entry((*switch, port)).or_default().entry(end_s).or_insert(*ttl);
            *low = (*low).min(*ttl);
            continue;
        }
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
    fn events_use_arrival_window_and_preserve_legacy_host_grouping() {
        let records = [
            Record::LowTtlHosts { at_ms: 1999, switch: 4, port: 102, ttl: 3,
                src: our_logger::CustomerHost { customer: 1, host: 255 },
                dst: our_logger::CustomerHost { customer: 2, host: 0 } },
            Record::LowTtl { at_ms: 1001, switch: 4, port: 103, ttl: 2, src_customer: 3, dst_customer: 2 },
            Record::LowTtl { at_ms: 2000, switch: 4, port: 1, ttl: 1, src_customer: 1, dst_customer: 2 },
        ];
        let p = per_port(&records);
        assert_eq!(p[&(4, HOST_PORT)][&2], 2);
        assert_eq!(p[&(4, 1)][&3], 1);
    }

    #[test]
    fn other_records_are_ignored() {
        assert!(per_port(&[Record::Customers(vec![])]).is_empty());
    }
}
