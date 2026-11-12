//! Optional static source-prefix fairness experiment, not the submission default.
//!
//! A4 has no A2 rate asks. This experiment divides each eligible egress port's
//! capacity equally between the configured source-prefix groups plus an explicit
//! unknown group. It is NOT work conserving: idle groups do not lend capacity.
//! Routes describe destination reachability, not a complete source inventory;
//! unmatched sources share group zero. It is neither per-IP fairness nor an
//! authenticated identity scheme. Prefix spoofing and differing prefix sizes
//! defeat stronger fairness claims. Evaluate utility before enabling it.
//!
//! Only Web/Video are policed. Calls, Trading, unknown classes and our probe
//! protocol retain existing treatment. DSCP is never rewritten. A second,
//! half-rate bucket marks green bulk packets into queues 5/6 with extra DRR
//! weight; queue service and delivery remain best effort, not guarantees.
//!
//! Four extra TinyVM stages, one memory resource per stage, <=64 instructions
//! per stage. Tables 5/6/7, register array 5 (4096 u64 cells), metadata 20..26.
//! Reads route entry id m1 and border-probe flag m10. At most 127 explicit
//! prefixes plus unknown, and 16 egress ports. Extra prefixes join unknown;
//! extra/zero-capacity ports are unpoliced. Timer snapshots are not used.
use std::collections::{BTreeMap, BTreeSet};
use switch_program_sdk::*;

const T_SOURCE: u32 = 5;
const T_EXIT: u32 = 6;
const T_LINE: u32 = 7;
const A_BUCKET: u32 = 5;
pub const MAX_GROUPS: usize = 128;
pub const MAX_PORTS: usize = 16;
const GREEN_OFFSET: u32 = (MAX_GROUPS * MAX_PORTS) as u32;
const BURST: u64 = 4000;
const GREEN_BURST: u64 = 2000;
const UPDATE_NS: u64 = 50_000_000;

struct Port {
    id: u16,
    slot: u64,
    bytes_per_s: u64,
}

pub struct Fairness {
    ports: Vec<Port>,
    installed: BTreeMap<u64, u16>,
    last_update: Option<u64>,
    /// Includes the unknown aggregate. No runtime learning occurs.
    pub source_groups: usize,
    pub overflow_prefixes: usize,
    pub unpoliced_ports: usize,
}

fn meta_entry(id: u64, key: u64, len: u8, meta: u32, value: u64) -> TableEntry {
    TableEntry {
        id: wire::EntryIdW(id),
        key,
        prefix_len: len,
        priority: 0,
        action: TableAction::SetMeta {
            key: wire::MetaKeyW(meta),
            value,
        },
    }
}

