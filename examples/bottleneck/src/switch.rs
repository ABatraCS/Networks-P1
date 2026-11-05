use super::Snapshot;
use std::collections::{BTreeMap, HashMap};
use switch_program_sdk::*;
const REPORT: u8 = 94;
const SLOTS: u32 = 256;
pub struct Logger {
    me: u32,
    port: Option<u16>,
    drops: u64,
    started: bool,
    bytes: usize,
    previous: Vec<u64>,
    activity: BTreeMap<u32, u16>,
    last_tick: Option<u64>,
    incomplete: bool,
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
        setup.declare_table(1, MatchKind::Exact, 1);
        setup.declare_register_array(1, SLOTS);
        setup.declare_counter_array(1, SLOTS); // Exact key + 1, written once.
        setup.declare_counter_array(2, SLOTS); // Cumulative packets.
        setup.declare_counter_array(3, 1); // Any collision invalidates telemetry.
        let mut code = stage(&format!(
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
            eq r3, r1, r2
            bif r3 -> @data
            bif r0 -> @end
            keep:
            punt 1
            bif r0 -> @end
            report:
            punt 2
            bif r0 -> @end
            data:
            load r1, {field}
            table t1, r1 -> m0
            end:
            noop
        ",
            field = if me == 6 {
                "harness_egress"
            } else {
                "ingress_port"
            }
        ));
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
            counter c3[r1], r4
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
        (
            Self {
                me,
                port: None,
                drops: 0,
                started: false,
                bytes: 0,
                previous: Vec::new(),
                activity: BTreeMap::new(),
                last_tick: None,
                incomplete: false,
            },
            setup,
        )
    }
    fn on_punt(&mut self, ev: PuntEvent) -> Vec<Action> {
        if ![6, 7].contains(&self.me) {
            return vec![];
        }
        if ev.ip_proto == REPORT {
            if self.me == 6 && Some(ev.ingress_port) == self.port {
                if let Some(rows) = Snapshot::decode(&ev.payload) {
                    if rows.len() == 1
                        && rows[0].side == 7
                        && self.bytes + ev.payload.len() <= 24576
                    {
                        self.bytes += ev.payload.len();
                        return vec![actions::log_write(ev.payload)];
                    }
                }
            }
            return vec![];
        }
        if let Some(k) = keepalive(&ev.payload) {
            if k.switch == 13 - self.me && self.port.is_none() {
                self.port = Some(ev.ingress_port);
                return vec![actions::install_entry(
                    1,
                    TableEntry {
                        id: wire::EntryIdW(1),
                        key: ev.ingress_port as u64 + if self.me == 6 { 1 } else { 0 },
                        prefix_len: 0,
                        priority: 0,
                        action: TableAction::SetMeta {
                            key: wire::MetaKeyW(1),
                            value: 1,
                        },
                    },
                )];
            }
        }
        vec![]
    }
    fn on_timer(&mut self, ev: TimerEvent) -> Vec<Action> {
        let mut out = vec![actions::schedule_timer(
            100_000_000 - ev.now_ns % 100_000_000,
        )];
        if !self.started {
            self.started = true;
            if self.me == 6 {
                out.push(actions::name_logging_switch());
            }
        }
        let Some(port) = self.port else {
            return out;
        };
        self.drops += ev
            .port_drops
            .iter()
            .filter(|d| d.port == port)
            .map(|d| d.dropped as u64)
            .sum::<u64>();
        let get = |id| {
            ev.counters
                .iter()
                .find(|c| c.id.0 == id)
                .map(|c| c.values.as_slice())
        };
        let (Some(keys), Some(counts), Some(bad)) = (get(1), get(2), get(3)) else {
            self.incomplete = true;
            return out;
        };
        let tick = (ev.now_ns + 1_000_000) / 100_000_000;
        if self.last_tick.is_none_or(|old| tick != old + 1) {
            self.incomplete = true;
        }
        self.last_tick = Some(tick);
        for (i, (k, n)) in keys.iter().zip(counts).enumerate() {
            if *k > 0 && n.saturating_sub(self.previous.get(i).copied().unwrap_or(0)) >= 4 {
                *self.activity.entry((*k - 1) as u32).or_default() |= 1 << ((tick + 9) % 10);
            }
        }
        self.previous = counts.to_vec();
        if tick % 10 != 0 {
            return out;
        }
        let mut rows = BTreeMap::new();
        for (k, n) in keys.iter().zip(counts) {
            if *k > 0 {
                rows.insert((*k - 1) as u32, *n);
            }
        }
        let invalid = self.incomplete || bad.first().copied().unwrap_or(1) > 0 || rows.len() > 32;
        if invalid {
            rows.clear();
        }
        self.incomplete = false;
        let b = Snapshot {
            side: self.me as u8,
            sec: (tick / 10) as u32,
            drops: self.drops,
            invalid,
            counts: rows,
            activity: std::mem::take(&mut self.activity),
        }
        .encode();
        if self.me == 6 {
            if self.bytes + b.len() <= 24576 {
                self.bytes += b.len();
                out.push(actions::log_write(b));
            }
        } else {
            out.push(actions::inject_packet(
                port, 0xe0000007, 0xe0000007, REPORT, 1, b,
            ));
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assembles() {
        for s in [0, 6, 7] {
            let (_, p) = Logger::init(s, vec![0]);
            assert_eq!(p.into_wire().program.stages.len(), 2);
        }
    }
}
