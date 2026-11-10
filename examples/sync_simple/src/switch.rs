use super::{stage::stage, *};
use switch_program_sdk::*;
struct Snapshot {
    time: u64,
    keys: Vec<u64>,
    counts: Vec<u64>,
    bad: Vec<u64>,
}
pub struct Logger {
    me: u32,
    started: bool,
    done: bool,
    early: Option<Snapshot>,
}
fn snapshot(ev: &TimerEvent) -> Option<Snapshot> {
    let get = |id| {
        ev.counters
            .iter()
            .find(|c| c.id.0 == id)
            .map(|c| c.values.clone())
    };
    let s = Snapshot {
        time: ev.now_ns,
        keys: get(1)?,
        counts: get(2)?,
        bad: get(3)?,
    };
    (s.keys.len() == SLOTS && s.counts.len() == SLOTS && s.bad.len() == BUCKETS).then_some(s)
}
fn combine(a: &Snapshot, b: &Snapshot) -> Option<Capture> {
    let mut sources = vec![];
    for i in 0..SLOTS {
        let key = b.keys[i];
        let bucket = i / 4;
        if b.bad[bucket] < a.bad[bucket]
            || b.counts[i] < a.counts[i]
            || (a.keys[i] != 0 && a.keys[i] != key)
            || key > u32::MAX as u64 + 1
            || (a.keys[i] == 0 && a.counts[i] != 0)
            || (key == 0 && b.counts[i] != 0)
        {
            return None;
        }
        if key != 0 && b.bad[bucket] == 0 {
            sources.push(Source {
                ip: (key - 1) as u32,
                early: a.counts[i],
                late: b.counts[i] - a.counts[i],
            });
        }
    }
    Some(Capture {
        split_ns: a.time,
        end_ns: b.time,
        sources,
    })
}
impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == 1 {
            setup.declare_register_array(1, SLOTS as u32);
            setup.declare_counter_array(1, SLOTS as u32);
            setup.declare_counter_array(2, SLOTS as u32);
            setup.declare_counter_array(3, BUCKETS as u32);
            let mut code = stage(
                "
 const r0,0
 storem m1,r0
 const r9,1
 load r1,kind
 eq r2,r1,r0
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
 lt r2,r1,r2
 bif r2 -> @end
 load r2,ip_src
 add r2,r2,r9
 storem m2,r2
 const r3,31
 and r3,r2,r3
 storem m4,r3
 add r3,r3,r3
 add r3,r3,r3
 storem m3,r3
 storem m1,r9
 end:
 noop
",
            );
            let mut probe = String::from(
                "const r0,0\nconst r1,1\nloadm r2,m1\neq r3,r2,r0\nbif r3 -> @end\nloadm r2,m2\nloadm r3,m3\n",
            );
            for way in 0..4 {
                probe.push_str("rread a1[r3] -> r4\neq r5,r4,r2\nbif r5 -> @hit\neq r5,r4,r0\nbif r5 -> @new\n");
                if way < 3 {
                    probe.push_str("add r3,r3,r1\n");
                }
            }
            probe.push_str("loadm r4,m4\ncounter c3[r4],r1\nbif r1 -> @end\nnew:\nrwrite a1[r3],r2\ncounter c1[r3],r2\nhit:\ncounter c2[r3],r1\nend:\nnoop\n");
            code += &stage(&probe);
            setup.set_program(text::parse_tiny_program(&code).unwrap());
        }
        (
            Self {
                me,
                started: false,
                done: false,
                early: None,
            },
            setup,
        )
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 1 || self.done {
            return vec![];
        }
        let mut out = vec![];
        if !self.started {
            out.push(actions::name_logging_switch());
            self.started = true;
        }
        if self.early.is_none() && (15_000_000_000..17_000_000_000).contains(&ev.now_ns) {
            self.early = snapshot(&ev);
        }
        if ev.now_ns >= 35_000_000_000 {
            if let (Some(a), Some(b)) = (&self.early, snapshot(&ev)) {
                let bytes = combine(a, &b)
                    .map(|c| c.encode())
                    .filter(|b| parse(b).is_some())
                    .unwrap_or_else(|| b"BAD1".to_vec());
                out.push(actions::log_write(bytes));
                self.done = true;
            }
        }
        if !self.done {
            if (self.early.is_none() && ev.now_ns >= 17_000_000_000) || ev.now_ns >= 38_000_000_000
            {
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
        Logger::init(1, vec![]);
        let e = TimerEvent {
            now_ns: u64::MAX,
            port_drops: (0..36)
                .map(|_| wire::PortDropsW {
                    port: u16::MAX,
                    dropped: u32::MAX,
                    policy: u32::MAX,
                    queues: vec![u32::MAX; 2],
                })
                .collect(),
            counters: vec![
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(1),
                    values: vec![u32::MAX as u64 + 1; SLOTS],
                },
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(2),
                    values: vec![u64::MAX; SLOTS],
                },
                wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(3),
                    values: vec![u64::MAX; BUCKETS],
                },
            ],
        };
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&e)
                .unwrap()
                .len()
                < 4096
        );
        assert!(
            switch_program_sdk::__export::postcard::to_allocvec(&vec![actions::log_write(
                vec![0; HEADER + SLOTS * 20]
            )])
            .unwrap()
            .len()
                < 4096
        );
    }
    #[test]
    fn late_new_source_and_collision() {
        let a = Snapshot {
            time: 15_002_000_000,
            keys: vec![0; SLOTS],
            counts: vec![0; SLOTS],
            bad: vec![0; BUCKETS],
        };
        let mut b = Snapshot {
            time: 35_002_000_000,
            keys: vec![0; SLOTS],
            counts: vec![0; SLOTS],
            bad: vec![0; BUCKETS],
        };
        b.keys[4] = 2;
        b.counts[4] = 150;
        assert!(detect(&combine(&a, &b).unwrap().encode()));
        b.bad[1] = 1;
        assert!(!detect(&combine(&a, &b).unwrap().encode()));
    }
}