impl Fairness {
    pub fn configure(
        setup: &mut ProgramSetup,
        info: &wire::A4InfoW,
        ports: &[u16],
        capacities_bps: &[u64],
        installed: &[(u64, u32, u8, u16)],
    ) -> Self {
        let mut prefixes: Vec<_> = info
            .own
            .iter()
            .map(|p| (p.addr, p.len))
            .chain(info.routes.iter().map(|r| (r.addr, r.len)))
            .filter(|(_, len)| (1..=32).contains(len))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        // Prefer explicit app prefixes over broader AS blocks when capacity
        // is exhausted. No two admitted prefixes alias the same register slot.
        prefixes.sort_by_key(|(addr, len)| (std::cmp::Reverse(*len), *addr));
        let overflow_prefixes = prefixes.len().saturating_sub(MAX_GROUPS - 1);
        prefixes.truncate(MAX_GROUPS - 1);
        let source_groups = prefixes.len() + 1;
        let eligible: BTreeMap<_, _> = ports
            .iter()
            .copied()
            .zip(capacities_bps.iter().copied())
            .filter(|(_, bps)| *bps > 0)
            .collect();
        let selected: Vec<_> = eligible
            .into_iter()
            .take(MAX_PORTS)
            .enumerate()
            .map(|(slot, (id, bps))| Port {
                id,
                slot: slot as u64,
                bytes_per_s: bps / (8 * source_groups as u64),
            })
            .collect();
        let unpoliced_ports = ports
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .len()
            .saturating_sub(selected.len());
        let mut me = Self {
            ports: selected,
            installed: BTreeMap::new(),
            last_update: None,
            source_groups,
            overflow_prefixes,
            unpoliced_ports,
        };

        let mut wire = std::mem::take(setup).into_wire();
        assert!(
            wire.program.stages.len() <= 4,
            "fairness needs four free pipeline stages"
        );
        assert!(
            !wire
                .tables
                .iter()
                .any(|t| [T_SOURCE, T_EXIT, T_LINE].contains(&t.id.0)),
            "fairness table IDs in use"
        );
        assert!(
            !wire.registers.iter().any(|r| r.id.0 == A_BUCKET),
            "fairness register ID in use"
        );
        // Table lookup misses leave metadata unchanged. Reset the route result
        // before the original router runs, not after it already chose an exit.
        if let Some(stage) = wire.program.stages.first_mut() {
            stage.instrs.insert(
                0,
                Instr::StoreMeta {
                    key: wire::MetaKeyW(1),
                    src: wire::RegW(15),
                },
            );
            stage.instrs.insert(
                0,
                Instr::Const {
                    dst: wire::RegW(15),
                    value: 0,
                },
            );
            // Existing forward branches in the first stage must still point
            // at the same instructions after prepending the two resets.
            for instruction in stage.instrs.iter_mut().skip(2) {
                if let Instr::BranchIf { target, .. } = instruction {
                    *target += 2;
                }
            }
            stage.max_alu_ops += 1;
        }
        wire.program.stages.extend(pipeline().stages);
        assert!(wire.program.stages.iter().all(|s| s.instrs.len() <= 64));
        *setup = restore_setup(wire);
        setup.declare_table(T_SOURCE, MatchKind::Lpm, MAX_GROUPS as u32);
        setup.declare_table(T_EXIT, MatchKind::Exact, 65536);
        setup.declare_table(T_LINE, MatchKind::Exact, (MAX_PORTS * 2) as u32);
        setup.declare_register_array(A_BUCKET, 2 * GREEN_OFFSET);
        for (slot, &(addr, len)) in prefixes.iter().enumerate() {
            setup.add_entry(
                T_SOURCE,
                meta_entry(
                    1 + slot as u64,
                    addr as u64,
                    len,
                    20,
                    ((slot + 1) * MAX_PORTS) as u64,
                ),
            );
        }
        for &(id, _, _, port) in installed {
            if let Some(p) = me.ports.iter().find(|p| p.id == port) {
                setup.add_entry(T_EXIT, meta_entry(id, id, 64, 21, p.slot + 1));
                me.installed.insert(id, port);
            }
        }
        for p in &me.ports {
            setup.add_entry(T_LINE, line(p, false, 0));
            setup.add_entry(T_LINE, line(p, true, 0));
        }
        me
    }

    /// Call after every route reconciliation, after `installed` is updated.
    /// Small config-pipe gaps are explicitly fail-open (missing exit mapping).
    pub fn sync_installed(&mut self, installed: &[(u64, u32, u8, u16)]) -> Vec<Action> {
        let wanted: BTreeMap<_, _> = installed
            .iter()
            .filter(|(_, _, _, port)| self.ports.iter().any(|p| p.id == *port))
            .map(|(id, _, _, port)| (*id, *port))
            .collect();
        let mut out = Vec::new();
        for (&id, &port) in &self.installed {
            if wanted.get(&id) != Some(&port) {
                out.push(actions::delete_entry(T_EXIT, id));
            }
        }
        for (&id, &port) in &wanted {
            if self.installed.get(&id) != Some(&port) {
                let p = self.ports.iter().find(|p| p.id == port).unwrap();
                out.push(actions::install_entry(
                    T_EXIT,
                    meta_entry(id, id, 64, 21, p.slot + 1),
                ));
            }
        }
        self.installed = wanted;
        out
    }

    /// Refill virtual byte lines at existing timers, no counter snapshots.
    /// Credits advance at most once per 50 ms, and buckets cap saved credit.
    pub fn tick(&mut self, now_ns: u64) -> Vec<Action> {
        if self
            .last_update
            .is_some_and(|last| now_ns.saturating_sub(last) < UPDATE_NS)
        {
            return vec![];
        }
        self.last_update = Some(now_ns);
        self.ports
            .iter()
            .flat_map(|p| {
                [false, true].into_iter().flat_map(move |green| {
                    let entry = line(p, green, now_ns);
                    [
                        actions::delete_entry(T_LINE, entry.id.0),
                        actions::install_entry(T_LINE, entry),
                    ]
                })
            })
            .collect()
    }
}

