//! The log is a sequence of records, each led by its tag, little-endian:
//!
//! ```text
//! 1 SILENT / 2 HEARD  [tag][switch u8][neighbour u8][port u16][at_ms u32]
//! 3 CUSTOMERS         [tag][n u8] n x [prefix u32][len u8]
//! 4 TRAFFIC           [tag][switch u8][sec u16][n u8] n x [cust u8][class u8][pkts u16][bytes u32]
//!                     (class | 0x80: packets with no sequence number;
//!                      class 4: new connections, pkts the count, bytes 0)
//! 6 PAIRS             [tag][switch u8][sec u16][n u8] n x [src u32][dst u32]
//! 5 LATENCY           [tag][switch u8][end_s u16][n u8] n x [port u16][neighbour u8][count u16][p1 u32][p50 u32][p99 u32]
//! 7 CAPACITY          [tag][switch u8][n u8] n x [port u16][kbps u32]
//! ```
//!
//! `cust` is 0 for a source in no range and `k + 1` for row `k` of
//! CUSTOMERS, which the logging switch writes first; latencies are in
//! microseconds. `src/bin/print.rs` reads it back.

/// What a packet is counted as: anything else, TCP, UDP, or an ack (kind
/// 4, credited to the customer it acknowledges).
pub const CLASSES: u32 = 4;
pub const CLASS_NAMES: [&str; CLASSES as usize] = ["other", "tcp", "udp", "ack"];
pub const CLASS_ACK: u8 = 3;
/// The class of a traffic cell that counts new connections.
pub const CLASS_NEW: u8 = 4;
/// A traffic cell of packets with no sequence number carries this bit in
/// `class`.
pub const UNNUMBERED_BIT: u8 = 0x80;

pub const TAG_SILENT: u8 = 1;
pub const TAG_HEARD: u8 = 2;
pub const TAG_CUSTOMERS: u8 = 3;
pub const TAG_TRAFFIC: u8 = 4;
pub const TAG_LATENCY: u8 = 5;
pub const TAG_PAIRS: u8 = 6;
pub const TAG_CAPACITY: u8 = 7;

/// One customer's packets of one class, in one second, at one switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub cust: u8,
    pub class: u8,
    pub pkts: u16,
    pub bytes: u32,
}

/// One port's keepalive delay over a window, in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortLatency {
    pub port: u16,
    pub neighbour: u8,
    pub count: u16,
    pub p1: u32,
    pub p50: u32,
    pub p99: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
    /// A port of `switch` toward `neighbour` went quiet (`silent`) or spoke
    /// again, at `at_ms`.
    Link { silent: bool, switch: u8, neighbour: u8, port: u16, at_ms: u32 },
    /// The customer list, in the order `cust - 1` indexes.
    Customers(Vec<(u32, u8)>),
    /// What entered the network at `switch` during second `sec`.
    Traffic { switch: u8, sec: u16, cells: Vec<Cell> },
    /// Keepalive delay on each port of `switch`, in the window ending at `end_s`.
    Latency { switch: u8, end_s: u16, ports: Vec<PortLatency> },
    /// New connections (source, destination) punted at `switch` during `sec`.
    Pairs { switch: u8, sec: u16, pairs: Vec<(u32, u32)> },
    /// Each port of `switch` and its link's speed, in kbit/s.
    Capacity { switch: u8, ports: Vec<(u16, u32)> },
}

