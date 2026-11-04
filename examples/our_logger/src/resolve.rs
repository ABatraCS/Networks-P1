//! Expand customer deltas and resolve legacy host-port logs.
//!
//! Older truth builds counted traffic by host port (PORT_TRAFFIC, `cust`
//! the port) and names each port by the first address seen through it
//! (HOSTS). `by_customer` gives each (switch, port) the number of the
//! contract range holding its host, the longest if several do, as a claim
//! build's table would. A host in no range gets its /24, listed after the
//! contract; a port never named (or the shared OVERFLOW_PORT) gets
//! 0.0.S.P/32. So no traffic is left unknown. Cells of one record that
//! land on the same (customer, class) are summed.
//!
//! Legacy PORT_TRAFFIC has local-host identities, not flow identities. Ingress
//! ACKs belong to the host sending the ACK; egress data belongs to the host
//! receiving it. PORT_TRAFFIC does not record the peer, so neither can be
//! reassigned to the original data sender. Consumers must retain whether
//! the input was port-based before converting, and must not join those cells
//! to sender-keyed ROUTES or interpret ingress ACKs as acknowledgements for
//! the same customer's sent data. Ingress data/new-connection identities
//! remain compatible with the old customer-based counters.

use crate::{Cell, Record};
use std::collections::BTreeMap;

const SLASH_24: u32 = 0xFFFF_FF00;

/// `records` with every PORT_TRAFFIC, its held cells filled in
/// (`held::filled`), as TRAFFIC and CUSTOMERS extended to name every host
/// port in them (listed first if the log had none). A log with no
/// PORT_TRAFFIC retains its customer identities after delta expansion.
/// Err when there are more customers
/// than a cell can number.
pub fn by_customer(records: Vec<Record>) -> Result<Vec<Record>, String> {
    let records = crate::held::filled(crate::addressed::normalize(records)?);
    if !records.iter().any(|r| matches!(r, Record::PortTraffic { .. })) {
        return Ok(records);
    }
    let listed = records.iter().find_map(|r| if let Record::Customers(c) = r { Some(c.clone()) } else { None });
    let mut ranges = listed.clone().unwrap_or_default();
    let contract = ranges.len();
    let hosts = records
        .iter()
        .filter_map(|r| if let Record::Hosts { switch, hosts } = r { Some(hosts.iter().map(move |&(port, addr)| ((*switch, port), addr))) } else { None })
        .flatten()
        .fold(BTreeMap::new(), |mut first, (key, addr)| {
            first.entry(key).or_insert(addr);
            first
        });
    let mut ids: BTreeMap<(u8, u8), u8> = BTreeMap::new();
    let ports = records.iter().filter_map(|r| if let Record::PortTraffic { switch, cells, .. } = r { Some(cells.iter().map(move |c| (*switch, c.cust))) } else { None });
    for key @ (switch, port) in ports.flatten() {
        if ids.contains_key(&key) {
            continue;
        }
        let index = match hosts.get(&key) {
            Some(&addr) => customer(&ranges[..contract], addr).unwrap_or_else(|| listed_at(&mut ranges, (addr & SLASH_24, 24))),
            None => listed_at(&mut ranges, (u32::from_be_bytes([0, 0, switch, port]), 32)),
        };
        let id = u8::try_from(index + 1).map_err(|_| format!("{} customers and hosts, more than a cell numbers ({})", index + 1, u8::MAX))?;
        ids.insert(key, id);
    }
    let mut out: Vec<Record> = records
        .into_iter()
        .map(|r| match r {
            Record::PortTraffic { switch, sec, cells } => Record::Traffic { switch, sec, cells: summed(cells.iter().map(|c| Cell { cust: ids[&(switch, c.cust)], ..*c })) },
            Record::Customers(_) => Record::Customers(ranges.clone()),
            r => r,
        })
        .collect();
    if listed.is_none() {
        out.insert(0, Record::Customers(ranges));
    }
    Ok(out)
}