fn line(port: &Port, green: bool, now_ns: u64) -> TableEntry {
    let rate = if green {
        port.bytes_per_s / 2
    } else {
        port.bytes_per_s
    };
    let burst = if green { GREEN_BURST } else { BURST };
    let credit =
        (rate as u128 * now_ns as u128 / 1_000_000_000).min((u64::MAX / 4) as u128) as u64 + burst;
    let key = port.slot + 1 + if green { 256 } else { 0 };
    meta_entry(key, key, 64, if green { 23 } else { 22 }, credit)
}

fn restore_setup(wire: wire::ProgramSetupW) -> ProgramSetup {
    let mut setup = ProgramSetup::new();
    setup.set_program(wire.program);
    for table in wire.tables {
        setup.declare_table(table.id.0, table.kind, table.max_entries);
        for entry in table.initial_entries {
            setup.add_entry(table.id.0, entry);
        }
    }
    for register in wire.registers {
        setup.declare_register_array(register.id.0, register.size);
    }
    for counter in wire.counters {
        setup.declare_counter_array(counter.id.0, counter.size);
    }
    setup
}

/// Feature-only allocation: share bulk space across yellow and green Web/Video
/// queues. Green queues get weight 2 versus yellow weight 1; they never join
/// control/Trading/Calls. Works at base A4 buffer size and larger upgrades.
pub fn queue_specs(queue_bytes: u64) -> Vec<QueueSpec> {
    let packets = (queue_bytes / 1000).min(u32::MAX as u64) as u32;
    let urgent = (packets / 6).clamp(1, 4);
    let bulk = packets.saturating_sub(1 + 2 * urgent);
    let each = bulk / 4;
    let remainder = bulk % 4;
    let mut specs = vec![
        QueueSpec::new(1).weight(u32::MAX),
        QueueSpec::new(urgent).weight(u32::MAX),
        QueueSpec::new(urgent).weight(u32::MAX),
    ];
    for index in 0..4 {
        specs.push(
            QueueSpec::new(each + u32::from(index < remainder)).weight(if index < 2 {
                1
            } else {
                2
            }),
        );
    }
    specs
}

