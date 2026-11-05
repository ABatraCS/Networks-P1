use super::Snapshot;
use std::collections::{BTreeMap, HashMap};
use switch_program_sdk::*;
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
const REPORT: u8 = 95;
pub struct Logger {
    me: u32,
    port: Option<u16>,
    bad: bool,
    started: bool,
    drops: [u64; 8],
    last_sec: u32,
    history: Vec<Snapshot>,
    seen: BTreeMap<(u8, u32), Snapshot>,
    bytes: usize,
}
impl Logger {
    fn write(&mut self, r: Snapshot, out: &mut Vec<Action>) {
        let key = (r.side, r.sec);
        if self.seen.get(&key) == Some(&r) {
            return;
        }
        let b = r.encode();
        if self.bytes + b.len() <= 24576 {
            self.bytes += b.len();
            self.seen.insert(key, r);
            out.push(actions::log_write(b));
        }
    }
}
impl SwitchProgram for Logger {
    fn init(me: u32, ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut p = ProgramSetup::new();
        p.declare_counter_array(1, 32);
        let code = stage(&format!(
            "
            const r0, 1
            load r1, kind
            const r2, {KIND_KEEPALIVE}
            eq r3, r1, r2
            bif r3 -> @keep
            load r2, ip_proto
            const r3, {REPORT}
            eq r4, r2, r3
            bif r4 -> @report
            const r2, 0
            const r5, 0
            eq r3, r1, r2
            bif r3 -> @count
            const r2, 4
            eq r3, r1, r2
            const r5, 8
            bif r3 -> @count
            bif r0 -> @end
            keep:
            punt 1
            report:
            punt 2
            count:
            load r1, ingress_port
            const r2, 8
            lt r3, r1, r2
            bif r3 -> @rx
            bif r0 -> @tx
            rx:
            add r3, r1, r5
            counter c1[r3], r0
            tx:
            load r1, harness_egress
            const r2, 0
            eq r3, r1, r2
            bif r3 -> @end
            sub r1, r1, r0
            const r2, 8
            lt r3, r1, r2
            bif r3 -> @offer
            bif r0 -> @end
            offer:
            const r2, 16
            add r3, r1, r2
            add r3, r3, r5
            counter c1[r3], r0
            end:
            noop
        "
        ));
        p.set_program(text::parse_tiny_program(&code).unwrap());
        (
            Self {
                me,
                port: None,
                bad: ports.iter().any(|p| *p >= 8 && *p < 100),
                started: false,
                drops: [0; 8],
                last_sec: 0,
                history: vec![],
                seen: BTreeMap::new(),
                bytes: 0,
            },
            p,
        )
    }
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = vec![];
        if ![11, 12].contains(&self.me) {
            return out;
        }
        if ev.ip_proto == REPORT {
            if self.me == 11 && self.port == Some(ev.ingress_port) {
                if let Some(rows) = Snapshot::decode(&ev.payload) {
                    for r in rows {
                        if r.side == 12 {
                            self.write(r, &mut out);
                        }
                    }
                }
            }
        } else if let Some(k) = keepalive(&ev.payload) {
            if k.switch == 23 - self.me {
                if self.port.is_some_and(|p| p != ev.ingress_port) {
                    self.bad = true;
                }
                self.port = Some(ev.ingress_port);
            }
        }
        out
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = vec![actions::schedule_timer(
            100_000_000 - ev.now_ns % 100_000_000,
        )];
        if !self.started {
            self.started = true;
            if self.me == 11 {
                out.push(actions::name_logging_switch());
            }
        }
        if ![11, 12].contains(&self.me) {
            return out;
        }
        for d in &ev.port_drops {
            if (d.port as usize) < 8 {
                self.drops[d.port as usize] += d.dropped as u64;
            }
        }
        let sec = ((ev.now_ns + 1_000_000) / 1_000_000_000) as u32;
        let Some(port) = self.port.filter(|p| *p < 8) else {
            return out;
        };
        if sec > self.last_sec && sec <= 39 {
            self.last_sec = sec;
            let c = ev
                .counters
                .iter()
                .find(|c| c.id.0 == 1)
                .map(|c| c.values.as_slice());
            let p = port as usize;
            let (counts, invalid) = match c {
                Some(c) if c.len() == 32 => ([c[p + 16], c[p + 24], c[p], c[p + 8]], self.bad),
                _ => ([0; 4], true),
            };
            let r = Snapshot {
                side: self.me as u8,
                port: port as u8,
                invalid,
                sec,
                at_ms: (ev.now_ns / 1_000_000) as u32,
                counts,
                drops: self.drops[p],
            };
            if self.me == 11 {
                self.write(r, &mut out);
            } else {
                self.history.push(r);
                if self.history.len() > 3 {
                    self.history.remove(0);
                }
                out.push(actions::inject_packet(
                    port,
                    0xe0000007,
                    0xe0000007,
                    REPORT,
                    1,
                    self.history.iter().flat_map(Snapshot::encode).collect(),
                ));
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assembly() {
        for me in [0, 11, 12] {
            let (_, p) = Logger::init(me, vec![0, 1, 100]);
            assert_eq!(p.into_wire().program.stages.len(), 1);
        }
    }
}
