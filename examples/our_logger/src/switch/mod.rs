//! What a switch notices. `dataplane` is the program every packet runs
//! through; this file is the controller's state and its entry points;
//! `measure` turns what the controller hears into records.
//!
//! **Capacity.** Each switch reports the link speed of every port it was
//! told about at start, once, on its third timer: by then the logging
//! switch holds the log and has written CUSTOMERS. Join it to LATENCY on
//! (switch, port) to learn which neighbour a port faces.

pub mod dataplane;
mod measure;

use std::collections::{HashMap, HashSet};
use switch_program_sdk::*;

use crate::log::record::Record;
use crate::log::report::{LOGGER, PROTO_REPORT, Reporter};
use dataplane::{APP_PORT, MAX_CUSTOMERS, PUNT_NEW_PAIR, SLOTS, UNNUMBERED_OFFSET};
use measure::WINDOW_NS;

const TICK_NS: u64 = 100_000_000; // 100 ms
/// The timer CAPACITY goes out on: after the logger's CUSTOMERS (timer 1).
const CAPACITY_TICK: u64 = 2;

pub struct OurLogger {
    me: u32,
    local_ports: Vec<u16>,
    /// Each port's link speed from the host, in kbit/s, parallel to
    /// `local_ports`; empty if the host gave none.
    capacity_kbps: Vec<u32>,
    period_ns: u64,
    customers: Vec<(u32, u8)>,
    /// port -> (the switch on the other end, when we last heard it).
    heard: HashMap<u16, (u32, u64)>,
    silent: HashSet<u16>,
    ticks: u64,
    report: Reporter,
    /// The counters at the last second boundary, and that second.
    last_pkts: Vec<u64>,
    last_bytes: Vec<u64>,
    last_sec: u64,
    /// port -> keepalive delays (us) this window, and when it closes.
    delays: HashMap<u16, Vec<u32>>,
    /// New connections at the last second boundary, per counter slot, and
    /// the pairs punted since.
    last_new: Vec<u64>,
    new_pairs: Vec<(u32, u32)>,
    window_end_ns: u64,
}

impl OurLogger {
    fn new(switch_id: u32, local_ports: Vec<u16>, customers: &[Customer]) -> (Self, ProgramSetup) {
        let customers: Vec<(u32, u8)> =
            customers.iter().take(MAX_CUSTOMERS).map(|c| (c.prefix_addr, c.prefix_len)).collect();
        let setup = dataplane::setup(&customers);
        // Reports go to other switches, never out of a host port.
        let switch_ports = local_ports.iter().copied().filter(|p| *p < APP_PORT).collect();
        let me = Self {
            me: switch_id,
            local_ports,
            capacity_kbps: Vec::new(),
            period_ns: TICK_NS,
            customers,
            heard: HashMap::new(),
            silent: HashSet::new(),
            ticks: 0,
            report: Reporter::new(switch_id, switch_ports),
            last_pkts: vec![0; SLOTS as usize],
            last_bytes: vec![0; SLOTS as usize],
            last_sec: 0,
            delays: HashMap::new(),
            last_new: vec![0; UNNUMBERED_OFFSET as usize],
            new_pairs: Vec::new(),
            window_end_ns: WINDOW_NS,
        };
        (me, setup)
    }
}

impl SwitchProgram for OurLogger {
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let (mut me, setup) = Self::new(input.switch_id, input.local_ports, &input.customers);
        me.capacity_kbps = input.port_capacity_bps.iter().map(|b| (b / 1_000).min(u32::MAX as u64) as u32).collect();
        if let Some(h) = input.harness {
            me.period_ns = h.keepalive_period_ns;
        }
        (me, setup)
    }

    fn init(switch_id: u32, local_ports: Vec<u16>) -> (Self, ProgramSetup) {
        Self::new(switch_id, local_ports, &[])
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        if ev.reason == PuntReason::Custom(PUNT_NEW_PAIR) {
            self.new_pairs.push((ev.ip_src, ev.ip_dst));
        } else if ev.ip_proto == PROTO_REPORT {
            self.report.on_report(&ev.payload, ev.ingress_port, &mut out);
        } else if let Some(k) = keepalive(&ev.payload) {
            // `arrived_ns` is when the packet reached the switch; `now_ns`
            // is later, when the punt came through to us.
            self.heard.insert(ev.ingress_port, (k.switch, ev.arrived_ns));
            let us = ev.arrived_ns.saturating_sub(k.sent_ns) / 1_000;
            self.delays.entry(ev.ingress_port).or_default().push(us.min(u32::MAX as u64) as u32);
        }
        out
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = Vec::new();
        if self.me == LOGGER {
            // Ask for the log at time zero; the customer list goes first,
            // on the next timer, once the log is ours.
            match self.ticks {
                0 => out.push(actions::name_logging_switch()),
                1 => out.push(actions::log_write(Record::Customers(self.customers.clone()).encode())),
                _ => {}
            }
        }
        if self.ticks == CAPACITY_TICK && !self.capacity_kbps.is_empty() {
            let ports = self.local_ports.iter().copied().zip(self.capacity_kbps.iter().copied()).collect();
            self.report.originate(Record::Capacity { switch: self.me as u8, ports }, &mut out);
        }
        self.ticks += 1;
        self.watch_links(ev.now_ns, &mut out);
        self.count_traffic(ev.now_ns, &ev.counters, &mut out);
        self.report_latency(ev.now_ns, &mut out);
        // Aim at the next 100 ms mark: an action lands a control delay
        // after the call, so a plain TICK_NS drifts and a second would
        // sometimes hold nine ticks.
        out.push(actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_fifteen_customers_are_kept() {
        let customers: Vec<Customer> = (0..20)
            .map(|k| Customer { prefix_addr: 0x0a00_0000 + (k << 8), prefix_len: 24, cca: Cca::Withheld, ask_bps: None })
            .collect();
        let (me, _) = OurLogger::new(1, vec![0, 1, 100], &customers);
        assert_eq!(me.customers.len(), MAX_CUSTOMERS);
    }
}
