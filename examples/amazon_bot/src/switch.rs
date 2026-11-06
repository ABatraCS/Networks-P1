use super::{MAX_PROFILES, Profile, SECONDS, UNKNOWN, invalid_record};
use std::collections::HashMap;
use switch_program_sdk::*;
const LOGGER: u32 = 7;
const PORTS: usize = 32;
pub struct Logger {
    me: u32,
    started: bool,
    last: u64,
    invalid: bool,
    previous: Vec<u64>,
    keys: Vec<u64>,
    covered: [bool; SECONDS],
    history: [[u32; SECONDS]; PORTS],
}
fn stage(body: &str) -> String {
    let lines: Vec<_> = body
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut labels = HashMap::new();
    let mut at = 0;
    for l in &lines {
        if let Some(k) = l.strip_suffix(':') {
            labels.insert(k, at);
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
    format!("stage alu=64 mem=12\n{code}\n")
}
impl SwitchProgram for Logger {
    fn init(me: u32, _ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if me == LOGGER {
            for id in 1..=5 {
                setup.declare_counter_array(id, PORTS as u32);
            }
            setup.declare_counter_array(6, 1);
            setup.declare_register_array(1, PORTS as u32);
            let code = stage(
                "
const r0, 0
const r1, 1
load r2, kind
eq r3, r2, r0
bif r3 -> @proto
bif r1 -> @end
proto:
load r2, ip_proto
const r3, 6
eq r4, r2, r3
bif r4 -> @host
bif r1 -> @end
host:
load r2, ingress_port
const r3, 100
lt r4, r2, r3
bif r4 -> @end
sub r2, r2, r3
const r3, 32
lt r4, r2, r3
bif r4 -> @identity
counter c6[r0], r1
bif r1 -> @end
identity:
load r3, ip_src
add r3, r3, r1
rread a1[r2] -> r4
eq r5, r4, r0
bif r5 -> @new
eq r5, r4, r3
bif r5 -> @count
counter c4[r2], r1
sub r6, r3, r1
sub r7, r4, r1
const r8, 4294967040
and r6, r6, r8
and r7, r7, r8
eq r5, r6, r7
bif r5 -> @count
counter c5[r2], r1
bif r1 -> @count
new:
rwrite a1[r2], r3
counter c1[r2], r3
count:
counter c2[r2], r1
load r3, size
counter c3[r2], r3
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
                invalid: false,
                previous: vec![0; PORTS],
                keys: vec![0; PORTS],
                covered: [false; SECONDS],
                history: [[UNKNOWN; SECONDS]; PORTS],
            },
            setup,
        )
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if self.me != LOGGER {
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
        let arrays: Vec<_> = (1..=6)
            .map(|id| {
                ev.counters
                    .iter()
                    .find(|c| c.id.0 == id)
                    .map(|c| c.values.as_slice())
                    .unwrap_or(&[])
            })
            .collect();
        if sec <= self.last {
            self.invalid = true;
        }
        let valid = arrays[..5].iter().all(|c| c.len() == PORTS) && arrays[5].len() == 1;
        if !valid {
            self.invalid = true;
        } else {
            let complete = sec == self.last + 1;
            self.covered[sec as usize - 1] = complete;
            for i in 0..PORTS {
                if arrays[1][i] < self.previous[i]
                    || (self.keys[i] != 0 && arrays[0][i] != self.keys[i])
                    || arrays[0][i] > u32::MAX as u64 + 1
                {
                    self.invalid = true;
                    continue;
                }
                let delta = arrays[1][i] - self.previous[i];
                if delta >= UNKNOWN as u64 {
                    self.invalid = true;
                }
                self.history[i][sec as usize - 1] = if complete {
                    delta.min(UNKNOWN as u64) as u32
                } else {
                    UNKNOWN
                };
            }
            self.keys = arrays[0].to_vec();
            self.previous = arrays[1].to_vec();
            self.last = sec;
            if arrays[5][0] != 0 {
                self.invalid = true;
            }
        }
        if sec == 39 {
            let mut profiles = vec![];
            if valid {
                for i in 0..PORTS {
                    if self.keys[i] != 0 {
                        profiles.push(Profile {
                            port: i as u8,
                            ip: (self.keys[i] - 1) as u32,
                            multi: u32::from(arrays[3][i] != 0),
                            mixed_network: u32::from(arrays[4][i] != 0),
                            bytes: arrays[2][i],
                            counts: self.history[i],
                        });
                    }
                }
            }
            if self.invalid || profiles.len() > MAX_PROFILES {
                out.push(actions::log_write(invalid_record()));
            } else if !profiles.is_empty() {
                out.push(actions::log_write(
                    profiles.iter().flat_map(Profile::encode).collect(),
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
    fn builds() {
        Logger::init(7, vec![]);
        Logger::init(1, vec![]);
    }
    fn event(sec: u64, counts: &[u64; PORTS]) -> TimerEvent {
        let mut arrays = vec![vec![0; PORTS]; 5];
        arrays[0][0] = 0x0a0101c9;
        arrays[0][1] = 0x0a010152;
        arrays[1] = counts.to_vec();
        arrays[3][1] = 1;
        TimerEvent {
            now_ns: sec * 1_000_000_000,
            port_drops: vec![],
            counters: arrays
                .into_iter()
                .enumerate()
                .map(|(i, values)| wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(i as u32 + 1),
                    values,
                })
                .chain([wire::CounterSnapshotW {
                    id: wire::CounterArrayIdW(6),
                    values: vec![0],
                }])
                .collect(),
        }
    }
    #[test]
    fn timers_gaps_and_resets() {
        for mode in 0..5 {
            let (mut logger, _) = Logger::init(7, vec![]);
            let mut counts = [0; PORTS];
            let mut log = vec![];
            logger.on_timer(event(0, &counts));
            for sec in 1..=39 {
                counts[0] += 47;
                counts[1] += if (sec - 1) % 16 < 8 { 160 } else { 0 };
                if mode == 1 && sec == 20 {
                    continue;
                }
                let mut ev = event(sec, &counts);
                if mode == 2 && sec == 20 {
                    ev.counters[1].values[0] = 0;
                }
                if mode == 3 && sec == 39 {
                    ev.counters.pop();
                }
                if mode == 4 && sec == 39 {
                    ev.counters[3].values[0] = 1;
                }
                for a in logger.on_timer(ev) {
                    if let Action::LogWrite { bytes } = a {
                        log.extend(bytes);
                    }
                }
            }
            assert_eq!(crate::detect(&log), mode == 0, "mode {mode}");
        }
    }
}
