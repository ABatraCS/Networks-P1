//! Link capacity: the `CAPACITY` record, joined to the neighbour each
//! port faces, which only `LATENCY` names.

use our_logger::Record;
use std::collections::BTreeMap;

/// (switch, port) -> (the neighbour `LATENCY` saw on it, kbit/s). Host
/// ports, and ports that never heard a keepalive, have no neighbour.
pub fn ports(records: &[Record]) -> BTreeMap<(u8, u16), (Option<u8>, u32)> {
    let faces: BTreeMap<(u8, u16), u8> = records
        .iter()
        .filter_map(|r| match r {
            Record::Latency { switch, ports, .. } => Some(ports.iter().map(move |p| ((*switch, p.port), p.neighbour))),
            _ => None,
        })
        .flatten()
        .collect();
    records
        .iter()
        .filter_map(|r| match r {
            Record::Capacity { switch, ports } => Some(ports.iter().map(move |&(port, kbps)| (*switch, port, kbps))),
            _ => None,
        })
        .flatten()
        .map(|(switch, port, kbps)| ((switch, port), (faces.get(&(switch, port)).copied(), kbps)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::PortLatency;

    #[test]
    fn ports_join_capacity_to_the_neighbour_latency_saw() {
        let records = [
            Record::Capacity { switch: 1, ports: vec![(1, 10_000), (100, 100_000)] },
            Record::Latency {
                switch: 1,
                end_s: 1,
                ports: vec![PortLatency { port: 1, neighbour: 2, count: 10, p1: 800, p50: 820, p99: 900 }],
            },
        ];
        assert_eq!(ports(&records), BTreeMap::from([((1, 1), (Some(2), 10_000)), ((1, 100), (None, 100_000))]));
    }

    #[test]
    fn ports_are_empty_without_a_capacity_record() {
        assert_eq!(ports(&[Record::Customers(vec![])]), BTreeMap::new());
    }
}
