//! # log_views — what an `our_logger` log says, one module per characteristic
//!
//! Every detector in this workspace decodes its log once, with `decode`
//! (customer deltas are expanded; old port logs are resolved), and hands
//! the records to these views. Each view reads
//! `&[Record]` and returns plain maps and vectors, so a detector is a short
//! rule over them and its tests can build records directly.

pub use our_logger::{Cell, Dropped, PortLatency, Record};

pub mod capacity;
pub mod connections;
pub mod customers;
pub mod drops;
pub mod latency;
pub mod links;
pub mod load;
pub mod traffic;
pub mod ttl;
pub mod ifcounters;

/// A log's records with CUSTOMER_DELTA reconstructed as per-customer
/// TRAFFIC (`our_logger::resolve`). Panics on a log naming more customers
/// than a cell numbers. For legacy port-based truth logs, customer means the local
/// host: ingress ACKs are ACKs sent by that host, and egress data is data
/// received by it. Only ingress data/new-connection cells retain the old
/// sender identity; do not use ingress ACKs as its delivery ratio.
pub fn decode(log: &[u8]) -> Vec<Record> {
    our_logger::resolve::by_customer(Record::decode(log)).unwrap_or_else(|e| panic!("our_logger log: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_turns_host_ports_into_customers() {
        let written = [
            Record::Customers(vec![(0x0a00_1e00, 24)]),
            Record::Hosts { switch: 2, hosts: vec![(100, 0x0a00_1e05)] },
            Record::PortTraffic { switch: 2, sec: 3, cells: vec![Cell { cust: 100, class: 1, pkts: 4, bytes: 4_000 }] },
        ];
        let log: Vec<u8> = written.iter().flat_map(Record::encode).collect();
        assert_eq!(decode(&log)[2], Record::Traffic { switch: 2, sec: 3, cells: vec![Cell { cust: 1, class: 1, pkts: 4, bytes: 4_000 }] });
    }
}
