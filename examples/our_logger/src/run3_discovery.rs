//! Run 3 timer-generation discovery. This module is independently executable
//! and tested before any change to the existing truth logger is selected.
//! Destination volume has priority: all learned IP IDs have destination counters;
//! pairs are inventory-only and their eligible volume remains explicitly untracked.
use std::collections::BTreeMap;
use switch_program_sdk::__export::postcard;
use switch_program_sdk::{wire as w, *};

pub const IP_LIMIT: usize = 350;
pub const PAIR_LIMIT: usize = 512;
pub const COUNTED_PAIRS: usize = 0;
pub const DEFAULT_BUCKETS: usize = 8;
pub const MAX_BUCKETS: usize = 16;
pub const WAYS: usize = 4;
pub const MAX_GENERATION: u16 = u16::MAX;
const MAX_GENERATION_BASE: u64 = (MAX_GENERATION as u64) << 3;
const GENERATION_MASK: u64 = !7;
const TABLE: u32 = 7;
const REGISTER: u32 = 7;
pub const COUNTER: u32 = 7;
pub const CAMERA_LIMIT: usize = 8;
pub const HOST_LIMIT: usize = 16;
pub const INTERFACE_LIMIT: usize = 20;
pub const SYNC_PORTS: [u16; 2] = [101, 102];
/// Native Sync class order. Controller wire encoders may reorder these columns.
pub const SYNC_OTHER: usize = 0;
pub const SYNC_TCP: usize = 1;
pub const SYNC_UDP: usize = 2;
pub const SYNC_ACK: usize = 3;
const CAMERA_TABLE: u32 = 8;
const GENERATION_KEY: u64 = 1 << 40;
const GENERATION_ENTRY: u64 = 1024;
// m60 raw pair, 61 class, 62 generation base, 63 pair slot, 64/65 IP IDs,
// 66 table miss, 67 eligibility, 68 high-water delta, 69/70/71 record deltas,
// 72 insert, 73 hash bucket, 74 bucket full, 75/76 register/counter bucket base,
// 77 old header, 78 used count, 79 accepted generation, 80/81 slot addresses,
// 84 skip bucket probing. Every per-packet flag is initialized before use.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pair {
    pub src: u32,
    pub dst: u32,
    pub class: u8,
}
fn pair_key(src: u16, dst: u16, class: u8) -> u64 {
    (1 << 32) + (u64::from(src) * 512 + u64::from(dst)) * 4 + u64::from(class)
}