impl Record {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        match self {
            Record::Link { silent, switch, neighbour, port, at_ms } => {
                b.extend_from_slice(&[if *silent { TAG_SILENT } else { TAG_HEARD }, *switch, *neighbour]);
                b.extend_from_slice(&port.to_le_bytes());
                b.extend_from_slice(&at_ms.to_le_bytes());
            }
            Record::Customers(rows) => {
                b.extend_from_slice(&[TAG_CUSTOMERS, rows.len() as u8]);
                for (addr, len) in rows {
                    b.extend_from_slice(&addr.to_le_bytes());
                    b.push(*len);
                }
            }
            Record::Traffic { switch, sec, cells } => {
                b.extend_from_slice(&[TAG_TRAFFIC, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(cells.len() as u8);
                for c in cells {
                    b.extend_from_slice(&[c.cust, c.class]);
                    b.extend_from_slice(&c.pkts.to_le_bytes());
                    b.extend_from_slice(&c.bytes.to_le_bytes());
                }
            }
            Record::Latency { switch, end_s, ports } => {
                b.extend_from_slice(&[TAG_LATENCY, *switch]);
                b.extend_from_slice(&end_s.to_le_bytes());
                b.push(ports.len() as u8);
                for p in ports {
                    b.extend_from_slice(&p.port.to_le_bytes());
                    b.push(p.neighbour);
                    b.extend_from_slice(&p.count.to_le_bytes());
                    for v in [p.p1, p.p50, p.p99] {
                        b.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
            Record::Pairs { switch, sec, pairs } => {
                b.extend_from_slice(&[TAG_PAIRS, *switch]);
                b.extend_from_slice(&sec.to_le_bytes());
                b.push(pairs.len() as u8);
                for (src, dst) in pairs {
                    b.extend_from_slice(&src.to_le_bytes());
                    b.extend_from_slice(&dst.to_le_bytes());
                }
            }
            Record::Capacity { switch, ports } => {
                b.extend_from_slice(&[TAG_CAPACITY, *switch, ports.len() as u8]);
                for (port, kbps) in ports {
                    b.extend_from_slice(&port.to_le_bytes());
                    b.extend_from_slice(&kbps.to_le_bytes());
                }
            }
        }
        b
    }

    /// Every whole record in `log`, in order. Stops at an unknown tag or a
    /// record cut short.
    pub fn decode(log: &[u8]) -> Vec<Record> {
        let mut out = Vec::new();
        let mut r = Reader { b: log, at: 0 };
        while let Some(rec) = r.record() {
            out.push(rec);
        }
        out
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let s = self.b.get(self.at..self.at + N)?;
        self.at += N;
        s.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn record(&mut self) -> Option<Record> {
        let tag = self.u8()?;
        Some(match tag {
            TAG_SILENT | TAG_HEARD => Record::Link {
                silent: tag == TAG_SILENT,
                switch: self.u8()?,
                neighbour: self.u8()?,
                port: self.u16()?,
                at_ms: self.u32()?,
            },
            TAG_CUSTOMERS => {
                let n = self.u8()?;
                let rows = (0..n).map(|_| Some((self.u32()?, self.u8()?))).collect::<Option<_>>()?;
                Record::Customers(rows)
            }
            TAG_TRAFFIC => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let cells = (0..n)
                    .map(|_| Some(Cell { cust: self.u8()?, class: self.u8()?, pkts: self.u16()?, bytes: self.u32()? }))
                    .collect::<Option<_>>()?;
                Record::Traffic { switch, sec, cells }
            }
            TAG_LATENCY => {
                let (switch, end_s, n) = (self.u8()?, self.u16()?, self.u8()?);
                let ports = (0..n)
                    .map(|_| {
                        Some(PortLatency {
                            port: self.u16()?,
                            neighbour: self.u8()?,
                            count: self.u16()?,
                            p1: self.u32()?,
                            p50: self.u32()?,
                            p99: self.u32()?,
                        })
                    })
                    .collect::<Option<_>>()?;
                Record::Latency { switch, end_s, ports }
            }
            TAG_PAIRS => {
                let (switch, sec, n) = (self.u8()?, self.u16()?, self.u8()?);
                let pairs = (0..n).map(|_| Some((self.u32()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Pairs { switch, sec, pairs }
            }
            TAG_CAPACITY => {
                let (switch, n) = (self.u8()?, self.u8()?);
                let ports = (0..n).map(|_| Some((self.u16()?, self.u32()?))).collect::<Option<_>>()?;
                Record::Capacity { switch, ports }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_kind() -> Vec<Record> {
        vec![
            Record::Customers(vec![(0x0a00_1e00, 24), (0x0a00_2000, 24)]),
            Record::Link { silent: true, switch: 1, neighbour: 2, port: 3, at_ms: 15_070 },
            Record::Traffic {
                switch: 3,
                sec: 12,
                cells: vec![Cell { cust: 1, class: 1, pkts: 250, bytes: 250_000 }, Cell { cust: 0, class: 2 | UNNUMBERED_BIT, pkts: 3, bytes: 120 }],
            },
            Record::Latency { switch: 4, end_s: 35, ports: vec![PortLatency { port: 2, neighbour: 1, count: 48, p1: 510, p50: 900, p99: 4_200 }] },
            Record::Pairs { switch: 4, sec: 12, pairs: vec![(0x0a2c_4901, 0x0a2f_2701), (0x0a2c_4901, 0x0a2f_2702)] },
            Record::Capacity { switch: 2, ports: vec![(0, 10_000), (1, 2_000), (100, 1_000_000)] },
            Record::Link { silent: false, switch: 1, neighbour: 2, port: 3, at_ms: 20_000 },
        ]
    }

    #[test]
    fn every_record_survives_the_log() {
        let recs = every_kind();
        let log: Vec<u8> = recs.iter().flat_map(Record::encode).collect();
        assert_eq!(Record::decode(&log), recs);
    }

    #[test]
    fn a_cut_log_keeps_its_whole_records() {
        let recs = every_kind();
        let log: Vec<u8> = recs.iter().flat_map(Record::encode).collect();
        assert_eq!(Record::decode(&log[..log.len() - 1]), recs[..recs.len() - 1]);
        assert_eq!(Record::decode(&[]), []);
        assert_eq!(Record::decode(&[TAG_TRAFFIC, 1, 0]), []);
    }
}
