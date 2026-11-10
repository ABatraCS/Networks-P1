//! The controller: every switch reports its host ports' run totals every
//! 4 s; reports flood over switch links to the logging switch.

use crate::program::{COUNTER_ID, COUNTER_SLOTS, PROGRAM, PROTO_REPORT, REGISTER_ID, REGISTER_SLOTS};
use crate::record::{PortRuns, Report, encode};
use std::collections::HashSet;
use switch_program_sdk::*;

/// Vault's switch in the truth runs [claude]: the expected egg's own
/// counts are logged without crossing a link.
pub const LOGGER: u32 = 3;
pub const PERIOD_NS: u64 = 4_000_000_000;
/// Switch `me` reports `(me % 16) * STAGGER_NS` past each period boundary,
/// so reports reach the logger spread out, not all at once.
pub const STAGGER_NS: u64 = 250_000_000;
const DECISECOND_NS: u64 = 100_000_000;
const REPORT_IP: u32 = 0xe000_0007; // 224.0.0.7
/// Ports below this lead to other switches; host ports start here.
const HOST_PORTS: u16 = 100;
/// A flooded report: `[origin u32 LE][seq u32 LE][record]`.
const FLOOD_HEADER: usize = 8;

pub struct Logger {
    me: u32,
    switch_ports: Vec<u16>,
    started: bool,
    seq: u32,
    /// Every (origin, seq) seen, so a flooded report is passed on once.
    seen: HashSet<(u32, u32)>,
}

/// Delay from `now_ns` to this switch's next report slot, always ahead.
pub fn next_report_delay(me: u32, now_ns: u64) -> u64 {
    let offset = (me as u64 % 16) * STAGGER_NS;
    PERIOD_NS - (now_ns + PERIOD_NS - offset) % PERIOD_NS
}

/// The report for one timer's counter snapshot: every tracked port with a
/// closed run. `None` without the counter array or without any closed run.
pub fn report(me: u32, now_ns: u64, counters: &[wire::CounterSnapshotW]) -> Option<Report> {
    let values = &counters.iter().find(|c| c.id.0 == COUNTER_ID)?.values;
    if values.len() != COUNTER_SLOTS {
        return None;
    }
    let clamp = |n: u64| n.min(u32::MAX as u64) as u32;
    let ports: Vec<PortRuns> = values
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, cell)| cell[0] > 0)
        .map(|(port, cell)| PortRuns { port: port as u8, runs: clamp(cell[0]), odd: clamp(cell[1]) })
        .collect();
    let at_ds = (now_ns / DECISECOND_NS).min(u16::MAX as u64) as u16;
    (!ports.is_empty()).then(|| Report { switch: me as u8, at_ds, ports })
}

impl Logger {
    /// A record this switch made: logged here, or flooded toward the logger.
    fn originate(&mut self, record: Vec<u8>, out: &mut Vec<Action>) {
        if self.me == LOGGER {
            out.push(actions::log_write(record));
            return;
        }
        self.seq += 1;
        self.seen.insert((self.me, self.seq));
        let payload = [self.me.to_le_bytes().as_slice(), &self.seq.to_le_bytes(), &record].concat();
        self.flood(&payload, None, out);
    }

    fn flood(&self, payload: &[u8], skip: Option<u16>, out: &mut Vec<Action>) {
        out.extend(
            self.switch_ports
                .iter()
                .filter(|&&port| Some(port) != skip)
                .map(|&port| actions::inject_packet(port, REPORT_IP, REPORT_IP, PROTO_REPORT, 1, payload.to_vec())),
        );
    }

    fn on_report(&mut self, payload: &[u8], port: u16, out: &mut Vec<Action>) {
        let Some((header, record)) = payload.split_at_checked(FLOOD_HEADER) else {
            return;
        };
        let origin = u32::from_le_bytes(header[0..4].try_into().unwrap());
        let seq = u32::from_le_bytes(header[4..8].try_into().unwrap());
        if !self.seen.insert((origin, seq)) {
            return;
        }
        if self.me == LOGGER {
            out.push(actions::log_write(record.to_vec()));
        } else {
            self.flood(payload, Some(port), out);
        }
    }
}

