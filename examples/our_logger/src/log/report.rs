//! Getting a record to the log. The logging switch writes its own records;
//! every other switch floods its records to it as reports, and passes on
//! everyone else's, once each.

use std::collections::HashSet;
use switch_program_sdk::*;

use super::record::Record;

/// The switch that writes the log. Every other switch reports to it.
pub const LOGGER: u32 = 0;
/// The `ip_proto` of our reports; nothing else in the network uses it.
pub const PROTO_REPORT: u8 = 93;
const REPORT_IP: u32 = 0xe000_0007; // 224.0.0.7

pub struct Reporter {
    me: u32,
    /// The switch-to-switch ports a report goes out of.
    ports: Vec<u16>,
    /// Our reports' sequence numbers, and every (origin, seq) seen, so a
    /// flooded report is passed on once.
    seq: u32,
    seen: HashSet<(u32, u32)>,
}

impl Reporter {
    pub fn new(me: u32, ports: Vec<u16>) -> Self {
        Self { me, ports, seq: 0, seen: HashSet::new() }
    }

    /// A record this switch made: logged here, or reported to the logging
    /// switch by way of every neighbour.
    pub fn originate(&mut self, r: Record, out: &mut Vec<Action>) {
        if self.me == LOGGER {
            out.push(actions::log_write(r.encode()));
            return;
        }
        self.seq += 1;
        let mut p = self.me.to_le_bytes().to_vec();
        p.extend_from_slice(&self.seq.to_le_bytes());
        p.extend_from_slice(&r.encode());
        self.seen.insert((self.me, self.seq));
        self.flood(&p, None, out);
    }

    /// A report out of every port but the one it came in on.
    fn flood(&self, payload: &[u8], skip: Option<u16>, out: &mut Vec<Action>) {
        for port in self.ports.iter().filter(|p| Some(**p) != skip) {
            out.push(actions::inject_packet(*port, REPORT_IP, REPORT_IP, PROTO_REPORT, 1, payload.to_vec()));
        }
    }

    /// A report from another switch: `[origin u32][seq u32][record]`.
    pub fn on_report(&mut self, payload: &[u8], port: u16, out: &mut Vec<Action>) {
        if payload.len() < 8 {
            return;
        }
        let origin = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let seq = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        if !self.seen.insert((origin, seq)) {
            return;
        }
        if self.me == LOGGER {
            out.push(actions::log_write(payload[8..].to_vec()));
        } else {
            self.flood(payload, Some(port), out);
        }
    }
}
