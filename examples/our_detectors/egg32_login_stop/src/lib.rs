//! Local egg 32: Login stops sending application data, but receives and ACKs.
//!
//! [user] S8's Login sends/receives ~31 100-byte TCP packets/s through second
//! 17 in truth run 2; after that it only receives data and sends ACKs.
//! [codex] Recognize the small bidirectional TCP endpoint at S8 by 60..200 B
//! mean data size in both directions, never by its IP or sequence numbering.
//! Require five consecutive active seconds, followed by a terminal silence of
//! at least six consecutive observed seconds. Every silent second must have
//! inbound TCP and locally sent ACKs. Any resumed data rejects that candidate.
//! Six seconds rejects short gaps, five establishes a baseline; these are
//! provisional boundaries, not known hidden grading thresholds. Do not require
//! 31 pps or second 18. Reject unknown identities and old sender-keyed logs.
//! Missing reports break evidence; they are never zeros. An ordinary periodic
//! sender that ends with a sufficiently long off phase remains ambiguous.
//! Real analogue: per-endpoint bidirectional IPFIX counters at an access switch,
//! with TCP payload/ACK classification. Egress is offered traffic; ACK activity
//! corroborates reachability but does not prove each offered packet arrived.
use log_views::{Cell, Record};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone)]
struct Counts {
    tx: u64,
    tx_bytes: u64,
    rx: u64,
    rx_bytes: u64,
    ack: u64,
}
impl Counts {
    fn add(&mut self, c: &Cell) {
        match c.class & 0x7f {
            1 => {
                self.tx += c.pkts as u64;
                self.tx_bytes += c.bytes as u64;
            }
            0x41 => {
                self.rx += c.pkts as u64;
                self.rx_bytes += c.bytes as u64;
            }
            3 => self.ack += c.pkts as u64,
            _ => {}
        }
    }
    fn active(&self) -> bool {
        self.tx > 0
            && self.rx > 0
            && self.ack > 0
            && (60..=200).contains(&(self.tx_bytes / self.tx))
            && (60..=200).contains(&(self.rx_bytes / self.rx))
    }
}
fn detect(log: &[u8]) -> bool {
    // Only the new local-endpoint dictionary format establishes ACK ownership.
    let raw = Record::decode(log);
    if !raw
        .iter()
        .any(|r| matches!(r, Record::LocalTraffic { switch: 8, .. }))
    {
        return false;
    }
    let records = log_views::decode(log);
    let mut reported = BTreeSet::new();
    let mut endpoints = BTreeMap::<u8, BTreeMap<u16, Counts>>::new();
    for r in records {
        if let Record::Traffic {
            switch: 8,
            sec,
            cells,
        } = r
        {
            reported.insert(sec);
            for c in cells {
                if c.cust != 0 {
                    endpoints
                        .entry(c.cust)
                        .or_default()
                        .entry(sec)
                        .or_default()
                        .add(&c);
                }
            }
        }
    }
    let Some(&last) = reported.last() else {
        return false;
    };
    endpoints.values().any(|series| {
        let mut active = 0;
        let mut qualified = false;
        let mut quiet = 0;
        for sec in 0..=last {
            if !reported.contains(&sec) {
                active = 0;
                quiet = 0;
                qualified = false;
                continue;
            }
            let empty = Counts::default();
            let c = series.get(&sec).unwrap_or(&empty);
            if c.tx > 0 {
                // A later sending phase starts a new candidate baseline.
                if quiet > 0 {
                    active = 0;
                }
                quiet = 0;
                active = if c.active() { active + 1 } else { 0 };
                qualified = active >= 5;
            } else {
                active = 0;
                if qualified && c.rx > 0 && c.ack > 0 {
                    quiet += 1;
                } else {
                    quiet = 0;
                    qualified = false;
                }
            }
        }
        quiet >= 6
    })
}
switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(stop: u16) -> Vec<Record> {
        let mut r = vec![Record::AddressMap {
            first: 1,
            ranges: vec![(0x0aabcdef, 32), (0x0a123456, 32)],
        }];
        for sec in 0..39 {
            let mut cells = vec![cell(0x41, 31, 100), cell(3, 31, 40)];
            cells.push(cell(0x81, if sec < stop { 31 } else { 0 }, 100));
            r.push(Record::LocalTraffic {
                switch: 8,
                sec,
                cells,
            });
        }
        r
    }
    fn cell(class: u8, pkts: u16, size: u32) -> Cell {
        Cell {
            cust: 1,
            class,
            pkts,
            bytes: pkts as u32 * size,
        }
    }
    fn yes(r: Vec<Record>) -> bool {
        detect(&r.iter().flat_map(Record::encode).collect::<Vec<_>>())
    }
    fn change(r: &mut [Record], mut f: impl FnMut(u16, &mut Vec<Cell>)) {
        for v in r {
            if let Record::LocalTraffic { sec, cells, .. } = v {
                f(*sec, cells)
            }
        }
    }
    #[test]
    fn stop_at_different_times() {
        for s in [5, 10, 18, 30, 33] {
            assert!(yes(fixture(s)), "{s}");
        }
    }
    #[test]
    fn steady_short_and_no_baseline() {
        for s in [0, 4, 34, 39] {
            assert!(!yes(fixture(s)), "{s}");
        }
    }
    #[test]
    fn resumed_and_periodic() {
        let mut r = fixture(18);
        change(&mut r, |s, c| {
            if s >= 25 {
                c.push(cell(1, 31, 100))
            }
        });
        assert!(!yes(r));
    }
    #[test]
    fn numbering_is_irrelevant() {
        let mut r = fixture(18);
        change(&mut r, |_, c| {
            for c in c {
                c.class &= 0x7f
            }
        });
        assert!(yes(r));
    }
    #[test]
    fn host_or_inbound_failure() {
        for class in [3, 0x41] {
            let mut r = fixture(18);
            change(&mut r, |s, c| {
                if s >= 18 {
                    for c in c {
                        if c.class == class {
                            c.pkts = 0;
                            c.bytes = 0
                        }
                    }
                }
            });
            assert!(!yes(r));
        }
    }
    #[test]
    fn trickle_is_not_silence() {
        let mut r = fixture(18);
        change(&mut r, |s, c| {
            if s >= 18 {
                c.push(cell(1, 1, 100))
            }
        });
        assert!(!yes(r));
    }
    #[test]
    fn different_endpoint_cannot_supply_acks() {
        let mut r = fixture(18);
        change(&mut r, |s, c| {
            if s >= 18 {
                for c in c.iter_mut() {
                    if c.class == 3 {
                        c.cust = 2
                    }
                }
                c.push(cell(3, 0, 40));
            }
        });
        assert!(!yes(r));
    }
    #[test]
    fn bulk_sender_is_not_login() {
        let mut r = fixture(18);
        change(&mut r, |_, c| {
            for c in c {
                if c.class & 0x3f == 1 {
                    c.bytes = c.pkts as u32 * 1000
                }
            }
        });
        assert!(!yes(r));
    }
    #[test]
    fn wrong_switch_unknown_and_legacy() {
        for mode in 0..3 {
            let mut r = fixture(18);
            for v in &mut r {
                if let Record::LocalTraffic { switch, sec, cells } = v {
                    match mode {
                        0 => *switch = 7,
                        1 => {
                            for c in cells {
                                c.cust = 0
                            }
                        }
                        _ => {
                            *v = Record::Traffic {
                                switch: *switch,
                                sec: *sec,
                                cells: cells.clone(),
                            }
                        }
                    }
                }
            }
            assert!(!yes(r));
        }
    }
    #[test]
    fn missing_reports_and_truncation() {
        let mut r = fixture(18);
        r.retain(|r| !matches!(r, Record::LocalTraffic { sec: 18.., .. }));
        assert!(!yes(r));
        let mut r = fixture(33);
        r.retain(|r| !matches!(r, Record::LocalTraffic { sec: 35, .. }));
        assert!(!yes(r));
        assert!(!detect(&[]));
    }
    #[test]
    fn shuffled_reports() {
        let mut r = fixture(18);
        r[1..].reverse();
        assert!(yes(r));
    }
}
