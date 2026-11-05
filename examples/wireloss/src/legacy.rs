//! S11-S12: persistent loss of fixed-size local TCP bursts plus bidirectional
//! keepalive loss, with no recorded interface drops. See README for assumptions.
use our_logger::Record;
use std::collections::{BTreeMap, BTreeSet};

pub fn detect(log: &[u8]) -> bool {
    let (raw, consumed) = Record::decode_with_bytes_read(log);
    if consumed != log.len() {
        return false;
    }
    let Ok(records) = our_logger::resolve::by_customer(raw) else {
        return false;
    };
    let mut ports = BTreeMap::new();
    for r in &records {
        if let Record::Latency {
            switch,
            ports: rows,
            ..
        } = r
        {
            for p in rows {
                if matches!((*switch, p.neighbour), (11, 12) | (12, 11)) {
                    if ports
                        .insert(*switch, p.port)
                        .is_some_and(|old| old != p.port)
                    {
                        return false;
                    }
                }
            }
        }
    }
    if ports.len() != 2 {
        return false;
    }
    let mut rx = BTreeMap::<u16, u64>::new();
    let mut back = BTreeMap::<u16, u64>::new();
    let mut tx = BTreeMap::<u16, u64>::new();
    let mut cells_seen = BTreeSet::new();
    let mut ka = BTreeMap::<(u8, u16), u16>::new();
    for r in &records {
        match r {
            Record::Traffic {
                switch: 11,
                sec,
                cells,
            }
            | Record::LocalTraffic {
                switch: 11,
                sec,
                cells,
            } => {
                let sum = tx.entry(*sec).or_default();
                for c in cells.iter().filter(|c| c.class & 0x7f == 1) {
                    if !cells_seen.insert((*sec, c.cust, c.class)) {
                        return false;
                    }
                    if c.bytes as u64 != c.pkts as u64 * 1000 {
                        return false;
                    }
                    *sum += c.pkts as u64;
                }
            }
            Record::Links {
                switch: 12,
                sec,
                ports: rows,
            } => {
                for (_, b) in rows.iter().filter(|x| x.0 == ports[&12]) {
                    if *b % 1000 != 0 || rx.insert(*sec, (*b / 1000) as u64).is_some() {
                        return false;
                    }
                }
            }
            Record::Links {
                switch: 11,
                sec,
                ports: rows,
            } => {
                for (_, b) in rows.iter().filter(|x| x.0 == ports[&11]) {
                    if *b % 40 != 0 || back.insert(*sec, (*b / 40) as u64).is_some() {
                        return false;
                    }
                }
            }
            Record::Drops {
                switch,
                ports: rows,
                ..
            } if ports.contains_key(switch) => {
                if rows
                    .iter()
                    .any(|p| p.port == ports[switch] && (p.customer > 0 || p.report > 0))
                {
                    return false;
                }
            }
            Record::Latency {
                switch,
                end_s,
                ports: rows,
            } if ports.contains_key(switch) => {
                for p in rows.iter().filter(|p| p.port == ports[switch]) {
                    if p.count == 0 || p.p99 > 5000 {
                        return false;
                    }
                    if let Some(old) = ka.insert((*switch, *end_s), p.count) {
                        if old != p.count {
                            return false;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // 100 ms harness keepalive period; nominal expected count per logged second.
    for side in [11, 12] {
        let rows: Vec<_> = ka.iter().filter(|((s, _), _)| *s == side).collect();
        let expected = rows.len() as u64 * 10;
        let heard: u64 = rows.iter().map(|(_, n)| **n as u64).sum();
        let missing = expected.saturating_sub(heard);
        if expected < 100 || missing * 100 < expected * 2 || missing * 100 > expected * 12 {
            return false;
        }
    }
    // Require observed quiet guards, not invented zeroes for missing reports.
    let end = tx.keys().chain(rx.keys()).copied().max().unwrap_or(0);
    let (mut armed, mut sent, mut received, mut acked) = (false, 0u64, 0u64, 0u64);
    let (mut episodes, mut total_sent, mut total_missing, mut total_rx, mut total_ack) =
        (0, 0u64, 0u64, 0u64, 0u64);
    for sec in 0..=end {
        let (Some(&t), Some(&r), Some(&a)) = (tx.get(&sec), rx.get(&sec), back.get(&sec)) else {
            armed = false;
            sent = 0;
            received = 0;
            acked = 0;
            continue;
        };
        if t == 0 && r == 0 && a == 0 {
            if armed && sent >= 200 {
                let loss = sent.saturating_sub(received);
                if received > sent || loss * 100 < sent || loss * 100 > sent * 12 {
                    return false;
                }
                episodes += 1;
                total_sent += sent;
                total_missing += loss;
                total_rx += received;
                total_ack += acked;
            }
            armed = true;
            sent = 0;
            received = 0;
            acked = 0;
        } else if armed {
            sent += t;
            received += r;
            acked += a;
        }
    }
    total_ack <= total_rx
        && (total_rx - total_ack) * 100 >= total_rx * 2
        && (total_rx - total_ack) * 100 <= total_rx * 10
        && episodes >= 3
        && total_sent >= 1000
        && total_missing * 100 >= total_sent * 2
        && total_missing * 100 <= total_sent * 10
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::{Cell, Dropped, PortLatency};
    fn fixture(loss: u32, drops: u32) -> Vec<Record> {
        let mut r = vec![];
        for sec in 0..39 {
            let n = if sec % 6 == 1 || sec % 6 == 2 { 500 } else { 0 };
            r.push(Record::Traffic {
                switch: 11,
                sec,
                cells: vec![Cell {
                    cust: 0,
                    class: 1,
                    pkts: n as u16,
                    bytes: n * 1000,
                }],
            });
            r.push(Record::Links {
                switch: 12,
                sec,
                ports: vec![(1, n * (100 - loss) * 10)],
            });
            r.push(Record::Links {
                switch: 11,
                sec,
                ports: vec![(2, n * (100 - loss) * (100 - loss) / 10000 * 40)],
            });
            for (switch, port, neighbour) in [(11, 2, 12), (12, 1, 11)] {
                r.push(Record::Latency {
                    switch,
                    end_s: sec + 1,
                    ports: vec![PortLatency {
                        port,
                        neighbour,
                        count: if loss > 0 && sec % 2 == 0 { 9 } else { 10 },
                        p1: 550,
                        p50: 550,
                        p99: 1000,
                    }],
                });
            }
        }
        if drops > 0 {
            r.push(Record::Drops {
                switch: 11,
                sec: 7,
                ports: vec![Dropped {
                    port: 2,
                    customer: drops,
                    report: 0,
                }],
            });
        }
        r
    }
    fn bytes(r: &[Record]) -> Vec<u8> {
        r.iter().flat_map(Record::encode).collect()
    }
    #[test]
    fn positive_and_clean() {
        assert!(detect(&bytes(&fixture(5, 0))));
        assert!(!detect(&bytes(&fixture(0, 0))));
    }
    #[test]
    fn queue_loss_and_large_loss() {
        assert!(!detect(&bytes(&fixture(5, 20))));
        assert!(!detect(&bytes(&fixture(30, 0))));
    }
    #[test]
    fn truncated_and_missing() {
        let mut b = bytes(&fixture(5, 0));
        b.pop();
        assert!(!detect(&b));
        let r = fixture(5, 0)
            .into_iter()
            .filter(|r| !matches!(r,Record::Traffic{sec,..} if sec%6==2))
            .collect::<Vec<_>>();
        assert!(!detect(&bytes(&r)));
    }
    #[test]
    fn keepalive_loss_alone() {
        let mut r = fixture(5, 0);
        for x in &mut r {
            if let Record::Links {
                switch: 12,
                sec,
                ports,
            } = x
            {
                ports[0].1 = if *sec % 6 == 1 || *sec % 6 == 2 {
                    500000
                } else {
                    0
                };
            }
        }
        assert!(!detect(&bytes(&r)));
    }
    #[test]
    fn wrong_link() {
        let mut r = fixture(5, 0);
        for x in &mut r {
            if let Record::Latency { ports, .. } = x {
                ports[0].neighbour = 7;
            }
        }
        assert!(!detect(&bytes(&r)));
    }
    #[test]
    fn duplicate_traffic_rejected() {
        let mut r = fixture(5, 0);
        r.push(r[0].clone());
        assert!(!detect(&bytes(&r)));
    }
    #[test]
    fn one_way_keepalive_loss_rejected() {
        let mut r = fixture(5, 0);
        for x in &mut r {
            if let Record::Latency {
                switch: 11, ports, ..
            } = x
            {
                ports[0].count = 10;
            }
        }
        assert!(!detect(&bytes(&r)));
    }
    #[test]
    fn delayed_packets_rejected() {
        let mut r = fixture(5, 0);
        for x in &mut r {
            if let Record::Latency { ports, .. } = x {
                ports[0].p99 = 100000;
            }
        }
        assert!(!detect(&bytes(&r)));
    }
}
