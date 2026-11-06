use super::{MAX_DESTINATIONS, MIN_SOURCE_PPS, SLOTS, Snapshot, Stats, encode, invalid_record};
use std::collections::{BTreeMap, HashMap};
use switch_program_sdk::*;

pub struct Logger {
    me: u32,
    started: bool,
    last: u64,
    invalid: bool,
    keys: Vec<u64>,
    previous: Vec<(u64, u64)>,
}

fn assemble(body: &str) -> String {
    let lines: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut labels = HashMap::new();
    let mut at = 0;
    for l in &lines {
        if let Some(label) = l.strip_suffix(':') {
            labels.insert(label, at);
        } else {
            at += 1;
        }
    }
    let code = lines
        .iter()
        .filter(|l| !l.ends_with(':'))
        .map(|l| {
            if let Some((a, b)) = l.split_once("-> @") {
                format!("{a}-> {}", labels[b])
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("stage alu=256 mem=40\n{code}\n")
}

impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == 2 {
            for id in 1..=3 {
                setup.declare_register_array(id, SLOTS as u32);
            }
            setup.declare_register_array(4, 1);
            for id in 1..=3 {
                setup.declare_counter_array(id, SLOTS as u32);
            }
            setup.declare_counter_array(4, 1);
            // Sixteen ways per 16 buckets. Full source/destination keys stay in
            // registers; only destination keys need exporting in timer counters.
            // No eviction, and any capacity or byte overflow invalidates capture.
            let mut body = String::from(
                "
const r0, 0
const r1, 1
load r2, kind
eq r3, r2, r0
bif r3 -> @proto
bif r1 -> @end
proto:
load r2, ip_proto
const r3, 17
eq r4, r2, r3
bif r4 -> @host
bif r1 -> @end
host:
load r2, ingress_port
const r3, 100
lt r4, r2, r3
bif r4 -> @end
load r2, size
eq r3, r2, r0
bif r3 -> @end
load r3, ip_src
load r4, ip_dst
add r3, r3, r1
add r4, r4, r1
xor r5, r3, r4
const r6, 15
and r5, r5, r6
",
            );
            for way in 0..16 {
                body += &format!(
                    "
way{way}:
rread a1[r5] -> r7
eq r8, r7, r0
bif r8 -> @new
eq r8, r7, r3
bif r8 -> @dst{way}
bif r1 -> @next{way}
dst{way}:
rread a2[r5] -> r7
eq r8, r7, r4
bif r8 -> @count
next{way}:
"
                );
                if way < 15 {
                    body += "const r9, 16\nadd r5, r5, r9\n";
                }
            }
            body += "
overflow:
rread a4[r0] -> r10
eq r12, r10, r0
bif r12 -> @mark
bif r1 -> @end
mark:
rwrite a4[r0], r1
counter c4[r0], r1
bif r1 -> @end
new:
rwrite a1[r5], r3
rwrite a2[r5], r4
counter c1[r5], r4
count:
load r2, size
rread a3[r5] -> r10
add r10, r10, r2
const r11, 268435455
lt r12, r11, r10
bif r12 -> @overflow
rwrite a3[r5], r10
counter c2[r5], r1
counter c3[r5], r2
end:
noop
";
            setup.set_program(text::parse_tiny_program(&assemble(&body)).unwrap());
        }
        (
            Self {
                me,
                started: false,
                last: 0,
                invalid: false,
                keys: vec![0; SLOTS],
                previous: vec![(0, 0); SLOTS],
            },
            setup,
        )
    }

    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != 2 || self.invalid {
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
        if sec > 39 {
            return vec![];
        }
        let arrays: Vec<_> = (1..=4)
            .map(|id| {
                ev.counters
                    .iter()
                    .find(|c| c.id.0 == id)
                    .map(|c| c.values.as_slice())
                    .unwrap_or(&[])
            })
            .collect();
        if sec != self.last + 1
            || !arrays[..3].iter().all(|v| v.len() == SLOTS)
            || arrays[3].len() != 1
            || arrays[3][0] != 0
        {
            self.invalid = true;
        }
        let mut snapshot: Snapshot = BTreeMap::new();
        if !self.invalid {
            for i in 0..SLOTS {
                let key = arrays[0][i];
                let total = (arrays[1][i], arrays[2][i]);
                let old = self.previous[i];
                if key > u32::MAX as u64 + 1
                    || (self.keys[i] != 0 && self.keys[i] != key)
                    || total.1 > 268435455
                    || total.0 > total.1
                    || total.0 < old.0
                    || total.1 < old.1
                    || (key == 0 && total != (0, 0))
                {
                    self.invalid = true;
                    break;
                }
                if key != 0 {
                    let (packets, bytes) = (total.0 - old.0, total.1 - old.1);
                    let s = snapshot.entry((key - 1) as u32).or_insert(Stats::default());
                    if packets > u32::MAX as u64
                        || bytes > u32::MAX as u64
                        || s.packets as u64 + packets > u32::MAX as u64
                        || s.bytes as u64 + bytes > u32::MAX as u64
                    {
                        self.invalid = true;
                        break;
                    }
                    s.packets += packets as u32;
                    s.bytes += bytes as u32;
                    s.active_sources += u32::from(packets >= MIN_SOURCE_PPS as u64);
                    s.largest_source = s.largest_source.max(packets as u32);
                }
                self.keys[i] = key;
                self.previous[i] = total;
            }
        }
        self.last = sec;
        if snapshot.len() > MAX_DESTINATIONS {
            self.invalid = true;
        }
        out.push(actions::log_write(if self.invalid {
            invalid_record()
        } else {
            encode((sec - 1) as u8, &snapshot)
        }));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_timer_and_actions_fit_abi() {
        let mut ev = event(39, 0);
        ev.counters[0].values.fill(u32::MAX as u64 + 1);
        ev.counters[1].values.fill(268435455);
        ev.counters[2].values.fill(268435455);
        ev.counters[3].values[0] = 1;
        ev.port_drops = (0..16)
            .map(|_| wire::PortDropsW {
                port: u16::MAX,
                dropped: u32::MAX,
                policy: u32::MAX,
                queues: vec![u32::MAX; 2],
            })
            .collect();
        let bytes = postcard::to_allocvec(&ev).unwrap().len();
        assert!(bytes <= 4096, "worst bounded event: {bytes}");
        let snapshot = (0..16).map(|dst| (dst, Stats::default())).collect();
        let actions = vec![
            actions::schedule_timer(1_000_000_000),
            actions::log_write(encode(38, &snapshot)),
        ];
        let output = postcard::to_allocvec(&actions).unwrap().len();
        assert!(output <= 4096);
        println!(
            "Bounded timer with 16 worst-case drop ports: {bytes} bytes; max snapshot actions: {output} bytes"
        );
    }
    fn event(sec: u64, n: u64) -> TimerEvent {
        let mut a = vec![vec![0; SLOTS]; 3];
        a[0][0] = 21;
        a[1][0] = n;
        a[2][0] = 64 * n;
        a.push(vec![0]);
        TimerEvent {
            now_ns: sec * 1_000_000_000,
            port_drops: vec![],
            counters: a
                .into_iter()
                .enumerate()
                .map(|(i, values)| wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(i as u32 + 1),
                    values,
                })
                .collect(),
        }
    }
    fn logged(actions: Vec<Action>) -> Vec<u8> {
        actions
            .into_iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                _ => vec![],
            })
            .collect()
    }
    #[test]
    fn captures_counts_and_rejects_gaps_resets_and_collision() {
        for mode in 0..5 {
            let (mut l, _) = Logger::init(2, vec![]);
            l.on_timer(event(0, 0));
            let first = logged(l.on_timer(event(1, 10)));
            assert_eq!(super::super::decode(&first).unwrap()[&0][&20].packets, 10);
            let mut ev = event(
                if mode == 1 { 3 } else { 2 },
                if mode == 2 { 0 } else { 20 },
            );
            if mode == 3 {
                ev.counters[3].values[0] = 1;
            }
            if mode == 4 {
                ev.counters.pop();
            }
            let bytes = logged(l.on_timer(ev));
            assert_eq!(super::super::decode(&bytes).is_some(), mode == 0);
        }
    }
}