fn stage(body: &str) -> StageProgram {
    let resolved = super::low_ttl::stage(body).replace("alu=40 mem=8", "alu=64 mem=16");
    text::parse_tiny_program(&resolved)
        .expect("run3 discovery assembly")
        .stages
        .remove(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub buckets: usize,
}
impl Layout {
    pub fn new(buckets: usize) -> Self {
        assert!(buckets.is_power_of_two() && buckets <= MAX_BUCKETS);
        Self { buckets }
    }
    pub fn bucket(&self, pair: Pair) -> usize {
        (pair.src ^ pair.dst ^ u32::from(pair.class)) as usize & (self.buckets - 1)
    }
    pub fn register_base(&self, bucket: usize) -> usize {
        1 + bucket * 16
    }
    pub fn counter_base(&self, bucket: usize) -> usize {
        1 + bucket * 9
    }
    pub fn full_attempts(&self) -> usize {
        1 + self.buckets * 9
    }
    pub fn untracked(&self) -> usize {
        self.full_attempts() + 1
    }
    pub fn pairs(&self) -> usize {
        self.untracked() + 2
    }
    pub fn ips(&self) -> usize {
        self.pairs() + 2 * COUNTED_PAIRS
    }
    pub fn unknown_destination(&self) -> usize {
        self.ips() + 2 * IP_LIMIT
    }
    pub fn basic(&self) -> usize {
        self.unknown_destination() + 2
    }
    pub fn classes(&self) -> usize {
        self.basic() + HOST_LIMIT * 4
    }
    pub fn repeats(&self) -> usize {
        self.classes() + HOST_LIMIT * 2
    }
    pub fn interfaces(&self) -> usize {
        self.repeats() + HOST_LIMIT * 2
    }
    pub fn cameras(&self) -> usize {
        self.interfaces() + INTERFACE_LIMIT * 4
    }
    pub fn counter_len(&self) -> usize {
        self.sync() + SYNC_PORTS.len() * 8
    }
    /// Per app slot: ingress ACKs, then offered-to-host ACKs.
    pub fn acks(&self) -> usize {
        self.cameras() + CAMERA_LIMIT * 2
    }
    /// Per selected port: four ingress classes followed by four host-offer
    /// classes, using SYNC_OTHER/TCP/UDP/ACK. Sample these only on switch 1.
    pub fn sync(&self) -> usize {
        self.acks() + HOST_LIMIT * 2
    }
    pub fn sequence_registers(&self) -> usize {
        1 + self.buckets * 16
    }
}

pub struct Pipeline {
    pub setup: ProgramSetup,
    pub layout: Layout,
}
impl Pipeline {
    pub fn new(buckets: usize, hosts: usize) -> Self {
        let layout = Layout::new(buckets);
        assert!(hosts > 0 && hosts <= HOST_LIMIT);
        #[cfg(target_arch = "wasm32")]
        {
            assert_eq!(
                (buckets, hosts),
                (DEFAULT_BUCKETS, HOST_LIMIT),
                "WASM uses measured run3 configuration"
            );
            let program = postcard::from_bytes(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/run3-program.bin"
            )))
            .expect("precompiled run3 program");
            return Self::with_program(layout, program);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let prep = stage(&format!(
                "
            const r0,0
            storem m85,r0
            load r1, ip_src
            table t8, r1 -> m89
            {}
            load r2, ip_dst
            or r1, r1, r2
            storem m60, r1
            load r1, kind
            const r2, 4
            eq r3, r1, r2
            add r4, r3, r3
            add r3, r3, r4
            bif r1 -> @class
            load r1, ip_proto
            const r2, 6
            eq r3, r1, r2
            const r2, 17
            eq r4, r1, r2
            add r4, r4, r4
            add r3, r3, r4
            class:
            storem m61, r3
            load r1, ip_src
            load r2, ip_dst
            xor r1, r1, r2
            xor r1, r1, r3
            const r2, {}
            and r1, r1, r2
            storem m73, r1
            noop",
                "add r1, r1, r1\n".repeat(32),
                buckets - 1
            ));
            let lookup = stage(&format!(
                "
            const r0, 0
            load r2, ingress_port
            const r3, 100
            sub r2, r2, r3
            const r3, {hosts}
            lt r4, r2, r3
            storem m67, r4
            storem m66, r0
            storem m65, r0
            storem m62, r0
            loadm r6,m94
            add r6,r6,r6
            const r7,{basic}
            add r6,r6,r7
            storem m99,r6
            const r5, {GENERATION_KEY}
            table t{TABLE}, r5 -> m51
            eq r4, r4, r0
            bif r4 -> @end
            storem m50, r0
            load r1, ip_src
            table t{TABLE}, r1 -> m51
            loadm r2, m50
            storem m50, r0
            load r1, ip_dst
            table t{TABLE}, r1 -> m51
            loadm r3, m50
            storem m65, r3
            eq r5, r2, r0
            eq r6, r3, r0
            or r5, r5, r6
            bif r5 -> @miss
            {}
            add r2, r2, r3
            add r2, r2, r2
            add r2, r2, r2
            loadm r4, m61
            add r2, r2, r4
            const r4, 4294967296
            add r2, r2, r4
            storem m50, r0
            table t{TABLE}, r2 -> m51
            loadm r4, m50
            eq r5, r4, r0
            miss:
            storem m66, r5
            loadm r2,m91
            const r3,1
            add r2,r2,r3
            add r2,r2,r2
            add r2,r2,r2
            loadm r3,m61
            add r2,r2,r3
            storem m86,r2
            end:
            noop",
                "add r2, r2, r2\n".repeat(9),
                basic = layout.basic()
            ));
            // One global high-water mark prevents delayed control updates from
            // resurrecting older bucket generations. All bucket reset is lazy.
            let header = stage(&format!(
                "
            const r0, 0
            const r1, 1
            load r2,ingress_port
            const r3,101
            sub r2,r2,r3
            const r3,2
            lt r3,r2,r3
            load r4,size
            lt r4,r0,r4
            and r3,r3,r4
            storem m96,r3
            add r2,r2,r2
            add r2,r2,r2
            add r2,r2,r2
            loadm r3,m61
            add r2,r2,r3
            const r3,{sync}
            add r2,r2,r3
            storem m97,r2
            storem m68, r0
            storem m72, r0
            storem m74, r0
            storem m84, r1
            loadm r2, m66
            eq r2, r2, r0
            bif r2 -> @end
            loadm r2, m62
            eq r3, r2, r0
            bif r3 -> @end
            const r3, {MAX_GENERATION_BASE}
            lt r3, r3, r2
            bif r3 -> @end
            const r3, 7
            and r4, r2, r3
            bif r4 -> @end
            rread a{REGISTER}[r0] -> r4
            lt r5, r2, r4
            bif r5 -> @end
            sub r4, r2, r4
            storem m68, r4
            rwrite a{REGISTER}[r0], r2
            storem m79, r2
            loadm r4, m73
            add r5, r4, r4
            add r5, r5, r5
            add r5, r5, r5
            add r6, r5, r4
            add r6, r6, r1
            storem m76, r6
            add r5, r5, r5
            add r5, r5, r1
            storem m75, r5
            rread a{REGISTER}[r5] -> r6
            storem m77, r6
            const r7, {GENERATION_MASK}
            and r7, r6, r7
            eq r7, r7, r2
            const r8, 0
            eq r7, r7, r0
            bif r7 -> @ready
            and r8, r6, r3
            ready:
            storem m78, r8
            storem m84, r0
            end:
            noop",
                sync = layout.sync()
            ));
            let mut body = format!(
                "
            const r0, 0
            const r1, 1
            const r2, 2
            loadm r3, m84
            bif r3 -> @end
            loadm r4, m60
            loadm r5, m86
            loadm r6, m78
            loadm r7, m75
            add r7, r7, r1
        "
            );
            for _ in 0..WAYS {
                body += &format!(
                    "
                eq r8, r6, r0
                bif r8 -> @vacant
                rread a{REGISTER}[r7] -> r8
                add r9, r7, r1
                rread a{REGISTER}[r9] -> r9
                eq r8, r8, r4
                eq r9, r9, r5
                and r8, r8, r9
                bif r8 -> @end
                sub r6, r6, r1
                add r7, r7, r2
            "
                );
            }
            body += "storem m74, r1\nbif r1 -> @end\nvacant:\nstorem m80, r7\nstorem m72, r1\nend:\nnoop";
            let probe = stage(&body);
            let mut write = stage(&format!(
                "
            const r0, 0
            const r1, 1
            load r2,harness_egress
            const r3,102
            sub r2,r2,r3
            const r3,2
            lt r3,r2,r3
            load r4,size
            lt r4,r0,r4
            and r3,r3,r4
            storem m98,r3
            loadm r2, m72
            eq r2, r2, r0
            bif r2 -> @end
            loadm r3, m75
            loadm r4, m80
            loadm r5, m76
            loadm r6, m77
            loadm r7, m79
            loadm r8, m78
            add r7, r7, r8
            add r7, r7, r1
            sub r6, r7, r6
            storem m69, r6
            rwrite a{REGISTER}[r3], r7
            rread a{REGISTER}[r4] -> r6
            loadm r7, m60
            sub r6, r7, r6
            storem m70, r6
            rwrite a{REGISTER}[r4], r7
            sub r6, r4, r3
            add r5, r5, r6
            storem m81, r5
            add r4, r4, r1
            rread a{REGISTER}[r4] -> r6
            loadm r7, m86
            sub r6, r7, r6
            storem m71, r6
            rwrite a{REGISTER}[r4], r7
            end:
            noop"
            ));
            // Sequence zero is ambiguous (missing/first packet): skip it. Highest
            // zero is therefore a sufficient uninitialized sentinel. Decreases,
            // including resets/wraps, are observations below the prior maximum.
            let sequence = stage(&format!(
                "
            const r0,0
            const r1,1
            storem m92,r0
            storem m93,r0
            loadm r2,m67
            eq r2,r2,r0
            bif r2 -> @end
            load r2,kind
            bif r2 -> @end
            load r2,seq
            eq r3,r2,r0
            bif r3 -> @end
            loadm r3,m91
            const r4,{base}
            add r3,r3,r4
            rread a7[r3] -> r4
            eq r5,r2,r4
            storem m92,r5
            lt r6,r2,r4
            storem m93,r6
            or r5,r5,r6
            bif r5 -> @end
            rwrite a7[r3],r2
            end:
            noop",
                base = layout.sequence_registers()
            ));
            append(&mut write, sequence);
            let mirror = stage(&format!(
                "
            const r0, 0
            const r1, 1
            loadm r2, m68
            counter c{COUNTER}[r0], r2
            loadm r2, m72
            eq r3, r2, r0
            bif r3 -> @counts
            loadm r4, m76
            loadm r5, m69
            counter c{COUNTER}[r4], r5
            loadm r4, m81
            loadm r5, m70
            counter c{COUNTER}[r4], r5
            add r4, r4, r1
            loadm r5, m71
            counter c{COUNTER}[r4], r5
            counts:
            const r4, {full}
            loadm r5, m74
            counter c{COUNTER}[r4], r5
            loadm r4,m96
            eq r4,r4,r0
            bif r4 -> @after_sync
            loadm r4,m97
            counter c7[r4],r1
            after_sync:
            loadm r4, m67
            eq r5, r4, r0
            bif r5 -> @end
    loadm r2,m94
    const r3,{repeats}
    add r2,r2,r3
    loadm r3,m92
    counter c7[r2],r3
    add r2,r2,r1
    loadm r3,m93
    counter c7[r2],r3
            const r4, {untracked}
            counter c{COUNTER}[r4], r1
            add r4, r4, r1
            load r9, size
            counter c{COUNTER}[r4], r9
            ips:
            load r4,kind
            bif r4 -> @destination
            loadm r4,m85
            eq r5,r4,r0
            bif r5 -> @destination
            sub r4,r4,r1
            add r4,r4,r4
            const r5,{camera}
            add r4,r4,r5
            counter c7[r4],r1
            destination:
            loadm r4, m65
            eq r5, r4, r0
            bif r5 -> @unknown_destination
            sub r4, r4, r1
            add r4, r4, r4
            const r5, {ips}
            add r4, r4, r5
            bif r1 -> @destination_count
            unknown_destination:
            const r4, {unknown_destination}
            destination_count:
            counter c{COUNTER}[r4], r1
            add r4, r4, r1
            counter c{COUNTER}[r4], r9
            end:
            noop",
                unknown_destination = layout.unknown_destination(),
                camera = layout.cameras(),
                full = layout.full_attempts(),
                untracked = layout.untracked(),
                repeats = layout.repeats(),
                ips = layout.ips()
            ));
            let program = TinyProgram {
                stages: vec![
                    ingress_stage(layout),
                    prep,
                    lookup,
                    header,
                    probe,
                    write,
                    mirror,
                    egress_stage(layout),
                ],
            };
            Self::with_program(layout, program)
        }
    }
    fn with_program(layout: Layout, program: TinyProgram) -> Self {
        let buckets = layout.buckets;
        let mut setup = ProgramSetup::new();
        setup.declare_table(TABLE, MatchKind::Exact, 1024);
        setup.declare_register_array(REGISTER, (1 + buckets * 16 + HOST_LIMIT) as u32);
        setup.declare_table(CAMERA_TABLE, MatchKind::Exact, CAMERA_LIMIT as u32);
        setup.declare_counter_array(COUNTER, layout.counter_len() as u32);
        setup.add_entry(TABLE, generation_entry(1));
        setup.set_program(program);
        Self { setup, layout }
    }
}

