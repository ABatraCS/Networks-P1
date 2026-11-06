use super::{SECONDS, UNKNOWN, matches, record};
use std::collections::{BTreeMap, HashMap};
use switch_program_sdk::*;
pub struct Logger {
    me: u32,
    started: bool,
    last: u8,
    covered: [bool; SECONDS],
    bad: Vec<u64>,
    invalid: bool,
    previous: Vec<u64>,
    keys: Vec<u64>,
    history: BTreeMap<u32, [u32; SECONDS]>,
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
        if me == 2 {
            setup.declare_register_array(1, 320);
            setup.declare_counter_array(1, 320);
            setup.declare_counter_array(2, 320);
            setup.declare_counter_array(3, 64);
            let mut code = stage(
                "
 const r0, 1
 const r1, 0
 load r2, kind
 eq r3, r2, r1
 bif r3 -> @proto
 bif r0 -> @end
 proto:
 load r2, ip_proto
 const r3, 17
 eq r4, r2, r3
 bif r4 -> @host
 bif r0 -> @end
 host:
 load r2, ingress_port
 const r3, 100
 lt r4, r2, r3
 bif r4 -> @end
 storem m1, r0
 end:
 noop
 ",
            );
            code += &stage(
                "
 loadm r0, m1
 const r1, 0
 eq r2, r0, r1
 bif r2 -> @end
 load r3, ip_src
 const r4, 1
 add r3, r3, r4
 const r5, 63
 and r6, r3, r5
 rread a1[r6] -> r7
 eq r8, r7, r1
 bif r8 -> @new
 eq r8, r7, r3
 bif r8 -> @count
 const r9, 64
 add r6, r6, r9
 rread a1[r6] -> r7
 eq r8, r7, r1
 bif r8 -> @new
 eq r8, r7, r3
 bif r8 -> @count
 add r6, r6, r9
 rread a1[r6] -> r7
 eq r8, r7, r1
 bif r8 -> @new
 eq r8, r7, r3
 bif r8 -> @count
 add r6, r6, r9
 rread a1[r6] -> r7
 eq r8, r7, r1
 bif r8 -> @new
 eq r8, r7, r3
 bif r8 -> @count
 add r6, r6, r9
 rread a1[r6] -> r7
 eq r8, r7, r1
 bif r8 -> @new
 eq r8, r7, r3
 bif r8 -> @count
 and r10, r6, r5
 counter c3[r10], r4
 bif r4 -> @end
 new:
 rwrite a1[r6], r3
 counter c1[r6], r3
 count:
 counter c2[r6], r4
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
                last: 0,
                covered: [false; SECONDS],
                bad: vec![0; 64],
                invalid: false,
                previous: vec![0; 320],
                keys: vec![0; 320],
                history: BTreeMap::new(),
            },
            setup,
        )
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 2 {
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
        let sec = ev.now_ns / 1_000_000_000;
        if !(1..=39).contains(&sec) {
            return out;
        }
        let get = |id| {
            ev.counters
                .iter()
                .find(|c| c.id.0 == id)
                .map(|c| c.values.as_slice())
        };
        if sec <= self.last as u64 {
            self.invalid = true;
        }
        if let (Some(keys), Some(counts), Some(bad)) = (get(1), get(2), get(3)) {
            if keys.len() == 320 && counts.len() == 320 && bad.len() == 64 {
                let complete = sec == self.last as u64 + 1;
                self.covered[sec as usize - 1] = complete;
                for i in 0..320 {
                    if counts[i] < self.previous[i]
                        || (self.keys[i] != 0 && keys[i] != self.keys[i])
                        || keys[i] > u32::MAX as u64 + 1
                    {
                        self.invalid = true;
                        continue;
                    }
                    if keys[i] > 0 {
                        let ip = (keys[i] - 1) as u32;
                        let delta = counts[i] - self.previous[i];
                        if delta >= UNKNOWN as u64 {
                            self.invalid = true;
                        }
                        let initial =
                            std::array::from_fn(|s| if self.covered[s] { 0 } else { UNKNOWN });
                        self.history.entry(ip).or_insert(initial)[sec as usize - 1] = if complete {
                            delta.min(UNKNOWN as u64) as u32
                        } else {
                            UNKNOWN
                        };
                    }
                }
                self.previous = counts.to_vec();
                self.keys = keys.to_vec();
                self.bad = bad.to_vec();
                self.last = sec as u8;
            }
        }
        // No heartbeat writes. Unknown intervals remain explicit in each final profile.
        if sec == 39 {
            let profiles: Vec<_> = self
                .history
                .iter()
                .filter(|(ip, n)| self.bad[((**ip as u64 + 1) & 63) as usize] == 0 && matches(n))
                .collect();
            if profiles.len() > 16 {
                self.invalid = true;
            }
            if self.invalid {
                out.push(actions::log_write(record(2, 39, 0, &[0; SECONDS])));
            } else {
                for (ip, n) in profiles {
                    out.push(actions::log_write(record(1, 39, *ip, n)));
                }
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assembles() {
        Logger::init(2, vec![]);
        Logger::init(3, vec![]);
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;
    fn event(sec: u64, count: u64, collision: bool) -> TimerEvent {
        let mut keys = vec![0; 320];
        keys[2] = 66; // IP 65, bucket 2.
        let mut counts = vec![0; 320];
        counts[2] = count;
        let mut bad = vec![0; 64];
        bad[2] = u64::from(collision);
        TimerEvent {
            now_ns: sec * 1_000_000_000,
            port_drops: vec![],
            counters: vec![
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(1),
                    values: keys,
                },
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(2),
                    values: counts,
                },
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(3),
                    values: bad,
                },
            ],
        }
    }
    fn capture(mode: u8) -> Vec<u8> {
        let (mut logger, _) = Logger::init(2, vec![]);
        logger.on_timer(event(0, 0, false));
        let mut count = 0;
        let mut log = Vec::new();
        for sec in 1..=39 {
            count += match (sec - 1) % 5 {
                0 => 0,
                1 => 94,
                _ => 47,
            };
            if (mode == 1 && sec == 20) || (mode == 5 && sec == 2) {
                continue;
            }
            let mut ev = event(
                sec,
                if mode == 2 && sec == 20 { 0 } else { count },
                mode == 3 && sec == 39,
            );
            if (mode == 4 && sec == 20) || (mode == 6 && sec == 2) || (mode == 7 && sec == 39) {
                ev.counters.pop();
            }
            for a in logger.on_timer(ev) {
                if let Action::LogWrite { bytes } = a {
                    log.extend(bytes);
                }
            }
        }
        log
    }
    #[test]
    fn rejects_missing_reset_collision_and_absent_arrays() {
        for mode in [0, 5, 6, 7] {
            assert!(crate::detect(&capture(mode)), "mode {mode}");
        }
        for mode in 1..=4 {
            assert!(!crate::detect(&capture(mode)), "mode {mode}");
        }
    }
}