/// The index of the longest range holding `addr`, the first of equals.
fn customer(ranges: &[(u32, u8)], addr: u32) -> Option<usize> {
    let holds = |&(prefix, len): &(u32, u8)| len == 0 || (prefix ^ addr) >> (32 - len.min(32) as u32) == 0;
    ranges.iter().enumerate().filter(|(_, r)| holds(r)).fold(None, |best: Option<(usize, u8)>, (k, r)| match best {
        Some((_, len)) if len >= r.1 => best,
        _ => Some((k, r.1)),
    }).map(|(k, _)| k)
}

/// The index of `range` in `ranges`, added at the end if absent.
fn listed_at(ranges: &mut Vec<(u32, u8)>, range: (u32, u8)) -> usize {
    ranges.iter().position(|r| *r == range).unwrap_or_else(|| {
        ranges.push(range);
        ranges.len() - 1
    })
}

/// `cells` with those of one (customer, class) summed, in first-seen order.
fn summed(cells: impl Iterator<Item = Cell>) -> Vec<Cell> {
    cells.fold(Vec::new(), |mut out: Vec<Cell>, c| {
        match out.iter_mut().find(|o| (o.cust, o.class) == (c.cust, c.class)) {
            Some(o) => {
                o.pkts = o.pkts.saturating_add(c.pkts);
                o.bytes = o.bytes.saturating_add(c.bytes);
            }
            None => out.push(c),
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EGRESS_BIT, OVERFLOW_PORT};

    const SPOTIFY: (u32, u8) = (0x0a00_1e00, 24);
    const STEAM: (u32, u8) = (0x0a2f_0000, 16);

    fn cell(cust: u8, class: u8, pkts: u16, bytes: u32) -> Cell {
        Cell { cust, class, pkts, bytes }
    }

    fn port_traffic(switch: u8, cells: Vec<Cell>) -> Record {
        Record::PortTraffic { switch, sec: 5, cells }
    }

    fn traffic(switch: u8, cells: Vec<Cell>) -> Record {
        Record::Traffic { switch, sec: 5, cells }
    }

    #[test]
    fn a_log_without_port_traffic_is_returned_as_it_is() {
        let log = vec![Record::Customers(vec![SPOTIFY]), traffic(1, vec![cell(1, 1, 3, 300)])];
        assert_eq!(by_customer(log.clone()), Ok(log));
    }

    #[test]
    fn a_host_in_a_contract_range_takes_that_customer_number() {
        let log = vec![
            Record::Customers(vec![SPOTIFY, STEAM]),
            Record::Hosts { switch: 1, hosts: vec![(100, 0x0a2f_2701)] },
            Record::Hosts { switch: 2, hosts: vec![(100, 0x0a00_1e05)] },
            port_traffic(1, vec![cell(100, 1, 3, 300)]),
            port_traffic(2, vec![cell(100, 2 | EGRESS_BIT, 4, 400)]),
        ];
        let resolved = by_customer(log).unwrap();
        assert_eq!(resolved[0], Record::Customers(vec![SPOTIFY, STEAM]));
        assert_eq!(resolved[3], traffic(1, vec![cell(2, 1, 3, 300)]));
        assert_eq!(resolved[4], traffic(2, vec![cell(1, 2 | EGRESS_BIT, 4, 400)]));
    }

    #[test]
    fn a_host_takes_the_longest_contract_range_holding_it() {
        let inner = (0x0a2f_2700, 24);
        let log = vec![Record::Customers(vec![STEAM, inner]), Record::Hosts { switch: 1, hosts: vec![(100, 0x0a2f_2701)] }, port_traffic(1, vec![cell(100, 1, 3, 300)])];
        assert_eq!(by_customer(log).unwrap()[2], traffic(1, vec![cell(2, 1, 3, 300)]));
    }

    #[test]
    fn hosts_outside_the_contract_share_their_slash_24_listed_after_it() {
        let log = vec![
            Record::Customers(vec![SPOTIFY]),
            Record::Hosts { switch: 1, hosts: vec![(100, 0xc0a8_0105), (101, 0xc0a8_0109)] },
            port_traffic(1, vec![cell(100, 1, 3, 300), cell(101, 1, 2, 200)]),
        ];
        let resolved = by_customer(log).unwrap();
        assert_eq!(resolved[0], Record::Customers(vec![SPOTIFY, (0xc0a8_0100, 24)]));
        assert_eq!(resolved[2], traffic(1, vec![cell(2, 1, 5, 500)]));
    }

    #[test]
    fn a_port_never_named_gets_its_switch_and_port_as_a_slash_32() {
        let log = vec![Record::Customers(vec![SPOTIFY]), port_traffic(4, vec![cell(103, 2, 3, 300), cell(OVERFLOW_PORT, 2, 1, 100)])];
        let resolved = by_customer(log).unwrap();
        assert_eq!(resolved[0], Record::Customers(vec![SPOTIFY, (0x0000_0467, 32), (0x0000_04ff, 32)]));
        assert_eq!(resolved[1], traffic(4, vec![cell(2, 2, 3, 300), cell(3, 2, 1, 100)]));
    }

    #[test]
    fn the_first_name_of_a_port_wins() {
        let log = vec![
            Record::Customers(vec![SPOTIFY, STEAM]),
            Record::Hosts { switch: 1, hosts: vec![(100, 0x0a2f_2701)] },
            Record::Hosts { switch: 1, hosts: vec![(100, 0x0a00_1e05)] },
            port_traffic(1, vec![cell(100, 1, 3, 300)]),
        ];
        assert_eq!(by_customer(log).unwrap()[3], traffic(1, vec![cell(2, 1, 3, 300)]));
    }

    #[test]
    fn cells_of_one_customer_and_class_are_summed_saturating() {
        let log = vec![
            Record::Customers(vec![SPOTIFY]),
            Record::Hosts { switch: 1, hosts: vec![(100, 0x0a00_1e05), (101, 0x0a00_1e06)] },
            port_traffic(1, vec![cell(100, 1, u16::MAX, 300), cell(101, 3, 1, 40), cell(101, 1, 2, 200)]),
        ];
        assert_eq!(by_customer(log).unwrap()[2], traffic(1, vec![cell(1, 1, u16::MAX, 500), cell(1, 3, 1, 40)]));
    }

    #[test]
    fn more_customers_than_a_cell_numbers_is_an_error() {
        let contract = (0..250u32).map(|k| (0x0a00_0000 + (k << 8), 24)).collect();
        let unnamed = (100..110).map(|p| cell(p, 1, 1, 100)).collect();
        assert!(by_customer(vec![Record::Customers(contract), port_traffic(1, unnamed)]).is_err());
    }

    #[test]
    fn a_held_port_cell_is_resolved_in_every_second_it_holds() {
        let log = vec![
            Record::Customers(vec![SPOTIFY]),
            Record::Hosts { switch: 1, hosts: vec![(100, 0x0a00_1e05)] },
            Record::PortTraffic { switch: 1, sec: 1, cells: vec![cell(100, 1, 3, 300)] },
            Record::PortTraffic { switch: 1, sec: 2, cells: vec![] },
        ];
        assert_eq!(by_customer(log).unwrap()[3], Record::Traffic { switch: 1, sec: 2, cells: vec![cell(1, 1, 3, 300)] });
    }

    #[test]
    fn customers_go_first_when_the_log_had_none() {
        let resolved = by_customer(vec![port_traffic(1, vec![cell(100, 1, 3, 300)])]).unwrap();
        assert_eq!(resolved, vec![Record::Customers(vec![(0x0000_0164, 32)]), traffic(1, vec![cell(1, 1, 3, 300)])]);
    }
}