fn append(a: &mut StageProgram, b: StageProgram) {
    let offset = a.instrs.len() as u32;
    a.instrs.extend(b.instrs.into_iter().map(|mut i| {
        if let Instr::BranchIf { target, .. } = &mut i {
            *target += offset;
        }
        i
    }));
    a.max_alu_ops += b.max_alu_ops;
    a.max_memory_accesses += b.max_memory_accesses;
}

/// Slots are permanent for a run; install replacements with delete+install.
/// Both observation sides key by the camera source IP.
pub fn camera_actions(ip: u32, slot: usize) -> Vec<Action> {
    assert!(slot < CAMERA_LIMIT);
    vec![
        actions::delete_entry(CAMERA_TABLE, slot as u64 + 1),
        actions::install_entry(
            CAMERA_TABLE,
            TableEntry {
                id: w::EntryIdW(slot as u64 + 1),
                key: u64::from(ip),
                prefix_len: 0,
                priority: 0,
                action: TableAction::SetMeta {
                    key: w::MetaKeyW(85),
                    value: slot as u64 + 1,
                },
            },
        ),
    ]
}

fn ingress_stage(l: Layout) -> StageProgram {
    stage(&format!(
        "
    load r0,kind
    const r1,{keepalive}
    eq r2,r0,r1
    bif r2 -> @keepalive
    load r0,ip_proto
    const r1,93
    eq r2,r0,r1
    bif r2 -> @report
    const r0,0
    const r1,1
    load r2,ingress_port
    const r3,100
    lt r4,r2,r3
    sub r5,r2,r3
    storem m91,r5
    add r7,r5,r5
    storem m94,r7
    bif r4 -> @network
    const r3,96
    sub r2,r2,r3
    network:
    add r2,r2,r2
    add r2,r2,r2
    const r3,{interfaces}
    add r2,r2,r3
    load r3,src_port
    load r5,dst_port
    or r8,r3,r5
    lt r8,r0,r8
    counter c7[r2],r8
    const r3,2
    add r2,r2,r3
    load r3,ip_ttl
    const r5,63
    lt r5,r5,r3
    counter c7[r2],r5
    add r2,r2,r1
    const r5,65
    lt r5,r5,r3
    counter c7[r2],r5
    bif r4 -> @egress
    load r2,kind
    const r3,4
    eq r2,r2,r3
    const r3,{acks}
    add r7,r7,r3
    counter c7[r7],r2
    egress:
    load r2,harness_egress
    eq r3,r2,r0
    bif r3 -> @end
    sub r2,r2,r1
    const r3,100
    lt r4,r2,r3
    bif r4 -> @egress_network
    const r3,96
    sub r2,r2,r3
    egress_network:
    add r2,r2,r2
    add r2,r2,r2
    const r3,{ports}
    add r2,r2,r3
    counter c7[r2],r8
    bif r1 -> @end
    keepalive:
    punt 1
    report:
    punt 2
    end:
    noop",
        keepalive = KIND_KEEPALIVE,
        interfaces = l.interfaces(),
        acks = l.acks(),
        ports = l.interfaces() + 1
    ))
}

fn egress_stage(l: Layout) -> StageProgram {
    stage(&format!(
        "
    const r0,0
    const r1,1
    loadm r2,m67
    eq r3,r2,r0
    bif r3 -> @egress
    loadm r2,m99
    counter c7[r2],r1
    add r2,r2,r1
    load r3,size
    counter c7[r2],r3
    load r3,kind
    bif r3 -> @sequence_counts
    loadm r2,m94
    const r3,{classes}
    add r2,r2,r3
    loadm r3,m61
    eq r4,r3,r1
    counter c7[r2],r4
    add r2,r2,r1
    const r4,2
    eq r3,r3,r4
    counter c7[r2],r3
    sequence_counts:
    egress:
    load r2,harness_egress
    sub r2,r2,r1
    const r3,100
    sub r5,r2,r3
    const r3,16
    lt r4,r5,r3
    eq r4,r4,r0
    bif r4 -> @end
    add r5,r5,r5
    const r3,{acks}
    add r2,r5,r3
    load r3,kind
    const r4,4
    eq r3,r3,r4
    counter c7[r2],r3
    add r5,r5,r5
    const r3,{receive}
    add r2,r5,r3
    counter c7[r2],r1
    add r2,r2,r1
    load r3,size
    counter c7[r2],r3
    loadm r2,m98
    eq r2,r2,r0
    bif r2 -> @camera
    add r2,r5,r5
    loadm r3,m61
    add r2,r2,r3
    const r3,{sync}
    add r2,r2,r3
    counter c7[r2],r1
    camera:
    load r3,kind
    bif r3 -> @end
    loadm r2,m85
    eq r3,r2,r0
    bif r3 -> @end
    sub r2,r2,r1
    add r2,r2,r2
    const r3,{camera}
    add r2,r2,r3
    counter c7[r2],r1
    end:
    noop",
        classes = l.classes(),
        acks = l.acks() + 1,
        sync = l.sync() - 4,
        receive = l.basic() + 2,
        camera = l.cameras() + 1
    ))
}

fn generation_entry(generation: u16) -> TableEntry {
    TableEntry {
        id: w::EntryIdW(GENERATION_ENTRY),
        key: GENERATION_KEY,
        prefix_len: 0,
        priority: 0,
        action: TableAction::SetMeta {
            key: w::MetaKeyW(62),
            value: u64::from(generation) << 3,
        },
    }
}

fn install(id: u64, key: u64, meta: u32, value: u64) -> w::ActionW {
    w::ActionW::InstallTableEntry {
        table_id: w::TableIdW(TABLE),
        entry: w::TableEntryW {
            id: w::EntryIdW(id),
            key,
            prefix_len: 0,
            priority: 0,
            action: w::TableActionW::SetMeta {
                key: w::MetaKeyW(meta),
                value,
            },
        },
    }
}
fn delete(id: u64) -> w::ActionW {
    w::ActionW::DeleteTableEntry {
        table_id: w::TableIdW(TABLE),
        entry_id: w::EntryIdW(id),
    }
}