fn pipeline() -> TinyProgram {
    // Alpha and green use independent capped virtual-finish byte counters.
    // An ordinary token is spent for every accepted packet. A green token is
    // spent only when eligible for the green bulk queue. No source can borrow
    // another source group's tokens on the same port.
    text::parse_tiny_program(&format!(
        "
        stage alu=1 mem=1
            const r0, 0
            storem m20, r0
            storem m21, r0
            storem m22, r0
            storem m23, r0
            storem m24, r0
            storem m25, r0
            storem m26, r0
            load r1, ip_src
            table t5, r1 -> m24
        stage alu=0 mem=1
            loadm r0, m1
            table t6, r0 -> m25
        stage alu=2 mem=2
            loadm r0, m21
            table t7, r0 -> m26
            const r1, 256
            or r0, r0, r1
            table t7, r0 -> m26
        stage alu=32 mem=4
            loadm r0, m10
            bif r0 -> 55
            load r0, ip_dscp
            const r1, 1
            eq r2, r0, r1
            const r1, 2
            eq r3, r0, r1
            or r4, r2, r3
            const r1, 0
            eq r4, r4, r1
            bif r4 -> 55
            loadm r5, m21
            eq r4, r5, r1
            bif r4 -> 55
            const r6, 1
            sub r5, r5, r6
            loadm r7, m20
            add r7, r7, r5
            load r8, size
            loadm r9, m22
            eq r12, r9, r1
            bif r12 -> 55
            rread a5[r7] -> r10
            const r11, {BURST}
            sub r11, r9, r11
            lt r12, r10, r11
            bif r12 -> 28
            bif r6 -> 29
            add r10, r11, r1
            add r10, r10, r8
            lt r12, r9, r10
            bif r12 -> 54
            rwrite a5[r7], r10
            const r11, {GREEN_OFFSET}
            add r7, r7, r11
            loadm r9, m23
            eq r12, r9, r1
            bif r12 -> 55
            rread a5[r7] -> r10
            const r11, {GREEN_BURST}
            sub r11, r9, r11
            lt r12, r10, r11
            bif r12 -> 44
            bif r6 -> 45
            add r10, r11, r1
            add r10, r10, r8
            lt r12, r9, r10
            bif r12 -> 55
            rwrite a5[r7], r10
            bif r2 -> 52
            queue 6
            bif r6 -> 55
            queue 5
            bif r6 -> 55
            drop
            noop
    "
    ))
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn info() -> wire::A4InfoW {
        wire::A4InfoW {
            as_id: 1,
            switches: vec![11],
            internal: vec![],
            borders: vec![],
            own: vec![],
            routes: vec![],
            queue_bytes: 12500,
        }
    }
    fn setup() -> ProgramSetup {
        let mut s = ProgramSetup::new();
        s.set_program(text::parse_tiny_program("stage alu=0 mem=0\n noop").unwrap());
        s
    }
    fn value(entry: &TableEntry) -> u64 {
        match entry.action {
            TableAction::SetMeta { value, .. } => value,
            _ => panic!(),
        }
    }

    #[test]
    fn bounded_prefix_inventory_has_an_explicit_unknown_bucket() {
        let mut i = info();
        for n in 0..150 {
            i.own.push(wire::A4PrefixW {
                addr: 0x0a000000 + n * 256,
                len: 24,
                switch: 11,
                port: 100,
                class: 1,
            });
        }
        let mut s = setup();
        let f = Fairness::configure(&mut s, &i, &[1, 2], &[10_000_000, 0], &[(1000, 0, 0, 1)]);
        assert_eq!(
            (f.source_groups, f.overflow_prefixes, f.unpoliced_ports),
            (128, 23, 1)
        );
        let w = s.into_wire();
        assert_eq!(w.registers[0].size, 4096);
        let source = w.tables.iter().find(|t| t.id.0 == T_SOURCE).unwrap();
        let slots: BTreeSet<_> = source.initial_entries.iter().map(value).collect();
        assert_eq!(slots.len(), 127);
        assert_eq!(*slots.first().unwrap(), 16);
        assert_eq!(*slots.last().unwrap(), 127 * 16);
    }

    #[test]
    fn lines_refill_at_equal_static_shares_with_capped_bursts() {
        let p = Port {
            id: 1,
            slot: 0,
            bytes_per_s: 1000,
        };
        assert_eq!(value(&line(&p, false, 0)), 4000);
        assert_eq!(value(&line(&p, false, 1_000_000_000)), 5000);
        assert_eq!(value(&line(&p, true, 1_000_000_000)), 2500);
        let mut s = setup();
        let mut f = Fairness::configure(&mut s, &info(), &[1], &[8000], &[(1000, 0, 0, 1)]);
        assert_eq!(f.tick(0).len(), 4);
        assert!(f.tick(49_999_999).is_empty());
        assert_eq!(f.tick(50_000_000).len(), 4);
        assert!(f.sync_installed(&[(1000, 0, 0, 1)]).is_empty());
        assert_eq!(f.sync_installed(&[(1001, 0, 0, 1)]).len(), 2);
        assert_eq!(f.sync_installed(&[]).len(), 1);
    }

    #[test]
    fn extra_stages_stay_bounded_and_never_rewrite_dscp() {
        let p = pipeline();
        assert_eq!(p.stages.len(), 4);
        assert_eq!(p.stages.last().unwrap().instrs.len(), 56);
        for s in p.stages {
            assert!(s.instrs.len() <= 64);
            assert!(
                !s.instrs
                    .iter()
                    .any(|i| matches!(i, Instr::StoreField { .. }))
            );
            for (at, i) in s.instrs.iter().enumerate() {
                if let Instr::BranchIf { target, .. } = i {
                    assert!(*target as usize > at && (*target as usize) < s.instrs.len());
                }
            }
        }
        for bytes in [12500, 25000, 37500] {
            let q = queue_specs(bytes);
            assert_eq!(q.len(), 7);
            assert!(q.iter().map(|q| q.max_packets as u64 * 1000).sum::<u64>() <= bytes);
            assert!(q.iter().all(|q| q.max_packets > 0));
            assert_eq!((q[3].weight, q[5].weight), (1, 2));
        }
    }
}
