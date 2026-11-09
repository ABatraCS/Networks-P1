use super::{BINS, MAX_PROFILES, TICK_NS, UNKNOWN, matches, record};
use std::collections::{BTreeMap, HashMap};
use switch_program_sdk::*;
pub struct Logger {
    me: u32,
    started: bool,
    last: u16,
    covered: [bool; BINS],
    bad: Vec<u64>,
    invalid: bool,
    previous: Vec<u64>,
    keys: Vec<u64>,
    history: BTreeMap<u32, [u32; BINS]>,
    frozen: bool,
    scanned: usize,
    pending: std::collections::VecDeque<Vec<u8>>,
    finished: bool,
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
                covered: [false; BINS],
                bad: vec![0; 64],
                invalid: false,
                previous: vec![0; 320],
                keys: vec![0; 320],
                history: BTreeMap::new(),
                frozen: false,
                scanned: 0,
                pending: std::collections::VecDeque::new(),
                finished: false,
            },
            setup,
        )
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 2 || self.finished {
            return vec![];
        }
        let mut out = vec![actions::schedule_timer(TICK_NS - ev.now_ns % TICK_NS)];
        if !self.started {
            self.started = true;
            self.invalid = ev.now_ns >= TICK_NS;
            out.push(actions::name_logging_switch());
            return out;
        }
        let tick = ev.now_ns / TICK_NS;
        if tick == 0 {
            self.invalid = true;
            return out;
        }
        if !self.frozen {
            let get = |id| {
                ev.counters
                    .iter()
                    .find(|c| c.id.0 == id)
                    .map(|c| c.values.as_slice())
            };
            if tick <= self.last as u64 {
                self.invalid = true;
            }
            if tick <= BINS as u64 {
                if let (Some(keys), Some(counts), Some(bad)) = (get(1), get(2), get(3)) {
                    if keys.len() == 320 && counts.len() == 320 && bad.len() == 64 {
                        let complete = tick == self.last as u64 + 1;
                        self.covered[tick as usize - 1] = complete;
                        for i in 0..320 {
                            if counts[i] < self.previous[i]
                                || (self.keys[i] != 0 && keys[i] != self.keys[i])
                                || keys[i] > u32::MAX as u64 + 1
                                || (keys[i] == 0 && counts[i] != 0)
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
                                let covered = &self.covered;
                                self.history.entry(ip).or_insert_with(|| {
                                    std::array::from_fn(|s| if covered[s] { 0 } else { UNKNOWN })
                                })[tick as usize - 1] = if complete {
                                    delta.min(UNKNOWN as u64) as u32
                                } else {
                                    UNKNOWN
                                };
                            }
                        }
                        if bad.iter().zip(&self.bad).any(|(a, b)| a < b) {
                            self.invalid = true;
                        }
                        self.previous.copy_from_slice(counts);
                        self.keys.copy_from_slice(keys);
                        self.bad.copy_from_slice(bad);
                        self.last = tick as u16;
                    }
                }
            }
            if tick >= BINS as u64 {
                self.frozen = true;
            }
        }
        if self.frozen {
            // Spread classification across callbacks; no writes until all keys are checked.
            for (ip, n) in self.history.iter().skip(self.scanned).take(64) {
                if matches(n) {
                    if let Some(b) = record(1, *ip, n) {
                        self.pending.push_back(b);
                    } else {
                        self.invalid = true;
                    }
                }
                self.scanned += 1;
            }
            if self.pending.len() > MAX_PROFILES {
                self.invalid = true;
            }
            if self.scanned == self.history.len() {
                if self.invalid {
                    self.pending.clear();
                    out.push(actions::log_write(record(2, 0, &[0; BINS]).unwrap()));
                    self.finished = true;
                } else {
                    // Four 789-byte records plus action envelopes fit the 4096-byte output cap.
                    for _ in 0..4 {
                        if let Some(b) = self.pending.pop_front() {
                            out.push(actions::log_write(b));
                        }
                    }
                    self.finished = self.pending.is_empty();
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(tick: u64, count: u64) -> TimerEvent {
        let mut keys = vec![0; 320];
        keys[2] = 66;
        let mut counts = vec![0; 320];
        counts[2] = count;
        TimerEvent {
            now_ns: tick * TICK_NS,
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
                    values: vec![0; 64],
                },
            ],
        }
    }
    fn capture(mode: u8) -> Vec<u8> {
        let (mut l, _) = Logger::init(2, vec![]);
        l.on_timer(event(0, 0));
        let n = crate::tests::shape(6, 0, 11, 3);
        let mut count = 0;
        let mut log = vec![];
        for tick in 1..400 {
            if tick <= BINS {
                count += n[tick - 1] as u64;
            }
            // Every run of four cycles covers second 19, so mid-run gaps sit at 30 s.
            if mode == 1 && tick == 300 || mode == 5 && tick == 2 {
                continue;
            }
            let mut ev = event(tick as u64, count);
            if mode == 2 && tick == 200 {
                ev.counters[1].values[2] = 0;
            }
            if mode == 3 && tick == 390 {
                ev.counters[2].values[2] = 1;
            }
            if mode == 4 && tick == 300 || mode == 6 && tick == 2 || mode == 7 && tick == 390 {
                ev.counters.pop();
            }
            for action in l.on_timer(ev) {
                if let Action::LogWrite { bytes } = action {
                    log.extend(bytes);
                }
            }
        }
        log
    }
    #[test]
    fn gaps_resets_collisions_and_missing_final_sample() {
        Logger::init(3, vec![]);
        // Gaps remove only their own seconds; a full bucket still logs its resident keys.
        for mode in [0, 1, 3, 4, 5, 6, 7] {
            assert!(crate::detect(&capture(mode)), "mode {mode}");
        }
        assert!(!crate::detect(&capture(2)), "reset key");
    }
    #[test]
    fn max_profiles_are_drained_in_bounded_callbacks() {
        let (mut l, _) = Logger::init(2, vec![]);
        l.started = true;
        l.frozen = true;
        for ip in 0..320 {
            l.history.insert(
                ip,
                if ip < 16 {
                    crate::tests::shape(6, 0, 11, 3)
                } else {
                    [6; BINS]
                },
            );
        }
        let mut log = vec![];
        let mut finished_at = 0;
        for tick in 390..400 {
            let out = l.on_timer(event(tick, 0));
            // Match the SDK's actual response envelope, not raw log bytes alone.
            let encoded = switch_program_sdk::__export::postcard::to_allocvec(&out).unwrap();
            assert!(encoded.len() <= 4096, "{} bytes", encoded.len());
            for a in out {
                if let Action::LogWrite { bytes } = a {
                    log.extend(bytes);
                }
            }
            if l.finished {
                finished_at = tick;
                break;
            }
        }
        assert!(finished_at < 400);
        assert_eq!(log.len(), 16 * crate::RECORD_LEN);
        assert!(crate::detect(&log));
    }
}