/// Replace the control entry through ordinary configuration actions. Value zero
/// is reserved for a missing entry, so generation 1 is the first valid epoch.
pub fn generation_actions(generation: u16) -> Vec<w::ActionW> {
    assert!(generation > 0);
    vec![
        delete(GENERATION_ENTRY),
        install(
            GENERATION_ENTRY,
            GENERATION_KEY,
            62,
            u64::from(generation) << 3,
        ),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    Length,
    Header,
    Class,
    FutureGeneration,
    RegressedSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingBucket {
    pub generation: u16,
    pub records: Vec<Pair>,
    pub source_ports: Vec<u16>,
}

pub fn pending_buckets(
    snapshot: &[u64],
    layout: Layout,
) -> Result<Vec<PendingBucket>, SnapshotError> {
    if snapshot.len() != layout.counter_len() {
        return Err(SnapshotError::Length);
    }
    let observed = snapshot[0];
    if observed > MAX_GENERATION_BASE || observed & 7 != 0 {
        return Err(SnapshotError::Header);
    }
    let mut result = Vec::new();
    for bucket in 0..layout.buckets {
        let base = layout.counter_base(bucket);
        let header = snapshot[base];
        let generation = header >> 3;
        let used = header & 7;
        if generation > u64::from(MAX_GENERATION)
            || used > WAYS as u64
            || (generation == 0 && used != 0)
            || (header & GENERATION_MASK) > observed
        {
            return Err(SnapshotError::Header);
        }
        let mut records = Vec::new();
        let mut source_ports = Vec::new();
        for way in 0..used as usize {
            let key = snapshot[base + 1 + 2 * way];
            let class = snapshot[base + 2 + 2 * way];
            if class >> 2 == 0 || class >> 2 > HOST_LIMIT as u64 {
                return Err(SnapshotError::Class);
            }
            records.push(Pair {
                src: (key >> 32) as u32,
                dst: key as u32,
                class: (class & 3) as u8,
            });
            source_ports.push(99 + (class >> 2) as u16);
        }
        result.push(PendingBucket {
            generation: generation as u16,
            records,
            source_ports,
        });
    }
    Ok(result)
}

pub struct Learner {
    pub ips: BTreeMap<u32, u16>,
    pub pairs: BTreeMap<Pair, u16>,
    pub source_ports: BTreeMap<u32, std::collections::BTreeSet<u16>>,
    pub first_observed_by_ns: BTreeMap<Pair, u64>,
    /// Rejected discovery records, not unique pairs or traffic drops.
    pub capacity_rejections: u64,
    pub generation_exhausted: bool,
    generation: u16,
    observed_generation: u16,
    consumed: Vec<(u16, usize)>,
    last_poll: Option<(u64, Vec<w::ActionW>)>,
}
impl Default for Learner {
    fn default() -> Self {
        Self::with_generation(1)
    }
}
impl Learner {
    /// Also permits bounded tests near the generation limit without thousands
    /// of timer calls. The caller must publish the matching control entry.
    pub fn with_generation(generation: u16) -> Self {
        assert!(generation > 0);
        Self {
            ips: BTreeMap::new(),
            pairs: BTreeMap::new(),
            source_ports: BTreeMap::new(),
            first_observed_by_ns: BTreeMap::new(),
            capacity_rejections: 0,
            generation_exhausted: false,
            generation,
            observed_generation: 0,
            consumed: Vec::new(),
            last_poll: None,
        }
    }
    pub fn generation(&self) -> u16 {
        self.generation
    }

    /// Consume append-only bucket prefixes. Repeated timestamps retry the same
    /// actions; older timestamps cannot replay an old generation update.
    pub fn timer(
        &mut self,
        snapshot: &[u64],
        buckets: usize,
        now_ns: u64,
    ) -> Result<Vec<w::ActionW>, SnapshotError> {
        if let Some((last, actions)) = &self.last_poll {
            if now_ns == *last {
                return Ok(actions.clone());
            }
            if now_ns < *last {
                return Ok(Vec::new());
            }
        }
        let layout = Layout::new(buckets);
        let rows = pending_buckets(snapshot, layout)?;
        let observed = (snapshot[0] >> 3) as u16;
        if observed > self.generation {
            return Err(SnapshotError::FutureGeneration);
        }
        if observed < self.observed_generation {
            return Err(SnapshotError::RegressedSnapshot);
        }
        if !self.consumed.is_empty() && self.consumed.len() != buckets {
            return Err(SnapshotError::Length);
        }
        // Validate every cursor before mutating controller state.
        let mut fresh = Vec::new();
        for (bucket, row) in rows.iter().enumerate() {
            let previous = self.consumed.get(bucket).copied().unwrap_or_default();
            if row.generation < previous.0
                || (row.generation == previous.0 && row.records.len() < previous.1)
            {
                return Err(SnapshotError::RegressedSnapshot);
            }
            let from = if row.generation == previous.0 {
                previous.1
            } else {
                0
            };
            fresh.extend(
                row.records[from..]
                    .iter()
                    .copied()
                    .zip(row.source_ports[from..].iter().copied()),
            );
        }
        let mut actions = Vec::new();
        let mut scheduled = std::collections::BTreeSet::new();
        for (pair, port) in fresh {
            // IP volume is independent of the bounded pair inventory. Admit a
            // new destination before its source if only one identity slot is left.
            // Known identities are still repaired when the pair cannot be stored.
            let mut rejected = false;
            for ip in [pair.dst, pair.src] {
                let id = if let Some(id) = self.ips.get(&ip) {
                    *id
                } else if self.ips.len() < IP_LIMIT {
                    let id = self.ips.len() as u16 + 1;
                    self.ips.insert(ip, id);
                    id
                } else {
                    rejected = true;
                    continue;
                };
                if scheduled.insert(u64::from(id)) {
                    actions.extend([
                        delete(u64::from(id)),
                        install(u64::from(id), u64::from(ip), 50, u64::from(id)),
                    ]);
                }
            }
            if self.ips.contains_key(&pair.src) {
                self.source_ports.entry(pair.src).or_default().insert(port);
            }
            if !self.ips.contains_key(&pair.src)
                || !self.ips.contains_key(&pair.dst)
                || (!self.pairs.contains_key(&pair) && self.pairs.len() == PAIR_LIMIT)
            {
                rejected = true;
            }
            if rejected {
                self.capacity_rejections += 1;
                continue;
            }
            let next = self.pairs.len() as u16 + 1;
            let id = *self.pairs.entry(pair).or_insert(next);
            self.first_observed_by_ns.entry(pair).or_insert(now_ns);
            let slot = u64::from(id).min(COUNTED_PAIRS as u64 + 1);
            let entry = IP_LIMIT as u64 + u64::from(id);
            if scheduled.insert(entry) {
                actions.extend([
                    delete(entry),
                    install(
                        entry,
                        pair_key(self.ips[&pair.src], self.ips[&pair.dst], pair.class),
                        50,
                        slot,
                    ),
                ]);
            }
        }
        self.observed_generation = observed;
        self.consumed = rows
            .iter()
            .map(|row| (row.generation, row.records.len()))
            .collect();
        if let Some(next) = self.generation.checked_add(1) {
            self.generation = next;
        } else {
            // Never reuse an epoch: untouched buckets can retain stamps for the
            // entire run. Freeze flushing, while forwarding/counting continues.
            self.generation_exhausted = true;
        }
        actions.extend(generation_actions(self.generation));
        assert!(postcard::to_allocvec(&actions).unwrap().len() <= 4096);
        self.last_poll = Some((now_ns, actions.clone()));
        Ok(actions)
    }
}

pub fn timer_bytes(values: Vec<u64>, full_drops: bool) -> usize {
    let mut drops = vec![];
    if full_drops {
        for port in (0..4).chain(100..116) {
            drops.push(w::PortDropsW {
                port,
                dropped: (1 << 21) - 1,
                policy: (1 << 21) - 1,
                queues: vec![(1 << 21) - 1; 2],
            });
        }
    }
    postcard::to_allocvec(&w::TimerEventW {
        now_ns: 40_000_000_000,
        port_drops: drops,
        counters: vec![w::CounterSnapshotW {
            id: w::CounterArrayIdW(COUNTER),
            values,
        }],
    })
    .unwrap()
    .len()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use competitive_net_sim::{packet::*, tinyvm as vm, types::*};

    pub struct Probe {
        pub program: vm::TinyProgram,
        pub state: vm::TinyVmState,
        pub layout: Layout,
    }
    impl Probe {
        pub fn new(buckets: usize, hosts: usize) -> Self {
            let pipeline = Pipeline::new(buckets, hosts);
            let setup = pipeline.setup.into_wire();
            let mut state = vm::TinyVmState::default();
            for t in setup.tables {
                let mut table = vm::MatchActionTable::new(
                    TableId::new(t.id.0),
                    vm::MatchKind::Exact,
                    t.max_entries as usize,
                );
                for e in t.initial_entries {
                    let w::TableActionW::SetMeta { key, value } = e.action else {
                        panic!()
                    };
                    table
                        .install(vm::TableEntry {
                            id: EntryId::new(e.id.0),
                            key: e.key,
                            prefix_len: e.prefix_len,
                            priority: e.priority,
                            action: vm::TableAction::SetMeta {
                                key: MetaKey::new(key.0),
                                value,
                            },
                        })
                        .unwrap();
                }
                state.tables.push(table);
            }
            for r in setup.registers {
                state.registers.push(vm::RegisterArray::new(
                    RegisterArrayId::new(r.id.0),
                    r.size as usize,
                ));
            }
            for c in setup.counters {
                state.counters.push(vm::CounterArray::new(
                    CounterArrayId::new(c.id.0),
                    c.size as usize,
                ));
            }
            let program = vm::TinyProgram {
                stages: setup
                    .program
                    .stages
                    .iter()
                    .map(super::super::low_ttl::tests::decode_wire_stage)
                    .collect(),
            };
            vm::validate(&program, &state, &vm::ValidatorLimits::default()).unwrap();
            Self {
                program,
                state,
                layout: pipeline.layout,
            }
        }
        pub fn packet(&mut self, pair: Pair, host: u16, bytes: u64) {
            let mut packet = Packet::new(PacketId::new(1), std::time::Duration::ZERO, bytes);
            packet.ip_src = IpAddr(pair.src);
            packet.ip_dst = IpAddr(pair.dst);
            packet.ingress_port = Some(PortId::new(host));
            packet.ip_proto = match pair.class {
                1 | 3 => 6,
                2 => 17,
                _ => 0,
            };
            if pair.class == 3 {
                packet.kind = PacketKind::Ack;
            }
            self.run(packet);
        }
        pub fn run(&mut self, mut packet: Packet) -> vm::StageDecision {
            let mut result = vm::PipelineResult::default();
            for stage in &self.program.stages {
                let decision = vm::run_stage(stage, &mut packet, &mut self.state, &mut result);
                if decision != vm::StageDecision::Continue {
                    return decision;
                }
            }
            vm::StageDecision::Continue
        }
        pub fn snapshot(&self) -> Vec<u64> {
            self.state.counters[0].data.clone()
        }
        pub fn apply(&mut self, actions: &[Action]) {
            for action in actions {
                match action {
                    Action::DeleteTableEntry { table_id, entry_id } => {
                        self.state
                            .tables
                            .iter_mut()
                            .find(|t| t.table_id.0 == table_id.0)
                            .unwrap()
                            .delete(EntryId::new(entry_id.0));
                    }
                    Action::InstallTableEntry { table_id, entry } => {
                        let TableAction::SetMeta { key, value } = entry.action else {
                            panic!()
                        };
                        self.state
                            .tables
                            .iter_mut()
                            .find(|t| t.table_id.0 == table_id.0)
                            .unwrap()
                            .install(vm::TableEntry {
                                id: EntryId::new(entry.id.0),
                                key: entry.key,
                                prefix_len: entry.prefix_len,
                                priority: entry.priority,
                                action: vm::TableAction::SetMeta {
                                    key: MetaKey::new(key.0),
                                    value,
                                },
                            })
                            .unwrap();
                    }
                    _ => panic!("unexpected {action:?}"),
                }
            }
        }
        fn poll(&mut self, l: &mut Learner, ns: u64) {
            let actions = l.timer(&self.snapshot(), self.layout.buckets, ns).unwrap();
            self.apply(&actions);
        }
        fn destination(&self, l: &Learner, ip: u32) -> (u64, u64) {
            let i = self.layout.ips() + 2 * (usize::from(l.ips[&ip]) - 1);
            let s = self.snapshot();
            (s[i], s[i + 1])
        }
        fn unknown(&self) -> (u64, u64) {
            let i = self.layout.unknown_destination();
            let s = self.snapshot();
            (s[i], s[i + 1])
        }
        fn records(&self) -> Vec<Pair> {
            pending_buckets(&self.snapshot(), self.layout)
                .unwrap()
                .into_iter()
                .flat_map(|r| r.records)
                .collect()
        }
    }
    fn pair(n: u32) -> Pair {
        Pair {
            src: 0xfedcba98,
            dst: 0x80000000 + n,
            class: 2,
        }
    }
    #[test]
    fn real_pipeline_destination_hits_and_inventory_only_partition() {
        let mut p = Probe::new(8, 16);
        let mut l = Learner::default();
        println!(
            "run3 discovery stage instructions {:?}",
            p.program
                .stages
                .iter()
                .map(|s| s.instrs.len())
                .collect::<Vec<_>>()
        );
        for _ in 0..100 {
            p.packet(pair(1), 100, 64)
        }
        assert_eq!(p.records(), [pair(1)]);
        assert_eq!(p.unknown(), (100, 6400));
        p.poll(&mut l, 100_000_000);
        for _ in 0..100 {
            p.packet(pair(1), 100, 64)
        }
        assert_eq!(p.destination(&l, pair(1).dst), (100, 6400));
        assert_eq!(p.unknown(), (100, 6400));
        let s = p.snapshot();
        assert_eq!(
            &s[p.layout.untracked()..p.layout.untracked() + 2],
            &[200, 12800]
        );
        assert_eq!(p.records(), [pair(1)]); // hit never republishes the stale bucket
        p.packet(pair(1), 0, 64);
        assert_eq!(p.destination(&l, pair(1).dst), (100, 6400));
    }
    #[test]
    fn full_colliding_bucket_retries_and_mirrors_negative_deltas() {
        let mut p = Probe::new(1, 1);
        let mut l = Learner::default();
        for i in 0..5 {
            p.packet(pair(i), 100, 64)
        }
        assert_eq!(p.records().len(), 4);
        assert_eq!(p.snapshot()[p.layout.full_attempts()], 1);
        p.poll(&mut l, 100);
        let zero = Pair {
            src: 0,
            dst: 0,
            class: 0,
        };
        p.packet(zero, 100, 64);
        assert_eq!(p.records(), [zero]);
        assert_eq!(&p.snapshot()[2..4], &[0, 4]);
        p.packet(pair(4), 100, 64);
        p.poll(&mut l, 200);
        assert!(l.pairs.contains_key(&pair(4)));
        assert!(l.pairs.contains_key(&zero));
    }
    #[test]
    fn direction_class_and_destination_reconstruction() {
        let mut p = Probe::new(16, 1);
        let mut l = Learner::default();
        let mut pairs = vec![];
        for class in 0..4 {
            pairs.push(Pair {
                src: 1,
                dst: 2,
                class,
            });
            pairs.push(Pair {
                src: 2,
                dst: 1,
                class,
            });
        }
        for pair in &pairs {
            p.packet(*pair, 100, 1)
        }
        p.poll(&mut l, 100);
        assert_eq!(l.pairs.len(), 8);
        for pair in &pairs {
            assert!(l.pairs.contains_key(pair));
            p.packet(*pair, 100, 3)
        }
        assert_eq!(p.destination(&l, 1), (4, 12));
        assert_eq!(p.destination(&l, 2), (4, 12));
    }
    #[test]
    fn missing_delayed_generation_and_lost_identity_installs_recover() {
        let mut p = Probe::new(1, 1);
        let mut l = Learner::default();
        p.packet(pair(1), 100, 64);
        let first = l.timer(&p.snapshot(), 1, 100).unwrap();
        assert_eq!(
            postcard::to_allocvec(&first).unwrap(),
            postcard::to_allocvec(&l.timer(&[], 1, 100).unwrap()).unwrap()
        );
        assert!(l.timer(&[], 1, 99).unwrap().is_empty());
        p.apply(&generation_actions(2)); // lose all identity installs
        p.packet(pair(1), 100, 64);
        p.poll(&mut l, 200);
        p.packet(pair(1), 100, 64);
        assert_eq!(p.destination(&l, pair(1).dst), (1, 64));
        p.apply(&generation_actions(1));
        p.packet(pair(2), 100, 64);
        assert!(!p.records().contains(&pair(2)));
        p.apply(&[delete(GENERATION_ENTRY)]);
        p.packet(pair(2), 100, 64);
        assert!(!p.records().contains(&pair(2)));
        p.poll(&mut l, 300);
        p.packet(pair(2), 100, 64);
        p.poll(&mut l, 400);
        assert!(l.pairs.contains_key(&pair(2)));
    }
    #[test]
    fn malformed_snapshot_atomic_and_final_poll_without_new_packets() {
        let mut p = Probe::new(1, 1);
        let mut l = Learner::default();
        p.packet(pair(1), 100, 1);
        let mut bad = p.snapshot();
        bad[1] = 15;
        assert!(matches!(l.timer(&bad, 1, 100), Err(SnapshotError::Header)));
        assert!(l.pairs.is_empty());
        assert_eq!(l.generation(), 1);
        let mut bad = p.snapshot();
        bad[3] = 0;
        assert!(matches!(l.timer(&bad, 1, 100), Err(SnapshotError::Class)));
        p.poll(&mut l, 100);
        assert_eq!(l.pairs.len(), 1);
        p.poll(&mut l, 200);
        assert_eq!(l.pairs.len(), 1);
    }
    #[test]
    fn generation_255_256_and_terminal_exhaustion() {
        let mut p = Probe::new(1, 1);
        let mut l = Learner::with_generation(255);
        p.apply(&generation_actions(255));
        p.packet(pair(1), 100, 64);
        p.poll(&mut l, 100);
        p.packet(pair(2), 100, 64);
        assert_eq!(
            pending_buckets(&p.snapshot(), p.layout).unwrap()[0].generation,
            256
        );
        assert_eq!(p.records(), [pair(2)]);
        let mut p = Probe::new(1, 1);
        let mut l = Learner::with_generation(65535);
        p.apply(&generation_actions(65535));
        p.packet(pair(1), 100, 64);
        p.poll(&mut l, 100);
        assert!(l.generation_exhausted);
        assert_eq!(l.generation(), 65535);
        for i in 2..7 {
            p.packet(pair(i), 100, 64)
        }
        p.poll(&mut l, 200);
        assert_eq!(l.pairs.len(), 4);
        assert_eq!(p.snapshot()[p.layout.full_attempts()], 2);
    }
    #[test]
    fn all_destinations_have_slots_after_pair_counter_elimination_and_limits_hold() {
        let mut p = Probe::new(16, 1);
        let mut l = Learner::default();
        for i in 0..349 {
            let pair = Pair {
                src: 0,
                dst: i + 1,
                class: 2,
            };
            p.packet(pair, 100, 1);
            p.poll(&mut l, u64::from(i) + 1);
            p.packet(pair, 100, 7);
        }
        assert_eq!(l.ips.len(), 350);
        for ip in 1..350 {
            assert_eq!(p.destination(&l, ip), (1, 7));
        }
        p.packet(
            Pair {
                src: 0,
                dst: 350,
                class: 2,
            },
            100,
            1,
        );
        p.poll(&mut l, 400);
        assert_eq!(l.ips.len(), 350);
        assert_eq!(l.capacity_rejections, 1);
        for i in 0..200 {
            p.packet(
                Pair {
                    src: 1,
                    dst: i + 1,
                    class: 1,
                },
                100,
                1,
            );
            p.poll(&mut l, 500 + u64::from(i));
        }
        assert_eq!(l.pairs.len(), 512);
        assert!(l.capacity_rejections > 1);
    }
    #[test]
    fn stressed_timer_and_identity_action_batches_have_measured_bounds() {
        for buckets in [1, 2, 4, 8, 16] {
            let layout = Layout::new(buckets);
            let mut values = vec![0; layout.counter_len()];
            values[0] = 65535 << 3;
            for b in 0..buckets {
                let at = layout.counter_base(b);
                values[at] = (65535 << 3) | 4;
                for n in 0..4 {
                    values[at + 1 + 2 * n] = u64::MAX;
                    values[at + 2 + 2 * n] = 67;
                }
            }
            let pkts = (1 << 21) - 1;
            let bytes = (1 << 28) - 1;
            values[layout.full_attempts()] = pkts;
            for i in (layout.untracked()..layout.basic()).step_by(2) {
                values[i] = pkts;
                values[i + 1] = bytes;
            }
            for v in &mut values[layout.basic()..] {
                *v = pkts;
            }
            for i in 0..HOST_LIMIT {
                values[layout.basic() + 4 * i + 1] = bytes;
                values[layout.basic() + 4 * i + 3] = bytes;
            }
            let bytes = timer_bytes(values, true);
            if buckets == DEFAULT_BUCKETS {
                assert_eq!(layout.counter_len(), 1050);
                assert_eq!(
                    bytes, 3985,
                    "actual ACK+Sync allocation, including all20 drop rows"
                );
            }
            println!("run3 {buckets} buckets,350 destinations,zero pair volume: timer {bytes} B");
            assert!(bytes <= 4096 || buckets == 16);
            let mut p = Probe::new(buckets, 1);
            for n in 0..buckets * 4 {
                p.packet(
                    Pair {
                        src: (n as u32 + 1) * 0x100000,
                        dst: 0x80000000 + n as u32,
                        class: 2,
                    },
                    100,
                    64,
                );
            }
            let mut l = Learner::default();
            let actions = l.timer(&p.snapshot(), buckets, 100).unwrap();
            let size = postcard::to_allocvec(&actions).unwrap().len();
            println!("run3 {buckets} full buckets install actions {size} B");
            assert!(size <= 4096);
        }
    }
    fn observed(
        src: u32,
        dst: u32,
        port: u16,
        egress: Option<u16>,
        seq: Option<u64>,
        proto: u8,
        kind: PacketKind,
        ttl: u8,
        transport: (Option<u16>, Option<u16>),
    ) -> Packet {
        let mut p = Packet::new(PacketId::new(1), std::time::Duration::ZERO, 123);
        p.ip_src = IpAddr(src);
        p.ip_dst = IpAddr(dst);
        p.ingress_port = Some(PortId::new(port));
        p.harness_egress = egress.map(PortId::new);
        p.seq = seq;
        p.ip_proto = proto;
        p.kind = kind;
        p.ip_ttl = ttl;
        p.src_port = transport.0;
        p.dst_port = transport.1;
        p
    }
    #[test]
    fn actual_ack_counters_cover_every_attachment_in_both_directions() {
        let mut p = Probe::new(DEFAULT_BUCKETS, HOST_LIMIT);
        for host in 100..116 {
            for _ in 0..host - 99 {
                p.run(observed(
                    1,
                    2,
                    host,
                    Some(0),
                    None,
                    6,
                    PacketKind::Ack,
                    64,
                    (None, None),
                ));
            }
            for _ in 0..host - 98 {
                // ACK packet kind takes precedence even with a UDP protocol.
                p.run(observed(
                    2,
                    1,
                    0,
                    Some(host),
                    None,
                    17,
                    PacketKind::Ack,
                    64,
                    (None, None),
                ));
            }
        }
        let snapshot = p.snapshot();
        for slot in 0..HOST_LIMIT {
            assert_eq!(
                &snapshot[p.layout.acks() + slot * 2..p.layout.acks() + slot * 2 + 2],
                &[slot as u64 + 1, slot as u64 + 2]
            );
        }
        let before = p.snapshot();
        for (proto, kind) in [
            (6, PacketKind::Data),
            (17, PacketKind::Data),
            (6, PacketKind::SimpleBgp),
            (93, PacketKind::Ack),
            (6, PacketKind::Keepalive),
        ] {
            p.run(observed(
                1,
                2,
                101,
                Some(102),
                None,
                proto,
                kind,
                64,
                (None, None),
            ));
        }
        assert_eq!(
            &p.snapshot()[p.layout.acks()..p.layout.sync()],
            &before[p.layout.acks()..p.layout.sync()]
        );
        // General attachment ACK totals include a zero-size ACK; only Sync
        // explicitly excludes announcements/zero-size packets.
        let mut zero = observed(
            1,
            2,
            101,
            Some(102),
            None,
            6,
            PacketKind::Ack,
            64,
            (None, None),
        );
        zero.size_bytes = 0;
        p.run(zero);
        assert_eq!(
            p.snapshot()[p.layout.acks() + 2],
            before[p.layout.acks() + 2] + 1
        );
        assert_eq!(
            p.snapshot()[p.layout.acks() + 5],
            before[p.layout.acks() + 5] + 1
        );
    }

    #[test]
    fn actual_sync_classes_are_exclusive_directional_and_ignore_zero_and_internal_packets() {
        let mut p = Probe::new(DEFAULT_BUCKETS, HOST_LIMIT);
        let cases = [
            (6, PacketKind::Data, SYNC_TCP),
            (17, PacketKind::Data, SYNC_UDP),
            (6, PacketKind::Ack, SYNC_ACK),
            (17, PacketKind::Ack, SYNC_ACK),
            (0, PacketKind::Data, SYNC_OTHER),
            (6, PacketKind::SimpleBgp, SYNC_OTHER),
        ];
        let mut expected = [0; 16];
        for (slot, port) in SYNC_PORTS.into_iter().enumerate() {
            for (proto, kind, class) in cases {
                p.run(observed(
                    1,
                    2,
                    port,
                    Some(0),
                    None,
                    proto,
                    kind,
                    64,
                    (None, None),
                ));
                expected[slot * 8 + class] += 1;
                for _ in 0..2 {
                    p.run(observed(
                        2,
                        1,
                        0,
                        Some(port),
                        None,
                        proto,
                        kind,
                        64,
                        (None, None),
                    ));
                    expected[slot * 8 + 4 + class] += 1;
                }
                let mut zero =
                    observed(1, 2, port, Some(port), None, proto, kind, 64, (None, None));
                zero.size_bytes = 0;
                p.run(zero);
            }
            for (proto, kind) in [
                (93, PacketKind::Data),
                (93, PacketKind::Ack),
                (6, PacketKind::Keepalive),
            ] {
                p.run(observed(
                    1,
                    2,
                    port,
                    Some(port),
                    None,
                    proto,
                    kind,
                    64,
                    (None, None),
                ));
            }
        }
        // Adjacent attachments and absent harness output cannot leak into Sync.
        for port in [0, 100, 103, 115] {
            p.run(observed(
                1,
                2,
                port,
                Some(port),
                None,
                6,
                PacketKind::Data,
                64,
                (None, None),
            ));
        }
        p.run(observed(
            1,
            2,
            0,
            None,
            None,
            6,
            PacketKind::Data,
            64,
            (None, None),
        ));
        assert_eq!(&p.snapshot()[p.layout.sync()..], &expected);
        assert_eq!(expected.iter().sum::<u64>(), 36);
        // Zero-size input was excluded only from Sync; the basic packet count
        // retains its original all-eligible-packets semantics.
        assert_eq!(p.snapshot()[p.layout.basic() + 4], 12);
        assert_eq!(p.snapshot()[p.layout.basic() + 6], 18);
    }
    #[test]
    fn ingress_app_sequences_span_endpoints_preserve_full_width_and_survive_epochs() {
        let mut p = Probe::new(8, 16);
        let high = (1u64 << 60) + 9;
        for (i, seq) in [0, 1, 1, high, high, 1, 0].into_iter().enumerate() {
            p.run(observed(
                i as u32,
                i as u32 + 1,
                100,
                None,
                Some(seq),
                6,
                PacketKind::Data,
                64,
                (None, None),
            ));
        }
        let at = p.layout.repeats();
        assert_eq!(&p.snapshot()[at..at + 2], &[2, 1]);
        p.apply(&generation_actions(256));
        p.run(observed(
            99,
            88,
            100,
            None,
            Some(high),
            6,
            PacketKind::Data,
            64,
            (None, None),
        ));
        assert_eq!(&p.snapshot()[at..at + 2], &[3, 1]);
        p.run(observed(
            99,
            88,
            101,
            None,
            Some(high),
            6,
            PacketKind::Data,
            64,
            (None, None),
        ));
        assert_eq!(&p.snapshot()[at + 2..at + 4], &[0, 0]);
        for seq in [1, high] {
            p.run(observed(
                99,
                88,
                100,
                None,
                Some(seq),
                6,
                PacketKind::Ack,
                64,
                (None, None),
            ));
        }
        assert_eq!(&p.snapshot()[at..at + 2], &[3, 1]);
        for seq in [u64::MAX, 0, 1] {
            p.run(observed(
                99,
                88,
                100,
                None,
                Some(seq),
                6,
                PacketKind::Data,
                64,
                (None, None),
            ));
        }
        // No implicit reset/wrap guess: a nonzero decrease remains below-highest.
        assert_eq!(&p.snapshot()[at..at + 2], &[3, 2]);
    }
    #[test]
    fn basic_app_totals_separate_direction_include_acks_and_classes_exclude_them() {
        let mut p = Probe::new(8, 16);
        p.run(observed(
            1,
            2,
            100,
            Some(101),
            Some(1),
            6,
            PacketKind::Data,
            64,
            (None, None),
        ));
        p.run(observed(
            2,
            1,
            101,
            Some(100),
            Some(1),
            6,
            PacketKind::Ack,
            64,
            (None, None),
        ));
        p.run(observed(
            1,
            2,
            100,
            None,
            Some(2),
            17,
            PacketKind::Data,
            64,
            (None, None),
        ));
        let s = p.snapshot();
        let b = p.layout.basic();
        assert_eq!(&s[b..b + 8], &[2, 246, 1, 123, 1, 123, 1, 123]);
        let c = p.layout.classes();
        assert_eq!(&s[c..c + 4], &[1, 1, 0, 0]);
        assert_eq!(p.records().len(), 3);
        let mut l = Learner::default();
        p.poll(&mut l, 100);
        assert_eq!(
            l.source_ports[&1].iter().copied().collect::<Vec<_>>(),
            [100]
        );
        assert_eq!(
            l.source_ports[&2].iter().copied().collect::<Vec<_>>(),
            [101]
        );
    }
    #[test]
    fn nonzero_transport_counts_once_per_direction_and_missing_egress_never_is_port_zero() {
        let mut p = Probe::new(8, 16);
        let at = p.layout.interfaces();
        for (ports, egress) in [
            ((None, None), Some(0)),
            ((Some(1), None), Some(0)),
            ((None, Some(2)), Some(0)),
            ((Some(1), Some(2)), Some(0)),
            ((Some(3), Some(4)), None),
        ] {
            p.run(observed(
                1,
                2,
                0,
                egress,
                Some(1),
                6,
                PacketKind::Data,
                63,
                ports,
            ));
        }
        assert_eq!(&p.snapshot()[at..at + 4], &[4, 3, 0, 0]);
        p.run(observed(
            1,
            2,
            100,
            Some(1),
            Some(1),
            6,
            PacketKind::Ack,
            63,
            (Some(1), Some(2)),
        ));
        assert_eq!(p.snapshot()[at + 4 * 4], 1);
        assert_eq!(p.snapshot()[at + 4 + 1], 1);
        assert_eq!(p.snapshot()[p.layout.basic()], 1); // physical port0 never aliases app100
    }
    #[test]
    fn ttl_thresholds_account_for_harness_decrement_and_exclude_internal_packets() {
        let mut p = Probe::new(8, 16);
        let at = p.layout.interfaces();
        for port in [0, 1, 100, 115] {
            // These are VM-visible values for arrival TTLs 64,65,66,67,255.
            for ttl in [63, 64, 65, 66, 254] {
                p.run(observed(
                    1,
                    2,
                    port,
                    None,
                    Some(1),
                    6,
                    PacketKind::Ack,
                    ttl,
                    (None, None),
                ));
            }
        }
        for index in [0, 1, 4, 19] {
            assert_eq!(
                &p.snapshot()[at + 4 * index + 2..at + 4 * index + 4],
                &[4, 2]
            );
        }
        let before = p.snapshot();
        assert_eq!(
            p.run(observed(
                1,
                2,
                100,
                Some(0),
                Some(1),
                93,
                PacketKind::Data,
                255,
                (Some(1), Some(2))
            )),
            vm::StageDecision::Punt(competitive_net_sim::PuntReason::Custom(2))
        );
        assert_eq!(
            p.run(observed(
                1,
                2,
                100,
                Some(0),
                Some(1),
                6,
                PacketKind::Keepalive,
                255,
                (Some(1), Some(2))
            )),
            vm::StageDecision::Punt(competitive_net_sim::PuntReason::Custom(1))
        );
        assert_eq!(before, p.snapshot());
        p.apply(&generation_actions(65535));
        p.run(observed(
            1,
            2,
            0,
            None,
            Some(1),
            17,
            PacketKind::Data,
            67,
            (None, None),
        ));
        assert_eq!(&p.snapshot()[at + 2..at + 4], &[5, 3]);
    }
    #[test]
    fn selected_camera_counts_source_emission_and_remote_host_offers_by_source_ip() {
        let mut source = Probe::new(8, 16);
        let mut receiver = Probe::new(8, 16);
        source.packet(
            Pair {
                src: 1,
                dst: 2,
                class: 1,
            },
            100,
            123,
        );
        source.apply(&camera_actions(1, 7));
        receiver.apply(&camera_actions(1, 7));
        source.run(observed(
            1,
            2,
            100,
            Some(0),
            Some(1),
            6,
            PacketKind::Data,
            64,
            (None, None),
        ));
        receiver.run(observed(
            1,
            2,
            0,
            Some(100),
            Some(1),
            6,
            PacketKind::Data,
            63,
            (None, None),
        ));
        receiver.run(observed(
            3,
            2,
            0,
            Some(100),
            Some(1),
            6,
            PacketKind::Data,
            63,
            (None, None),
        ));
        receiver.run(observed(
            1,
            2,
            0,
            None,
            Some(1),
            6,
            PacketKind::Data,
            63,
            (None, None),
        ));
        let at = source.layout.cameras() + 14;
        assert_eq!(&source.snapshot()[at..at + 2], &[1, 0]);
        assert_eq!(&receiver.snapshot()[at..at + 2], &[0, 1]);
        // Reverse-direction ACK is a different source; neither side is ACK deficit.
        receiver.run(observed(
            2,
            1,
            100,
            Some(0),
            Some(1),
            6,
            PacketKind::Ack,
            63,
            (None, None),
        ));
        assert_eq!(&receiver.snapshot()[at..at + 2], &[0, 1]);
        for kind in [
            PacketKind::Ack,
            PacketKind::TraceProbe,
            PacketKind::SimpleBgp,
        ] {
            source.run(observed(
                1,
                2,
                100,
                Some(0),
                Some(2),
                6,
                kind,
                64,
                (None, None),
            ));
            receiver.run(observed(
                1,
                2,
                0,
                Some(100),
                Some(2),
                6,
                kind,
                64,
                (None, None),
            ));
        }
        assert_eq!(&source.snapshot()[at..at + 2], &[1, 0]);
        assert_eq!(&receiver.snapshot()[at..at + 2], &[0, 1]);
    }
    #[test]
    fn precompiled_program_is_exact_and_setup_fits_the_host_call() {
        let setup = Pipeline::new(DEFAULT_BUCKETS, HOST_LIMIT).setup.into_wire();
        let bytes = postcard::to_allocvec(&setup.program).unwrap();
        assert_eq!(
            bytes,
            include_bytes!(concat!(env!("OUT_DIR"), "/run3-program.bin"))
        );
        let size = postcard::to_allocvec(&setup).unwrap().len();
        println!("run3 setup output {size} B");
        assert!(size <= 4096);
    }

    #[test]
    fn inherited_packet_metadata_cannot_create_camera_or_sequence_observations() {
        let mut p = Probe::new(8, 16);
        let mut packet = observed(
            1,
            2,
            100,
            Some(101),
            None,
            6,
            PacketKind::Ack,
            64,
            (None, None),
        );
        for (key, value) in [
            (85, 8),
            (92, 1),
            (93, 1),
            (96, 1),
            (97, u64::MAX),
            (98, 1),
            (99, u64::MAX),
        ] {
            packet.metadata.insert(MetaKey::new(key), value);
        }
        p.run(packet);
        assert!(
            p.snapshot()[p.layout.repeats()..p.layout.interfaces()]
                .iter()
                .all(|v| *v == 0)
        );
        assert!(
            p.snapshot()[p.layout.cameras()..p.layout.acks()]
                .iter()
                .all(|v| *v == 0)
        );
        assert_eq!(p.snapshot()[p.layout.acks()], 1);
        assert_eq!(p.snapshot()[p.layout.acks() + 3], 1);
        assert_eq!(p.snapshot()[p.layout.sync() + 4 + SYNC_ACK], 1);
        assert_eq!(p.snapshot()[p.layout.sync()..].iter().sum::<u64>(), 1);
    }
    #[test]
    fn source_protocol_histories_count_data_only_while_basic_totals_include_controls() {
        let mut p = Probe::new(8, 16);
        for kind in [
            PacketKind::Data,
            PacketKind::Ack,
            PacketKind::SimpleBgp,
            PacketKind::TraceProbe,
            PacketKind::TraceReply,
        ] {
            for proto in [6, 17] {
                p.run(observed(
                    1,
                    2,
                    100,
                    None,
                    Some(1),
                    proto,
                    kind,
                    64,
                    (None, None),
                ));
            }
        }
        let v = p.snapshot();
        assert_eq!(&v[p.layout.classes()..p.layout.classes() + 2], &[1, 1]);
        assert_eq!(v[p.layout.basic()], 10); // basic input observations deliberately include ACK/control kinds
        assert_eq!(&v[p.layout.repeats()..p.layout.repeats() + 2], &[1, 0]);
    }
    #[test]
    fn exhausted_pair_inventory_still_installs_and_counts_new_destination_identities() {
        let mut p = Probe::new(8, 16);
        let mut l = Learner::default();
        for n in 0..PAIR_LIMIT {
            p.packet(
                Pair {
                    src: 1 + (n / 23) as u32,
                    dst: 1 + (n % 23) as u32,
                    class: 2,
                },
                100,
                64,
            );
            p.poll(&mut l, n as u64 + 1);
        }
        assert_eq!(l.pairs.len(), PAIR_LIMIT);
        assert_eq!(l.ips.len(), 23);
        let unknown = p.unknown();
        let next = Pair {
            src: 1,
            dst: 0xfedcba98,
            class: 1,
        };
        p.packet(next, 100, 80);
        p.poll(&mut l, 1000);
        p.packet(next, 100, 80);
        assert_eq!(l.pairs.len(), PAIR_LIMIT);
        assert!(l.ips.contains_key(&next.dst));
        assert_eq!(p.destination(&l, next.dst), (1, 80));
        assert_eq!(p.unknown(), (unknown.0 + 1, unknown.1 + 80));
        assert_eq!(l.capacity_rejections, 1);
        let values = p.snapshot();
        let tracked = values[p.layout.ips()..p.layout.unknown_destination()]
            .chunks_exact(2)
            .fold((0, 0), |(p, b), v| (p + v[0], b + v[1]));
        assert_eq!(
            (
                values[p.layout.untracked()],
                values[p.layout.untracked() + 1]
            ),
            (tracked.0 + p.unknown().0, tracked.1 + p.unknown().1)
        );
    }

    #[test]
    fn last_ip_slot_prioritizes_destination_over_unknown_source_and_conserves_unknown_volume() {
        let mut p = Probe::new(8, 16);
        let mut l = Learner::default();
        for ip in 1..IP_LIMIT as u32 {
            p.packet(
                Pair {
                    src: ip,
                    dst: ip,
                    class: 1,
                },
                100,
                64,
            );
            p.poll(&mut l, u64::from(ip));
        }
        assert_eq!(l.ips.len(), IP_LIMIT - 1);
        let next = Pair {
            src: 0x80000001,
            dst: 0xf0000002,
            class: 2,
        };
        let unknown = p.unknown();
        p.packet(next, 100, 100);
        p.poll(&mut l, 1000);
        p.packet(next, 100, 100);
        assert_eq!(l.ips.len(), IP_LIMIT);
        assert!(l.ips.contains_key(&next.dst));
        assert!(!l.ips.contains_key(&next.src));
        assert!(!l.source_ports.contains_key(&next.src));
        assert!(!l.pairs.contains_key(&next));
        assert_eq!(p.destination(&l, next.dst), (1, 100));
        assert_eq!(p.unknown(), (unknown.0 + 1, unknown.1 + 100));
        let overflow = Pair {
            src: 1,
            dst: 0xf0000003,
            class: 2,
        };
        p.packet(overflow, 100, 55);
        p.poll(&mut l, 1001);
        p.packet(overflow, 100, 55);
        assert_eq!(p.unknown(), (unknown.0 + 3, unknown.1 + 210));
        assert_eq!(l.ips.len(), 350);
        assert_eq!(l.capacity_rejections, 3);
        let values = p.snapshot();
        let tracked = values[p.layout.ips()..p.layout.unknown_destination()]
            .chunks_exact(2)
            .fold((0, 0), |(p, b), v| (p + v[0], b + v[1]));
        assert_eq!(
            (
                values[p.layout.untracked()],
                values[p.layout.untracked() + 1]
            ),
            (tracked.0 + p.unknown().0, tracked.1 + p.unknown().1)
        );
    }
}
