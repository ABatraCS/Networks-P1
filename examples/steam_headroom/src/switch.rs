use super::*;
use std::collections::{HashMap, VecDeque};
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

const REPORT: u8 = 94;
pub struct Logger {
    me: u32,
    caps: [u64; 256],
    peer: Option<u16>,
    bad: bool,
    started: bool,
    last: u64,
    drops: [u64; 256],
    snapshots: Vec<(u32, Vec<Vec<u64>>, [u64; 256])>,
    queue: VecDeque<Vec<u8>>,
    frozen: bool,
    written: BTreeMap<(u8, u8, u8), Vec<u8>>,
}
impl Logger {
    fn write(&mut self, b: Vec<u8>, out: &mut Vec<Action>) {
        if b.len() != FRAME || &b[..4] != b"SHC1" {
            return;
        }
        let key = (b[4], b[5], b[6]);
        if self.written.get(&key) == Some(&b) {
            return;
        }
        if self.written.len() >= MAX * 4 + 2 {
            return;
        }
        self.written.insert(key, b.clone());
        out.push(actions::log_write(b));
    }
    fn freeze(&mut self) {
        self.frozen = true;
        let mut profiles = vec![];
        if self.snapshots.len() != N || self.peer.is_none() {
            self.bad = true;
        }
        if !self.bad {
            let link = self.peer.unwrap() as usize;
            let (_, last, _) = self.snapshots.last().unwrap();
            for slot in 0..64 {
                if last[3][slot] == 0
                    || last[4][slot] == 0
                    || last[5][slot] != 0
                    || last[6][slot] != link as u64 + 1
                {
                    continue;
                }
                let host = 100 + slot;
                if self.caps[host] == 0 || self.caps[link] == 0 {
                    continue;
                }
                let mut rows = [[0; 8]; N];
                for (i, (time, c, drops)) in self.snapshots.iter().enumerate() {
                    let vals = [
                        *time as u64,
                        c[2][slot],
                        c[0][host],
                        c[1][host],
                        c[0][link],
                        c[1][link],
                        drops[host],
                        drops[link],
                    ];
                    if vals.iter().any(|v| *v > u32::MAX as u64) {
                        self.bad = true;
                        break;
                    }
                    rows[i] = vals.map(|v| v as u32);
                }
                let p = Profile {
                    side: self.me as u8,
                    slot: slot as u8,
                    src: (last[3][slot] - 1) as u32,
                    dst: (last[4][slot] - 1) as u32,
                    host: host as u16,
                    link: link as u16,
                    host_cap: self.caps[host],
                    link_cap: self.caps[link],
                    rows,
                };
                if p.peak() >= PEAK_CAPACITY_FRACTION * p.host_cap.min(p.link_cap) as f64 {
                    profiles.push(p);
                }
            }
        }
        if profiles.len() > MAX {
            self.bad = true;
        }
        if self.bad {
            self.queue.push_back(invalid(self.me as u8));
        } else {
            for p in profiles {
                for b in p.encode() {
                    self.queue.push_back(b);
                }
            }
        }
        // Repeat remote chunks once; receiving logger deduplicates, detector checks conflicts.
        if self.me == 7 {
            let repeat = self.queue.clone();
            self.queue.extend(repeat);
        }
    }
}
impl SwitchProgram for Logger {
    fn init(me: u32, ports: Vec<u16>) -> (Self, ProgramSetup) {
        let mut setup = ProgramSetup::new();
        if [7, 12].contains(&me) {
            for id in 1..=7 {
                setup.declare_counter_array(id, if id <= 2 { 256 } else { 64 });
            }
            for id in 1..=3 {
                setup.declare_register_array(id, 64);
            }
            let mut code = stage(&format!(
                "
    const r0, 1
    load r1, ip_proto
    const r2, {REPORT}
    eq r3, r1, r2
    bif r3 -> @report
    load r1, kind
    const r2, {KIND_KEEPALIVE}
    eq r3, r1, r2
    bif r3 -> @keep
    bif r0 -> @count
    keep:
    punt 1
    report:
    punt 2
    count:
    load r1, ingress_port
    load r2, size
    counter c1[r1], r2
    load r3, harness_egress
    const r4, 0
    eq r5, r3, r4
    bif r5 -> @end
    sub r3, r3, r0
    counter c2[r3], r2
    load r4, kind
    const r5, 0
    eq r6, r4, r5
    bif r6 -> @tcp
    bif r0 -> @end
    tcp:
    load r4, ip_proto
    const r5, 6
    eq r6, r4, r5
    bif r6 -> @local
    bif r0 -> @end
    local:
    const r4, 100
    lt r5, {hostreg}, r4
    bif r5 -> @end
    lt r5, {linkreg}, r4
    bif r5 -> @save
    bif r0 -> @end
    save:
    const r5, 164
    lt r6, {hostreg}, r5
    bif r6 -> @valid
    bif r0 -> @end
    valid:
    sub r5, {hostreg}, r4
    storem m1, r0
    storem m2, r5
    add r6, {linkreg}, r0
    storem m3, r6
    end:
    noop
   ",
                hostreg = if me == 7 { "r1" } else { "r3" },
                linkreg = if me == 7 { "r3" } else { "r1" }
            ));
            // Immutable IP-pair and path keys: never merge two senders or peers on one host port.
            for (id, field) in [(1, "ip_src"), (2, "ip_dst"), (3, "")] {
                let load = if id == 3 {
                    "loadm r3, m3".into()
                } else {
                    format!("load r3, {field}\nadd r3, r3, r0")
                };
                code += &stage(&format!(
                    "
     const r0, 1
     const r1, 0
     loadm r2, m1
     eq r3, r2, r1
     bif r3 -> @end
     loadm r2, m2
     {load}
     rread a{id}[r2] -> r4
     eq r5, r4, r1
     bif r5 -> @new
     eq r5, r4, r3
     bif r5 -> @end
     counter c6[r2], r0
     bif r0 -> @end
     new:
     rwrite a{id}[r2], r3
     counter c{counter}[r2], r3
     end:
     noop
    ",
                    counter = if id == 3 { 7 } else { id + 3 }
                ));
            }
            code += &stage(
                "
    loadm r0, m1
    const r1, 0
    eq r2, r0, r1
    bif r2 -> @end
    loadm r2, m2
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
                caps: [0; 256],
                peer: None,
                bad: ports.iter().any(|p| *p >= 256 || (164..256).contains(p)),
                started: false,
                last: 0,
                drops: [0; 256],
                snapshots: vec![],
                queue: VecDeque::new(),
                frozen: false,
                written: BTreeMap::new(),
            },
            setup,
        )
    }
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let (mut s, p) = Self::init(input.switch_id, input.local_ports.clone());
        if input.local_ports.len() != input.port_capacity_bps.len() {
            s.bad = true;
        }
        for (port, cap) in input.local_ports.iter().zip(input.port_capacity_bps) {
            if *port < 256 {
                s.caps[*port as usize] = cap;
            }
        }
        (s, p)
    }
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        let mut out = vec![];
        if ev.ip_proto == REPORT {
            if self.me == 12
                && self.peer == Some(ev.ingress_port)
                && ev.payload.len() == FRAME
                && ev.payload[4] == 7
            {
                self.write(ev.payload, &mut out);
            }
        } else if let Some(k) = keepalive(&ev.payload) {
            if k.switch == 19 - self.me {
                if self.peer.is_some_and(|p| p != ev.ingress_port) {
                    self.bad = true;
                }
                self.peer = Some(ev.ingress_port);
            }
        }
        out
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        if ![7, 12].contains(&self.me) {
            return vec![];
        }
        let mut out = vec![actions::schedule_timer(
            100_000_000 - ev.now_ns % 100_000_000,
        )];
        if !self.started {
            self.started = true;
            if self.me == 12 {
                out.push(actions::name_logging_switch());
            }
        }
        for d in &ev.port_drops {
            if d.port < 256 {
                self.drops[d.port as usize] += d.dropped as u64;
            } else {
                self.bad = true;
            }
        }
        let sec = ev.now_ns / 1_000_000_000;
        if !self.frozen && sec > self.last && sec <= 36 {
            if sec != self.last + 1 || ev.now_ns % 1_000_000_000 > 20_000_000 {
                self.bad = true;
            }
            self.last = sec;
            let mut c = vec![];
            for id in 1..=7 {
                match ev.counters.iter().find(|a| a.id.0 == id) {
                    Some(a) if a.values.len() == if id <= 2 { 256 } else { 64 } => {
                        c.push(a.values.clone())
                    }
                    _ => {
                        self.bad = true;
                        c.push(vec![0; if id <= 2 { 256 } else { 64 }]);
                    }
                }
            }
            if let Some((_, old, _)) = self.snapshots.last() {
                for (a, b) in c.iter().zip(old) {
                    if a.iter().zip(b).any(|(x, y)| x < y) {
                        self.bad = true;
                    }
                }
            }
            self.snapshots
                .push(((ev.now_ns / 1_000_000) as u32, c, self.drops));
        }
        if !self.frozen && sec >= 36 {
            self.freeze();
        }
        if let Some(b) = self.queue.pop_front() {
            if self.me == 12 {
                self.write(b, &mut out);
            } else if let Some(port) = self.peer {
                out.push(actions::inject_packet(
                    port, 0xe0000007, 0xe0000007, REPORT, 1, b,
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
        for s in [7, 12] {
            let (_, p) = Logger::init(s, vec![0, 100]);
            assert_eq!(p.into_wire().program.stages.len(), 5);
        }
    }
}
#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn serialized_callback_budgets() {
        let mut counters = vec![];
        for id in 1..=7 {
            let mut values = vec![0; if id <= 2 { 256 } else { 64 }];
            if id <= 2 {
                for p in (0..4).chain(100..164) {
                    values[p] = u32::MAX as u64;
                }
            } else {
                values.fill(if id == 7 { 4 } else { u32::MAX as u64 + 1 });
            }
            counters.push(wire::CounterSnapshotW {
                id: wire::CounterArrayIdW(id),
                values,
            });
        }
        let ev = TimerEvent {
            now_ns: 36_002_000_000,
            counters,
            port_drops: (0..4)
                .chain(100..164)
                .map(|port| wire::PortDropsW {
                    port,
                    dropped: u32::MAX,
                    policy: u32::MAX,
                    queues: vec![u32::MAX, u32::MAX],
                })
                .collect(),
        };
        let input = __export::postcard::to_allocvec(&ev).unwrap();
        assert!(input.len() <= 4096, "timer input {}", input.len());
        let out = vec![
            actions::schedule_timer(100_000_000),
            actions::inject_packet(3, 0xe0000007, 0xe0000007, REPORT, 1, vec![0; FRAME]),
        ];
        let output = __export::postcard::to_allocvec(&out).unwrap();
        assert!(output.len() <= 4096);
        println!(
            "worst modeled timer input {} B; report callback {} B",
            input.len(),
            output.len()
        );
    }
}