impl SwitchProgram for Logger {
    fn init(me: u32, ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        setup.declare_register_array(REGISTER_ID, REGISTER_SLOTS);
        setup.declare_counter_array(COUNTER_ID, COUNTER_SLOTS as u32);
        setup.set_program(text::parse_tiny_program(PROGRAM).expect("echo program assembles"));
        let switch_ports = ports.into_iter().filter(|&port| port < HOST_PORTS).collect();
        (Self { me, switch_ports, started: false, seq: 0, seen: HashSet::new() }, setup)
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = vec![actions::schedule_timer(next_report_delay(self.me, ev.now_ns))];
        if !self.started {
            self.started = true;
            if self.me == LOGGER {
                out.push(actions::name_logging_switch());
            }
            return out;
        }
        // No report this period leaves a longer interval for the detector, never a zero.
        if let Some(report) = report(self.me, ev.now_ns, &ev.counters) {
            self.originate(encode(&report), &mut out);
        }
        out
    }

    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = Vec::new();
        if ev.ip_proto == PROTO_REPORT {
            self.on_report(&ev.payload, ev.ingress_port, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::{PORTS, decode};

    const PORTS_S7: [u16; 6] = [0, 1, 2, 3, 100, 101];

    fn timer(now_ns: u64, counts: Option<Vec<u64>>) -> TimerEvent {
        TimerEvent {
            now_ns,
            port_drops: vec![],
            counters: counts.into_iter().map(|values| wire::CounterSnapshotW { id: wire::CounterArrayIdW(COUNTER_ID), values }).collect(),
        }
    }

    fn punt(port: u16, proto: u8, payload: Vec<u8>) -> PuntEvent {
        PuntEvent {
            now_ns: 0,
            switch_id: 0,
            ingress_port: port,
            reason: wire::PuntReasonW::Custom(crate::program::PUNT_REPORT),
            packet_size: payload.len() as u64,
            ip_src: REPORT_IP,
            ip_dst: REPORT_IP,
            ip_proto: proto,
            ip_ttl: 1,
            payload,
            seq: 0,
            harness_egress: None,
            arrived_ns: 0,
        }
    }

    /// Counter values with (port offset, runs, odd) set.
    fn counts(cells: &[(usize, u64, u64)]) -> Vec<u64> {
        let mut values = vec![0; COUNTER_SLOTS];
        for &(port, runs, odd) in cells {
            (values[2 * port], values[2 * port + 1]) = (runs, odd);
        }
        values
    }

    fn logged(actions: &[Action]) -> Vec<u8> {
        actions.iter().flat_map(|a| if let Action::LogWrite { bytes } = a { bytes.clone() } else { vec![] }).collect()
    }

    fn injected(actions: &[Action]) -> Vec<(u16, Vec<u8>)> {
        actions
            .iter()
            .filter_map(|a| match a {
                Action::InjectPacket { port, ip_proto, payload, .. } if *ip_proto == PROTO_REPORT => Some((port.0, payload.clone())),
                _ => None,
            })
            .collect()
    }

    fn started(me: u32) -> Logger {
        let (mut logger, _) = Logger::init(me, PORTS_S7.to_vec());
        logger.on_timer(timer(0, Some(vec![0; COUNTER_SLOTS])));
        logger
    }

    #[test]
    fn every_switch_gets_the_three_stage_program_and_its_two_arrays() {
        for me in 0..15 {
            let setup = Logger::init(me, PORTS_S7.to_vec()).1.into_wire();
            assert_eq!(setup.program.stages.len(), 3);
            assert_eq!(setup.registers.iter().map(|r| (r.id.0, r.size)).collect::<Vec<_>>(), [(REGISTER_ID, REGISTER_SLOTS)]);
            assert_eq!(setup.counters.iter().map(|c| (c.id.0, c.size)).collect::<Vec<_>>(), [(COUNTER_ID, COUNTER_SLOTS as u32)]);
        }
    }

    #[test]
    fn the_first_timer_names_s3_the_logging_switch_and_logs_nothing() {
        for me in 0..15 {
            let (mut logger, _) = Logger::init(me, PORTS_S7.to_vec());
            let out = logger.on_timer(timer(0, Some(counts(&[(4, 9, 0)]))));
            assert_eq!(out.iter().any(|a| matches!(a, Action::NameLoggingSwitch)), me == LOGGER);
            assert!(logged(&out).is_empty() && injected(&out).is_empty());
        }
    }

    #[test]
    fn each_switch_reports_on_its_own_quarter_second_slot_of_every_four_seconds() {
        assert_eq!(next_report_delay(0, 0), PERIOD_NS);
        assert_eq!(next_report_delay(3, 0), 750_000_000);
        assert_eq!(next_report_delay(3, 750_000_000), PERIOD_NS);
        assert_eq!(next_report_delay(3, 760_000_000), PERIOD_NS - 10_000_000, "a late timer realigns");
        assert_eq!(next_report_delay(14, 4_000_000_000), 3_500_000_000);
        assert_eq!(next_report_delay(16, 1), PERIOD_NS - 1);
        let out = started(3).on_timer(timer(4_750_000_000, Some(vec![0; COUNTER_SLOTS])));
        assert!(matches!(out[0], Action::ScheduleTimer { delay_ns: PERIOD_NS }));
    }

    #[test]
    fn a_report_lists_every_port_with_a_closed_run_and_leaves_idle_ports_out() {
        let r = report(9, 8_250_000_000, &timer(0, Some(counts(&[(0, 400, 400), (4, 210, 0), (31, 1, 1)]))).counters).unwrap();
        assert_eq!((r.switch, r.at_ds), (9, 82));
        assert_eq!(
            r.ports,
            [PortRuns { port: 0, runs: 400, odd: 400 }, PortRuns { port: 4, runs: 210, odd: 0 }, PortRuns { port: 31, runs: 1, odd: 1 }]
        );
    }

    #[test]
    fn no_closed_run_a_missing_array_or_a_short_array_reports_nothing() {
        let empty = timer(0, Some(vec![0; COUNTER_SLOTS]));
        assert_eq!(report(9, 0, &empty.counters), None);
        assert_eq!(report(9, 0, &timer(0, None).counters), None);
        assert_eq!(report(9, 0, &timer(0, Some(vec![5; COUNTER_SLOTS - 1])).counters), None);
        let out = started(9).on_timer(timer(4_000_000_000, None));
        assert!(logged(&out).is_empty() && injected(&out).is_empty());
    }

    #[test]
    fn the_logger_writes_its_own_report_without_flooding_it() {
        let out = started(LOGGER).on_timer(timer(4_750_000_000, Some(counts(&[(4, 210, 0)]))));
        assert!(injected(&out).is_empty());
        let reports = decode(&logged(&out));
        assert_eq!(reports.len(), 1);
        assert_eq!((reports[0].switch, reports[0].at_ds, reports[0].ports[0].runs), (3, 47, 210));
    }

    #[test]
    fn other_switches_flood_their_report_on_switch_ports_only() {
        let out = started(7).on_timer(timer(5_750_000_000, Some(counts(&[(1, 50, 50)]))));
        assert!(logged(&out).is_empty());
        let sent = injected(&out);
        assert_eq!(sent.iter().map(|(p, _)| *p).collect::<Vec<_>>(), [0, 1, 2, 3]);
        let payload = &sent[0].1;
        assert_eq!(payload[..FLOOD_HEADER], [7, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(decode(&payload[FLOOD_HEADER..])[0].switch, 7);
        assert!(sent.iter().all(|(_, p)| p == payload));
    }

    #[test]
    fn a_relayed_report_goes_on_once_and_never_back_the_way_it_came() {
        let mut relay = started(8);
        let payload = [vec![7, 0, 0, 0, 1, 0, 0, 0], encode(&Report { switch: 7, at_ds: 57, ports: vec![] })].concat();
        let first = injected(&relay.on_punt(punt(2, PROTO_REPORT, payload.clone())));
        assert_eq!(first.iter().map(|(p, _)| *p).collect::<Vec<_>>(), [0, 1, 3]);
        assert!(first.iter().all(|(_, p)| *p == payload));
        assert!(relay.on_punt(punt(1, PROTO_REPORT, payload)).is_empty());
    }

    #[test]
    fn the_logger_writes_each_relayed_report_once() {
        let mut logger = started(LOGGER);
        let record = encode(&Report { switch: 7, at_ds: 57, ports: vec![PortRuns { port: 1, runs: 50, odd: 50 }] });
        let payload = [vec![7, 0, 0, 0, 1, 0, 0, 0], record.clone()].concat();
        let out = logger.on_punt(punt(2, PROTO_REPORT, payload.clone()));
        assert_eq!(logged(&out), record);
        assert!(injected(&out).is_empty());
        assert!(logger.on_punt(punt(0, PROTO_REPORT, payload)).is_empty());
    }

    #[test]
    fn short_payloads_and_other_protocols_are_ignored() {
        let mut logger = started(LOGGER);
        assert!(logger.on_punt(punt(2, PROTO_REPORT, vec![7, 0, 0])).is_empty());
        assert!(logger.on_punt(punt(2, 6, [vec![7, 0, 0, 0, 1, 0, 0, 0], vec![0xec]].concat())).is_empty());
    }

    #[test]
    fn the_worst_timer_and_relay_fit_the_4096_byte_abi() {
        let mut ev = timer(39_750_000_000, Some(vec![u32::MAX as u64; COUNTER_SLOTS]));
        ev.port_drops = (0..16)
            .map(|_| wire::PortDropsW { port: u16::MAX, dropped: u32::MAX, policy: u32::MAX, queues: vec![u32::MAX; 2] })
            .collect();
        assert!(postcard::to_allocvec(&ev).unwrap().len() <= 4096 - 512);
        let mut reporter = started(7);
        let out = reporter.on_timer(ev);
        assert!(postcard::to_allocvec(&out).unwrap().len() <= 4096);
        let full = &injected(&out)[0].1;
        assert_eq!(decode(&full[FLOOD_HEADER..])[0].ports.len(), PORTS);
        let mut relay = started(8);
        let relayed = relay.on_punt(punt(9, PROTO_REPORT, full.clone()));
        assert!(postcard::to_allocvec(&punt(9, PROTO_REPORT, full.clone())).unwrap().len() <= 4096 - 512);
        assert!(postcard::to_allocvec(&relayed).unwrap().len() <= 4096);
    }
}
