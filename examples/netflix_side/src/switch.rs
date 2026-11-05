use super::Row;
use std::collections::HashMap;
use switch_program_sdk::*;
pub struct Logger {
    me: u32,
    started: bool,
    previous: Vec<Vec<u64>>,
    last: u16,
}
fn stage(body: &str) -> String {
    let lines: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut labels = HashMap::new();
    let mut i = 0;
    for line in &lines {
        if let Some(l) = line.strip_suffix(':') {
            labels.insert(l, i);
        } else {
            i += 1;
        }
    }
    let code = lines
        .into_iter()
        .filter(|s| !s.ends_with(':'))
        .map(|s| {
            if let Some((a, b)) = s.split_once("-> @") {
                format!("{a}-> {}", labels[b])
            } else {
                s.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("stage alu=64 mem=8\n{code}\n")
}

impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == 3 {
            for id in 1..=6 {
                setup.declare_counter_array(id, 32);
            }
            setup.declare_register_array(1, 32);
            setup.declare_register_array(2, 32);
            let code = stage(
                "
    const r0, 1
    const r1, 0
    load r2, kind
    const r3, 4
    eq r4, r2, r3
    bif r4 -> @ack
    eq r4, r2, r1
    bif r4 -> @data
    bif r0 -> @end
    ack:
    load r5, harness_egress
    const r6, 101
    lt r7, r5, r6
    bif r7 -> @end
    sub r5, r5, r6
    const r6, 32
    lt r7, r5, r6
    bif r7 -> @ackcount
    bif r0 -> @end
    ackcount:
    counter c3[r5], r0
    bif r0 -> @end
    data:
    load r5, ingress_port
    const r6, 100
    lt r7, r5, r6
    bif r7 -> @end
    sub r5, r5, r6
    const r6, 32
    lt r7, r5, r6
    bif r7 -> @proto
    bif r0 -> @end
    proto:
    load r6, ip_proto
    const r7, 6
    eq r8, r6, r7
    bif r8 -> @size
    bif r0 -> @end
    size:
    load r6, size
    rread a2[r5] -> r7
    lt r8, r6, r7
    bif r8 -> @small
    rwrite a2[r5], r6
    bif r0 -> @main
    main:
    counter c1[r5], r0
    counter c6[r5], r6
    load r9, ip_dst
    rwrite a1[r5], r9
    bif r0 -> @end
    small:
    counter c2[r5], r0
    counter c5[r5], r6
    load r9, ip_dst
    rread a1[r5] -> r10
    eq r11, r9, r10
    bif r11 -> @end
    counter c4[r5], r0
    end:
    noop
   ",
            );
            setup.set_program(text::parse_tiny_program(&code).unwrap());
        }
        (
            Self {
                me,
                started: false,
                previous: vec![vec![0; 32]; 6],
                last: 0,
            },
            setup,
        )
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 3 {
            return vec![];
        }
        let mut out = vec![actions::schedule_timer(
            1_000_000_000 - ev.now_ns % 1_000_000_000,
        )];
        if !self.started {
            self.started = true;
            out.push(actions::name_logging_switch());
            return out;
        }
        let sec = (ev.now_ns / 1_000_000_000) as u16;
        if !(1..=39).contains(&sec) {
            return out;
        }
        let counters: Vec<_> = (1..=6)
            .map(|id| {
                ev.counters
                    .iter()
                    .find(|c| c.id.0 == id)
                    .map(|c| c.values.clone())
                    .unwrap_or_default()
            })
            .collect();
        let valid = sec == self.last + 1 && counters.iter().all(|c| c.len() == 32);
        self.last = sec;
        if !valid {
            out.push(actions::log_write(
                Row {
                    sec,
                    port: 255,
                    n: [0; 6],
                }
                .encode(),
            ));
            return out;
        }
        // Include quiet ports: absence must never be confused with zero traffic.
        let mut bytes = Vec::new();
        for port in 0..32 {
            let mut n = [0; 6];
            for k in 0..6 {
                n[k] = counters[k][port]
                    .saturating_sub(self.previous[k][port])
                    .min(u32::MAX as u64) as u32;
            }
            if counters.iter().any(|c| c[port] > 0) {
                bytes.extend(
                    Row {
                        sec,
                        port: port as u8,
                        n,
                    }
                    .encode(),
                );
            }
        }
        // A heartbeat proves capture occurred even before a sender starts.
        if bytes.len() > 8 * 29 {
            bytes = Row {
                sec,
                port: 255,
                n: [0; 6],
            }
            .encode();
        }
        bytes.extend(
            Row {
                sec,
                port: 254,
                n: [0; 6],
            }
            .encode(),
        );
        self.previous = counters;
        out.push(actions::log_write(bytes));
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assembles() {
        Logger::init(3, vec![]);
        Logger::init(8, vec![]);
    }
    fn event(sec: u64, ports: usize) -> TimerEvent {
        TimerEvent {
            now_ns: sec * 1_000_000_000,
            port_drops: vec![],
            counters: (1..=6)
                .map(|id| {
                    let mut values = vec![0; 32];
                    if id == 1 {
                        for v in &mut values[..ports] {
                            *v = 400;
                        }
                    }
                    wire::CounterSnapshotW {
                        id: wire::CounterArrayIdW(id),
                        values,
                    }
                })
                .collect(),
        }
    }
    fn rows(actions: Vec<Action>) -> Vec<Row> {
        actions
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => Row::decode(&bytes).unwrap(),
                _ => vec![],
            })
            .collect()
    }
    #[test]
    fn quiet_ports_emit_zeros_and_capacity_is_bounded() {
        for ports in [0, 1, 8, 9] {
            let (mut logger, _) = Logger::init(3, vec![]);
            logger.on_timer(event(0, ports));
            let first = rows(logger.on_timer(event(1, ports)));
            assert_eq!(first.iter().any(|r| r.port == 255), ports > 8);
            assert!(first.len() * 29 <= 261);
            let second = rows(logger.on_timer(event(2, ports)));
            if ports <= 8 {
                assert_eq!(second.len(), ports + 1);
                assert!(second.iter().all(|r| r.n == [0; 6]));
            }
        }
    }
    #[test]
    fn missing_timer_or_counter_array_invalidates_capture() {
        for mode in [0, 1] {
            let (mut logger, _) = Logger::init(3, vec![]);
            logger.on_timer(event(0, 1));
            let mut ev = event(if mode == 0 { 2 } else { 1 }, 1);
            if mode == 1 {
                ev.counters.pop();
            }
            assert!(rows(logger.on_timer(ev)).iter().any(|r| r.port == 255));
        }
    }
}
