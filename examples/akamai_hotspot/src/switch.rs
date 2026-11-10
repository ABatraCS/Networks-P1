use super::{stage::stage, *};
use switch_program_sdk::*;
pub struct Logger {
    me: u32,
    started: bool,
    done: bool,
    invalid: bool,
}
impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == 2 {
            setup.declare_register_array(1, SLOTS as u32);
            setup.declare_counter_array(1, SLOTS as u32);
            setup.declare_counter_array(2, SLOTS as u32);
            setup.declare_counter_array(3, HOSTS as u32);
            setup.declare_counter_array(4, HOSTS as u32);
            let mut code = stage(
                "
 const r0,0
 storem m1,r0
 load r1,kind
 eq r2,r1,r0
 const r9,1
 bif r2 -> @data
 bif r9 -> @end
 data:
 load r1,size
 eq r2,r1,r0
 bif r2 -> @end
 load r1,ip_proto
 const r2,6
 eq r2,r1,r2
 bif r2 -> @tcp
 bif r9 -> @end
 tcp:
 load r1,ingress_port
 const r2,100
 lt r3,r1,r2
 bif r3 -> @end
 const r3,116
 lt r3,r1,r3
 bif r3 -> @host
 bif r9 -> @end
 host:
 sub r1,r1,r2
 storem m4,r1
 counter c3[r1],r9
 load r2,ip_dst
 xor r3,r2,r1
 const r4,31
 and r3,r3,r4
 add r3,r3,r3
 add r3,r3,r3
 storem m3,r3
 add r2,r2,r2
 add r2,r2,r2
 add r2,r2,r2
 add r2,r2,r2
 add r2,r2,r1
 add r2,r2,r9
 storem m2,r2
 storem m1,r9
 end:
 noop
",
            );
            let mut probe = String::from(
                "
 const r0,0
 const r1,1
 loadm r2,m1
 eq r3,r2,r0
 bif r3 -> @end
 loadm r2,m2
 loadm r3,m3
",
            );
            for way in 0..4 {
                probe.push_str("rread a1[r3] -> r4\neq r5,r4,r2\nbif r5 -> @hit\neq r5,r4,r0\nbif r5 -> @new\n");
                if way < 3 {
                    probe.push_str("add r3,r3,r1\n");
                }
            }
            probe.push_str(
                "
 loadm r4,m4
 counter c4[r4],r1
 bif r1 -> @end
 new:
 rwrite a1[r3],r2
 counter c1[r3],r2
 hit:
 counter c2[r3],r1
 end:
 noop
",
            );
            code += &stage(&probe);
            setup.set_program(text::parse_tiny_program(&code).unwrap());
        }
        (
            Self {
                me,
                started: false,
                done: false,
                invalid: false,
            },
            setup,
        )
    }
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let (mut s, setup) = Self::init(input.switch_id, input.local_ports.clone());
        s.invalid = input.local_ports.iter().any(|p| *p >= 116) || input.local_ports.len() > 36;
        (s, setup)
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 2 || self.done {
            return vec![];
        }
        let mut out = vec![];
        if !self.started {
            out.push(actions::name_logging_switch());
            self.started = true;
        }
        if ev.now_ns >= 32_000_000_000 {
            let get = |id| {
                ev.counters
                    .iter()
                    .find(|c| c.id.0 == id)
                    .map(|c| c.values.as_slice())
            };
            if let (Some(keys), Some(counts), Some(totals), Some(unknown)) =
                (get(1), get(2), get(3), get(4))
            {
                if keys.len() == SLOTS
                    && counts.len() == SLOTS
                    && totals.len() == HOSTS
                    && unknown.len() == HOSTS
                {
                    let mut c = Capture {
                        cutoff_ns: ev.now_ns,
                        totals: totals.try_into().unwrap(),
                        unknown: unknown.try_into().unwrap(),
                        rows: vec![],
                    };
                    for (&key, &packets) in keys.iter().zip(counts) {
                        if key == 0 {
                            if packets != 0 {
                                self.invalid = true;
                            }
                            continue;
                        }
                        if key > 1u64 << 36 {
                            self.invalid = true;
                            continue;
                        }
                        c.rows.push(Row {
                            port: 100 + ((key - 1) % 16) as u16,
                            dst: ((key - 1) / 16) as u32,
                            packets,
                        });
                    }
                    let b = c.encode();
                    out.push(actions::log_write(if self.invalid || parse(&b).is_none() {
                        b"BAD1".to_vec()
                    } else {
                        b
                    }));
                    self.done = true;
                }
            }
        }
        if !self.done {
            if ev.now_ns >= 38_000_000_000 {
                out.push(actions::log_write(b"BAD1".to_vec()));
                self.done = true;
            } else {
                out.push(actions::schedule_timer(
                    1_000_000_000 - ev.now_ns % 1_000_000_000,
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
    fn assembly_and_budget() {
        Logger::init(2, vec![]);
        let mut e = TimerEvent {
            now_ns: u64::MAX,
            port_drops: vec![],
            counters: vec![],
        };
        for (id, n, v) in [
            (1, SLOTS, 1u64 << 36),
            (2, SLOTS, u64::MAX),
            (3, HOSTS, u64::MAX),
            (4, HOSTS, u64::MAX),
        ] {
            e.counters.push(wire::CounterSnapshotW {
                id: wire::CounterArrayIdW(id),
                values: vec![v; n],
            });
        }
        let bytes = switch_program_sdk::__export::postcard::to_allocvec(&e)
            .unwrap()
            .len();
        e.port_drops = (0..36)
            .map(|_| wire::PortDropsW {
                port: u16::MAX,
                dropped: u32::MAX,
                policy: u32::MAX,
                queues: vec![u32::MAX; 2],
            })
            .collect();
        let with_drops = switch_program_sdk::__export::postcard::to_allocvec(&e)
            .unwrap()
            .len();
        assert!(
            with_drops < 4096,
            "counter event {bytes}; with drops {with_drops}"
        );
        let action = vec![actions::log_write(vec![0; HEADER + 14 * SLOTS])];
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&action)
                .unwrap()
                .len()
                < 4096
        );
    }
}
