use super::{stage::stage, *};
use std::collections::VecDeque;
use switch_program_sdk::*;
const TICK: u64 = 100_000_000;
pub struct Logger {
    me: u32,
    started: bool,
    peer: Option<u16>,
    capacity: u64,
    caps: [u64; 100],
    invalid: bool,
    samples: Vec<Option<(u32, [u64; 64])>>,
    keys: [u64; 64],
    routes: [u64; 64],
    bad: [u64; 64],
    pending: VecDeque<Vec<u8>>,
    frozen: bool,
}
impl Logger {
    fn freeze(&mut self) {
        self.frozen = true;
        if self.samples.len() != BINS + 1 || self.peer.is_none() || self.capacity != CAPACITY {
            self.invalid = true;
        }
        let mut sources = vec![];
        if !self.invalid {
            for slot in 0..64 {
                if self.keys[slot] == 0
                    || self.bad[slot] != 0
                    || self.routes[slot] != self.peer.unwrap() as u64 + 1
                {
                    continue;
                }
                if self.keys[slot] > u32::MAX as u64 + 1 {
                    self.invalid = true;
                    break;
                }
                let mut bytes = [UNKNOWN; BINS];
                for (i, pair) in self.samples.windows(2).enumerate() {
                    let (Some(a), Some(b)) = (&pair[0], &pair[1]) else {
                        continue;
                    };
                    let Some(delta) = b.1[slot].checked_sub(a.1[slot]) else {
                        self.invalid = true;
                        break;
                    };
                    if delta >= UNKNOWN as u64 {
                        self.invalid = true;
                        break;
                    }
                    bytes[i] = delta as u32;
                }
                if bytes.iter().any(|b| *b > 0 && *b != UNKNOWN) {
                    sources.push(Source {
                        ip: (self.keys[slot] - 1) as u32,
                        host: 100 + slot as u16,
                        bytes,
                    });
                }
            }
        }
        if sources.len() > MAX_SOURCES {
            self.invalid = true;
        }
        if self.invalid {
            self.pending.push_back(b"BAD1".to_vec());
            return;
        }
        let c = Capture {
            port: self.peer.unwrap(),
            capacity: self.capacity,
            times_us: std::array::from_fn(|i| self.samples[i].as_ref().map_or(0, |s| s.0)),
            sources,
        };
        self.pending.extend(c.records());
    }
}
impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == 6 {
            for id in 1..=4 {
                setup.declare_counter_array(id, 64);
            }
            setup.declare_register_array(1, 64);
            setup.declare_register_array(2, 64);
            let mut code = stage(&format!(
                "
 const r0, 1
 load r1, kind
 const r2, {KIND_KEEPALIVE}
 eq r3, r1, r2
 bif r3 -> @keep
 const r2, 0
 eq r3, r1, r2
 bif r3 -> @data
 bif r0 -> @end
 keep:
 punt 1
 data:
 load r1, size
 eq r3, r1, r2
 bif r3 -> @end
 load r1, ingress_port
 const r2, 100
 lt r3, r1, r2
 bif r3 -> @end
 const r3, 164
 lt r4, r1, r3
 bif r4 -> @host
 bif r0 -> @end
 host:
 sub r1, r1, r2
 load r3, harness_egress
 const r4, 0
 eq r5, r3, r4
 bif r5 -> @end
 const r5, 101
 lt r6, r3, r5
 bif r6 -> @save
 bif r0 -> @end
 save:
 storem m1, r0
 storem m2, r1
 storem m3, r3
 end:
 noop
"
            ));
            code += &stage(
                "
 loadm r0, m1
 const r1, 0
 eq r2, r0, r1
 bif r2 -> @end
 loadm r2, m2
 loadm r3, m3
 load r4, ip_src
 add r4, r4, r0
 rread a1[r2] -> r5
 eq r6, r5, r1
 bif r6 -> @new
 eq r6, r5, r4
 bif r6 -> @route
 bif r0 -> @bad
 new:
 rwrite a1[r2], r4
 counter c1[r2], r4
 rwrite a2[r2], r3
 counter c3[r2], r3
 route:
 rread a2[r2] -> r5
 eq r6, r5, r3
 bif r6 -> @count
 bad:
 counter c4[r2], r0
 count:
 load r7, size
 counter c2[r2], r7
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
                peer: None,
                capacity: 0,
                caps: [0; 100],
                invalid: false,
                samples: vec![None; BINS + 1],
                keys: [0; 64],
                routes: [0; 64],
                bad: [0; 64],
                pending: VecDeque::new(),
                frozen: false,
            },
            setup,
        )
    }
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let (mut s, setup) = Self::init(input.switch_id, input.local_ports.clone());
        s.invalid = input.local_ports.len() != input.port_capacity_bps.len();
        for (p, cap) in input.local_ports.iter().zip(input.port_capacity_bps) {
            if *p < 100 {
                s.caps[*p as usize] = cap;
            } else if *p >= 164 {
                s.invalid = true;
            }
        }
        (s, setup)
    }
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        if self.me == 6 && !self.frozen {
            if let Some(k) = keepalive(&ev.payload) {
                if k.switch == 7 {
                    if ev.ingress_port >= 100 || self.peer.is_some_and(|p| p != ev.ingress_port) {
                        self.invalid = true;
                    } else {
                        self.peer = Some(ev.ingress_port);
                        self.capacity = self.caps[ev.ingress_port as usize];
                    }
                }
            }
        }
        vec![]
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 6 {
            return vec![];
        }
        let mut out = vec![];
        if !self.started {
            self.started = true;
            out.push(actions::name_logging_switch());
        }
        let tick = ev.now_ns / TICK;
        if !self.frozen {
            if (10..=390).contains(&tick) {
                let get = |id| {
                    ev.counters
                        .iter()
                        .find(|c| c.id.0 == id)
                        .map(|c| c.values.as_slice())
                };
                if let (Some(keys), Some(bytes), Some(routes), Some(bad)) =
                    (get(1), get(2), get(3), get(4))
                {
                    if [keys.len(), bytes.len(), routes.len(), bad.len()] == [64; 4] {
                        for i in 0..64 {
                            if (self.keys[i] != 0 && keys[i] != self.keys[i])
                                || (self.routes[i] != 0 && routes[i] != self.routes[i])
                                || bad[i] < self.bad[i]
                            {
                                self.invalid = true;
                            }
                        }
                        self.keys.copy_from_slice(keys);
                        self.routes.copy_from_slice(routes);
                        self.bad.copy_from_slice(bad);
                        if self.peer.is_some() {
                            let slot = &mut self.samples[tick as usize - 10];
                            if slot.is_some() {
                                self.invalid = true;
                            }
                            *slot = Some(((ev.now_ns / 1000) as u32, bytes.try_into().unwrap()));
                        }
                    }
                }
            }
            if tick >= 390 {
                self.freeze();
            }
        }
        // At most two records (3,068 bytes plus action envelopes) per callback.
        for _ in 0..2 {
            if let Some(b) = self.pending.pop_front() {
                out.push(actions::log_write(b));
            }
        }
        if !self.frozen || !self.pending.is_empty() {
            out.push(actions::schedule_timer(TICK - ev.now_ns % TICK));
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ev(tick: u64) -> TimerEvent {
        TimerEvent {
            now_ns: tick * TICK + 2_000_000,
            port_drops: vec![],
            counters: (1..=4)
                .map(|id| wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(id),
                    values: vec![0; 64],
                })
                .collect(),
        }
    }
    #[test]
    fn logger_preserves_usable_bursts_around_gaps() {
        for gap in [None, Some(10), Some(16), Some(120), Some(390)] {
            let (mut l, _) = Logger::init(6, vec![]);
            l.peer = Some(2);
            l.capacity = CAPACITY;
            let c = crate::tests::fixture(8, 0, 70_000);
            let mut sums = [0; 2];
            let mut log = vec![];
            for tick in 0..400 {
                let mut e = ev(tick);
                for i in 0..2 {
                    if (11..=390).contains(&tick) {
                        sums[i] += c.sources[i].bytes[tick as usize - 11] as u64;
                    }
                    e.counters[0].values[i] = i as u64 + 2;
                    e.counters[1].values[i] = sums[i];
                    e.counters[2].values[i] = 3;
                }
                if gap == Some(tick) {
                    continue;
                }
                let actions = l.on_timer(e);
                assert!(
                    switch_program_sdk::__export::postcard::to_allocvec(&actions)
                        .unwrap()
                        .len()
                        <= 4096
                );
                for a in actions {
                    if let Action::LogWrite { bytes } = a {
                        log.extend(bytes);
                    }
                }
            }
            assert_eq!(detect(&log), gap != Some(16), "gap {gap:?}");
        }
    }
    #[test]
    fn max_budget() {
        let mut c = crate::tests::fixture(8, 0, 70_000);
        for i in 2..8 {
            c.sources.push(Source {
                ip: i + 1,
                host: 100 + i as u16,
                bytes: [0; BINS],
            });
        }
        assert_eq!(c.records().concat().len(), 13764);
        let mut event = ev(390);
        for array in &mut event.counters {
            array.values.fill(u64::MAX);
        }
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&event)
                .unwrap()
                .len()
                < 4096
        );
    }
}
