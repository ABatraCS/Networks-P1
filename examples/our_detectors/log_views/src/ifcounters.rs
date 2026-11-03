//! One direction of a link as interface counters: what the sending end's
//! port refused (`DROPS`), what the receiving end's port took in (`LINKS`)
//! and the link's speed (`CAPACITY`), per second. As SNMP's IF-MIB reads a
//! router port: ifOutDiscards at one end, ifInOctets at the other, and
//! ifSpeed.

use crate::{capacity, drops, load};
use our_logger::Record;
use std::collections::BTreeMap;

/// One second of the direction `from` -> `to`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Second {
    /// Bytes `to` took in from `from`, reports left out.
    pub bytes: u32,
    /// Customer packets `from`'s port toward `to` refused. Zero when no
    /// DROPS row came: one is sent only for a second with drops.
    pub drops: u32,
}

impl Second {
    /// The bytes in as a percentage of `kbps`.
    pub fn load_pct(&self, kbps: u32) -> u64 {
        u64::from(self.bytes) * 8 * 100 / (u64::from(kbps) * 1_000).max(1)
    }
}

/// The direction `from` -> `to`: its speed, and every second whose LINKS
/// row reached the log (a second without one is absent, not idle).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direction {
    pub kbps: u32,
    pub seconds: BTreeMap<u16, Second>,
}

/// The direction `from` -> `to`, or None without a speed for the link or
/// a port known to face it. A port's neighbour is known from `LATENCY`
/// (see `capacity::ports`), and a link runs at one speed, so either end's
/// CAPACITY row serves.
pub fn direction(records: &[Record], from: u8, to: u8) -> Option<Direction> {
    let ports = capacity::ports(records);
    let facing = |me: u8, other: u8| ports.iter().find(|&(&(s, _), &(n, _))| s == me && n == Some(other)).map(|(&(_, p), &(_, k))| (p, k));
    let out = facing(from, to);
    let inn = facing(to, from)?;
    let kbps = out.map(|(_, k)| k).unwrap_or(inn.1);
    if kbps == 0 {
        return None;
    }
    let refused = out.and_then(|(p, _)| drops::per_port(records).remove(&(from, p))).unwrap_or_default();
    let seconds = load::per_port(records)
        .remove(&(to, inn.0))
        .unwrap_or_default()
        .into_iter()
        .map(|(sec, bytes)| (sec, Second { bytes, drops: refused.get(&sec).map_or(0, |d| d.customer) }))
        .collect();
    Some(Direction { kbps, seconds })
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::{Dropped, PortLatency};

    fn heard(switch: u8, port: u16, neighbour: u8) -> Record {
        Record::Latency { switch, end_s: 1, ports: vec![PortLatency { port, neighbour, count: 10, p1: 550, p50: 560, p99: 600 }] }
    }

    /// S6 port 2 faces S7; S7 port 1 faces S6.
    fn link_6_7() -> Vec<Record> {
        vec![
            Record::Capacity { switch: 6, ports: vec![(0, 10_000), (2, 10_000)] },
            Record::Capacity { switch: 7, ports: vec![(1, 10_000)] },
            heard(6, 2, 7),
            heard(7, 1, 6),
        ]
    }

    #[test]
    fn a_direction_joins_the_senders_drops_to_the_receivers_bytes_in() {
        let mut records = link_6_7();
        records.push(Record::Links { switch: 7, sec: 4, ports: vec![(1, 200_000)] });
        records.push(Record::Links { switch: 7, sec: 5, ports: vec![(1, 250_000)] });
        records.push(Record::Drops { switch: 6, sec: 4, ports: vec![Dropped { port: 2, customer: 84, report: 1 }, Dropped { port: 0, customer: 9, report: 0 }] });
        let d = direction(&records, 6, 7).unwrap();
        assert_eq!(d.kbps, 10_000);
        assert_eq!(d.seconds, BTreeMap::from([(4, Second { bytes: 200_000, drops: 84 }), (5, Second { bytes: 250_000, drops: 0 })]));
        assert_eq!(d.seconds[&4].load_pct(d.kbps), 16);
    }

    #[test]
    fn the_other_way_reads_the_other_ports() {
        let mut records = link_6_7();
        records.push(Record::Links { switch: 6, sec: 4, ports: vec![(2, 1_000)] });
        records.push(Record::Drops { switch: 7, sec: 4, ports: vec![Dropped { port: 1, customer: 3, report: 0 }] });
        let d = direction(&records, 7, 6).unwrap();
        assert_eq!(d.seconds, BTreeMap::from([(4, Second { bytes: 1_000, drops: 3 })]));
    }

    #[test]
    fn without_the_receivers_port_or_a_speed_there_is_no_direction() {
        let mut no_receiver = link_6_7();
        no_receiver.retain(|r| !matches!(r, Record::Latency { switch: 7, .. }));
        assert_eq!(direction(&no_receiver, 6, 7), None);
        let mut no_speed = link_6_7();
        no_speed.retain(|r| !matches!(r, Record::Capacity { .. }));
        assert_eq!(direction(&no_speed, 6, 7), None);
        assert_eq!(direction(&[], 6, 7), None);
    }

    #[test]
    fn the_senders_port_unknown_means_no_drops_seen() {
        let mut records = link_6_7();
        records.retain(|r| !matches!(r, Record::Latency { switch: 6, .. }));
        records.push(Record::Links { switch: 7, sec: 4, ports: vec![(1, 200_000)] });
        records.push(Record::Drops { switch: 6, sec: 4, ports: vec![Dropped { port: 2, customer: 84, report: 0 }] });
        let d = direction(&records, 6, 7).unwrap();
        assert_eq!(d.seconds[&4].drops, 0);
    }
}
