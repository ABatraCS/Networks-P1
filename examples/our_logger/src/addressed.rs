//! Local-endpoint traffic: full addresses on the network, dictionary IDs on disk.
//! Unknown endpoints use a bounded, three-way exact-key table. A collision is
//! explicitly represented by prefix 255 (unresolved), never by a guessed subnet.
use super::*;

const RAW: u8 = 30;
const MAP: u8 = 31;
const LOCAL: u8 = 32;
const STATE: u32 = 3;
const SRC: u32 = 40;
const DST: u32 = 41;
const SC: u32 = 42;
const DC: u32 = 43;
const CLASS: u32 = 44;
const KI: u32 = 45;
const KO: u32 = 46;
const II: u32 = 47;
const IO: u32 = 48;
const RAW_IN: u32 = 49;
const RAW_OUT: u32 = 50;
const SKIP_SRC: u32 = 51;
const SKIP_DST: u32 = 52;
const BUCKET_WAYS: u32 = 3;
const BUCKET_STRIDE: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressCell {
    pub addr: u32,
    pub prefix: u8,
    pub class: u8,
    pub pkts: u16,
    pub bytes: u32,
}

pub fn unknown_slots(blocks: u32) -> u32 {
    if blocks <= 40 {
        128
    } else if blocks <= 56 {
        32
    } else {
        16
    }
}
fn key_offset(me: &OurLogger) -> u32 {
    me.byte_slots() + if bursts::ENABLED { me.blocks } else { 0 }
}
fn link_slots() -> u32 {
    if bursts::ENABLED {
        bursts::LINK_COUNTERS
    } else {
        LINK_SLOTS
    }
}

pub fn encode(record: &Record) -> Vec<u8> {
    let mut b = Vec::new();
    match record {
        Record::AddressMap { first, ranges } => {
            b.extend_from_slice(&[MAP, *first, ranges.len() as u8]);
            for (addr, prefix) in ranges {
                b.extend_from_slice(&addr.to_le_bytes());
                b.push(*prefix);
            }
        }
        Record::AddressTraffic { switch, sec, cells } => {
            b.extend_from_slice(&[RAW, *switch]);
            b.extend_from_slice(&sec.to_le_bytes());
            b.push(cells.len() as u8);
            for c in cells {
                b.extend_from_slice(&c.addr.to_le_bytes());
                b.extend_from_slice(&[c.prefix, c.class]);
                b.extend_from_slice(&c.pkts.to_le_bytes());
                b.extend_from_slice(&c.bytes.min(U24_MAX).to_le_bytes()[..3]);
            }
        }
        Record::LocalTraffic { switch, sec, cells } => {
            b.extend_from_slice(&[LOCAL, *switch]);
            b.extend_from_slice(&sec.to_le_bytes());
            b.push(cells.len() as u8);
            for c in cells {
                b.extend_from_slice(&[c.cust, c.class]);
                b.extend_from_slice(&c.pkts.to_le_bytes());
                b.extend_from_slice(&c.bytes.min(U24_MAX).to_le_bytes()[..3]);
            }
        }
        _ => unreachable!(),
    }
    b
}

pub(super) fn decode(tag: u8, r: &mut Reader<'_>) -> Option<Record> {
    if tag == MAP {
        let first = r.u8()?;
        let n = r.u8()?;
        let ranges = (0..n)
            .map(|_| {
                let a = r.u32()?;
                let p = r.u8()?;
                (p <= 32).then_some((a, p))
            })
            .collect::<Option<Vec<_>>>()?;
        if first == 0 || first as usize + ranges.len() > 256 {
            return None;
        }
        return Some(Record::AddressMap { first, ranges });
    }
    let switch = r.u8()?;
    let sec = r.u16()?;
    let n = r.u8()?;
    if tag == RAW {
        let cells = (0..n)
            .map(|_| {
                let addr = r.u32()?;
                let prefix = r.u8()?;
                if prefix > 32 && prefix != 255 {
                    return None;
                }
                Some(AddressCell {
                    addr,
                    prefix,
                    class: r.u8()?,
                    pkts: r.u16()?,
                    bytes: r.u24()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Record::AddressTraffic { switch, sec, cells })
    } else {
        let cells = (0..n)
            .map(|_| {
                Some(Cell {
                    cust: r.u8()?,
                    class: r.u8()?,
                    pkts: r.u16()?,
                    bytes: r.u24()?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Record::LocalTraffic { switch, sec, cells })
    }
}

pub(super) fn cell(
    me: &OurLogger,
    slot: u32,
    pkts: u64,
    bytes: u64,
    counters: &[u64],
) -> AddressCell {
    let known = 3 * me.unnumbered();
    let (addr, prefix, class) = if slot < known {
        let copy = slot / me.unnumbered();
        let within = slot % me.unnumbered();
        let (a, p) = me
            .customers
            .get((within / 4).wrapping_sub(1) as usize)
            .copied()
            .unwrap_or((0, 255));
        (
            a,
            p,
            (within % 4) as u8
                | match copy {
                    1 => UNNUMBERED_BIT,
                    2 => EGRESS_BIT,
                    _ => 0,
                },
        )
    } else {
        let key = counters
            .get((key_offset(me) + slot - known) as usize)
            .copied()
            .unwrap_or(0);
        if key == 0 {
            (0, 255, 0)
        } else {
            let value = key - 1;
            let cls = (value & 15) as u8;
            (
                (value >> 4) as u32,
                32,
                (cls & 3)
                    | if cls >= 8 {
                        EGRESS_BIT
                    } else if cls >= 4 {
                        UNNUMBERED_BIT
                    } else {
                        0
                    },
            )
        }
    };
    AddressCell {
        addr,
        prefix,
        class,
        pkts: pkts.min(u16::MAX as u64) as u16,
        bytes: bytes.min(U24_MAX as u64) as u32,
    }
}

/// Commit a dictionary extension and the referencing traffic together. A cap
/// rejection must not create an ID whose mapping never reached the log.
pub(super) fn write(
    me: &mut OurLogger,
    switch: u8,
    sec: u16,
    cells: &[AddressCell],
    out: &mut Vec<Action>,
) {
    let mut dictionary = me.address_dictionary.clone();
    let mut compact = Vec::new();
    for c in cells {
        let id = if c.prefix == 255 {
            0
        } else {
            let key = (c.addr, c.prefix);
            let index = match dictionary.iter().position(|x| *x == key) {
                Some(i) => i,
                None => {
                    dictionary.push(key);
                    dictionary.len() - 1
                }
            };
            if index >= 255 {
                // Retain full identities if the byte-ID dictionary is exhausted.
                me.write(
                    &Record::AddressTraffic {
                        switch,
                        sec,
                        cells: cells.to_vec(),
                    },
                    out,
                );
                return;
            }
            (index + 1) as u8
        };
        compact.push(Cell {
            cust: id,
            class: c.class,
            pkts: c.pkts,
            bytes: c.bytes,
        });
    }
    let mut encoded = Vec::new();
    if dictionary.len() > me.address_dictionary.len() {
        encoded.extend(encode(&Record::AddressMap {
            first: (me.address_dictionary.len() + 1) as u8,
            ranges: dictionary[me.address_dictionary.len()..].to_vec(),
        }));
    }
    encoded.extend(encode(&Record::LocalTraffic {
        switch,
        sec,
        cells: compact,
    }));
    let reserve = if bursts::ENABLED && !me.burst_collector.finished {
        bursts::LOG_BUDGET
    } else {
        0
    };
    if me.logged + encoded.len() + reserve <= LOG_LIMIT_BYTES {
        me.logged += encoded.len();
        me.address_dictionary = dictionary;
        out.push(actions::log_write(encoded));
    }
}

/// Preserve the old global customer IDs for routes/sizes while extending their
/// map for local traffic. Never infer a /24 for an absent customer.
pub fn normalize(records: Vec<Record>) -> Result<Vec<Record>, String> {
    if !records.iter().any(|r| {
        matches!(
            r,
            Record::AddressTraffic { .. } | Record::LocalTraffic { .. } | Record::AddressMap { .. }
        )
    }) {
        return Ok(records);
    }
    let mut ranges = records
        .iter()
        .find_map(|r| {
            if let Record::Customers(c) = r {
                Some(c.clone())
            } else {
                None
            }
        })
        .unwrap_or_default();
    for r in &records {
        if let Record::AddressMap {
            first,
            ranges: extra,
        } = r
        {
            let start = *first as usize - 1;
            if start > ranges.len() {
                return Err("missing endpoint dictionary entries".into());
            }
            for (i, value) in extra.iter().enumerate() {
                if start + i < ranges.len() {
                    if ranges[start + i] != *value {
                        return Err("conflicting endpoint dictionary entries".into());
                    }
                } else {
                    ranges.push(*value);
                }
            }
        }
    }
    // Raw records can appear as a safe dictionary-overflow fallback or in a
    // captured network report. Normalize those without changing existing IDs.
    for r in &records {
        if let Record::AddressTraffic { cells, .. } = r {
            for c in cells {
                if c.prefix <= 32 && !ranges.contains(&(c.addr, c.prefix)) {
                    ranges.push((c.addr, c.prefix));
                }
            }
        }
    }
    if ranges.len() > 255 {
        return Err(format!(
            "{} endpoint ranges exceed the printer's 255-ID limit; full addresses remain in raw records",
            ranges.len()
        ));
    }
    let mut out = Vec::new();
    for r in records {
        match r {
            Record::AddressMap { .. } => {}
            Record::Customers(_) => out.push(Record::Customers(ranges.clone())),
            Record::LocalTraffic { switch, sec, cells } => {
                if cells.iter().any(|c| c.cust as usize > ranges.len()) {
                    return Err("traffic references a missing endpoint dictionary entry".into());
                }
                out.push(Record::CustomerDelta { switch, sec, cells });
            }
            Record::AddressTraffic { switch, sec, cells } => out.push(Record::CustomerDelta {
                switch,
                sec,
                cells: cells
                    .iter()
                    .map(|c| Cell {
                        cust: if c.prefix == 255 {
                            0
                        } else {
                            (ranges
                                .iter()
                                .position(|p| *p == (c.addr, c.prefix))
                                .unwrap()
                                + 1) as u8
                        },
                        class: c.class,
                        pkts: c.pkts,
                        bytes: c.bytes,
                    })
                    .collect(),
            }),
            other => out.push(other),
        }
    }
    if !out.iter().any(|r| matches!(r, Record::Customers(_))) {
        out.insert(0, Record::Customers(ranges));
    }
    Ok(out)
}

pub(super) fn configure(
    me: &OurLogger,
    setup: &mut ProgramSetup,
    program: &mut wire::TinyProgramW,
) {
    setup.declare_register_array(STATE, unknown_slots(me.blocks));
    let parse = |body: &str| {
        text::parse_tiny_program(&low_ttl::stage(body))
            .unwrap()
            .stages
            .remove(0)
    };
    // Identify stages by their memory resource rather than their position.
    let table_stage = program
        .stages
        .iter()
        .position(|s| {
            s.instrs
                .iter()
                .any(|i| matches!(i,wire::InstrW::TableLookup{table_id,..} if table_id.0==T_CUST))
        })
        .unwrap();
    // Protocol class and size sampling preparation fit into the epoch stage.

    let body = format!(
        "load r0, ip_proto\n const r1, 6\n eq r2, r0, r1\n const r1, 17\n eq r3, r0, r1\n add r3, r3, r3\n add r2, r2, r3\n load r0, kind\n const r1, 4\n eq r3, r0, r1\n bif r3 -> @ack\n const r1, 1\n bif r1 -> @class\n ack:\n const r2, 3\n class:\n storem m{CLASS}, r2\n load r0, size\n const r1, 65535\n lt r2, r1, r0\n bif r2 -> @overflow\n const r2, 1\n bif r2 -> @size\n overflow:\n const r0, 65535\n size:\n storem m{}, r0\n load r0, kind\n storem m{}, r0\n noop",
        size_quintiles::SIZE_META,
        size_quintiles::SKIP_META
    );
    let prepare = format!(
        "loadm r0, m{CLASS}\nload r1, seq\nconst r2, 0\neq r1, r1, r2\nadd r1, r1, r1\nadd r1, r1, r1\nadd r1, r1, r0\nstorem m{SC}, r1\nconst r1, 8\nadd r0, r0, r1\nstorem m{DC}, r0\nnoop"
    );
    let preparation = parse(&format!("{body}\n{prepare}"));
    if size_quintiles::ENABLED {
        append(&mut program.stages[0], preparation);
    } else {
        let i = program
            .stages
            .iter()
            .position(|s| {
                s.instrs.iter().any(|i| {
                    matches!(
                        i,
                        wire::InstrW::Punt {
                            reason: wire::PuntReasonW::Custom(1)
                        }
                    )
                })
            })
            .unwrap();
        let mut punt = program.stages.remove(i);
        append(&mut punt, preparation);
        program.stages.insert(0, punt);
    }
    let table_stage = table_stage + if size_quintiles::ENABLED { 0 } else { 1 };
    let body = format!(
        "
        const r0, 0
        const r1, 1
        load r2, ingress_port
        const r3, 99
        lt r4, r3, r2
        storem m{M_EDGE}, r4
        load r3, harness_egress
        const r5, 100
        lt r6, r5, r3
        add r2, r2, r1
        eq r7, r2, r3
        xor r7, r7, r1
        and r6, r6, r7
        storem m{M_OUT}, r6
        load r2, kind
        const r3, 4
        eq r2, r2, r3
        storem m{M_ACK}, r2
        storem m{M_CUSTOMER}, r0
        load r3, ip_src
        table t{T_CUST}, r3 -> m{M_HIT}
        loadm r3, m{M_CUSTOMER}
        storem m{SRC}, r3
        eq r8, r4, r0
        or r8, r8, r3
        storem m{SKIP_SRC}, r8
        storem m26, r3
        storem m{M_CUSTOMER}, r0
        load r5, ip_dst
        table t{T_CUST}, r5 -> m{M_HIT}
        loadm r5, m{M_CUSTOMER}
        storem m{DST}, r5
        eq r8, r6, r0
        or r8, r8, r5
        storem m{SKIP_DST}, r8
        storem m{M_CUSTOMER}, r3
        bif r2 -> @ackbase
        bif r1 -> @base
        ackbase:
        add r3, r5, r0
        base:
        add r3, r3, r3
        add r3, r3, r3
        storem m{M_BASE}, r3
        load r0, ip_src
        add r0, r0, r0
        add r0, r0, r0
        add r0, r0, r0
        add r0, r0, r0
        loadm r1, m{SC}
        add r0, r0, r1
        const r1, 1
        add r0, r0, r1
        storem m{RAW_IN}, r0
        load r0, ip_dst
        add r0, r0, r0
        add r0, r0, r0
        add r0, r0, r0
        add r0, r0, r0
        loadm r1, m{DC}
        add r0, r0, r1
        const r1, 1
        add r0, r0, r1
        storem m{RAW_OUT}, r0
        noop
    "
    );
    program.stages[table_stage] = parse(&body);
    program
        .stages
        .insert(table_stage + 1, lookup_stage(me.blocks, BUCKET_WAYS));
    // Replace packet counters; retain the true-source burst counters.
    let pi = program
        .stages
        .iter()
        .position(|s| {
            s.instrs
                .iter()
                .any(|i| matches!(i,wire::InstrW::CounterAdd{counter,..} if counter.0==C_PKTS))
        })
        .unwrap();
    let mut body = String::from("const r0, 0\nconst r1, 1\n");
    for (name, id, edge, idx, offset) in [
        ("in", SRC, M_EDGE, M_IDX, 0),
        ("out", DST, M_OUT, M_OIDX, 2 * me.unnumbered()),
    ] {
        body += &format!(
            "loadm r2, m{edge}\neq r2, r2, r0\nbif r2 -> @{name}_end\nloadm r3, m{id}\nconst r4, {}\nlt r5, r3, r4\nbif r5 -> @{name}_known\nsub r3, r3, r4\nconst r4, {}\nadd r3, r3, r4\nbif r1 -> @{name}_count\n{name}_known:\nadd r3, r3, r3\nadd r3, r3, r3\nloadm r4, m{CLASS}\nadd r3, r3, r4\n",
            me.blocks,
            3 * me.unnumbered()
        );
        if name == "in" {
            body += &format!(
                "loadm r4, m{SC}\nconst r5, 4\nlt r4, r4, r5\nbif r4 -> @in_count\nconst r4, {}\nadd r3, r3, r4\n",
                me.unnumbered()
            );
        } else {
            body += &format!("const r4, {offset}\nadd r3, r3, r4\n");
        }
        body +=
            &format!("{name}_count:\nstorem m{idx}, r3\ncounter c{C_PKTS}[r3], r1\n{name}_end:\n");
    }
    if bursts::ENABLED {
        body += &burst_counter(me, C_PKTS, me.slots());
    }
    body += "noop";
    program.stages[pi] = parse(&body);
    // Export a newly allocated exact key through the existing byte counter.
    let bi = program
        .stages
        .iter()
        .position(|s| {
            s.instrs
                .iter()
                .any(|i| matches!(i,wire::InstrW::CounterAdd{counter,..} if counter.0==C_BYTES))
        })
        .unwrap();
    let extra = parse(&format!(
        "const r0, {}\nloadm r1, m{II}\nadd r1, r1, r0\nloadm r2, m{KI}\ncounter c{C_BYTES}[r1], r2\nloadm r1, m{IO}\nadd r1, r1, r0\nloadm r2, m{KO}\ncounter c{C_BYTES}[r1], r2\nnoop",
        key_offset(me)
    ));
    append(&mut program.stages[bi], extra);
    // Merge LINK and ROUTE resources to make room for the identity stage.
    if cfg!(feature = "links") {
        let li = program
            .stages
            .iter()
            .position(|s| {
                s.instrs
                    .iter()
                    .any(|i| matches!(i,wire::InstrW::CounterAdd{counter,..} if counter.0==C_LINK))
            })
            .unwrap();
        let ri = program
            .stages
            .iter()
            .position(|s| {
                s.instrs
                    .iter()
                    .any(|i| matches!(i,wire::InstrW::CounterAdd{counter,..} if counter.0==C_ROUTE))
            })
            .unwrap();
        let mut route = program.stages.remove(ri);
        offset_route(&mut route, link_slots());
        for instr in &mut program.stages[li].instrs {
            if let wire::InstrW::CounterAdd { counter, .. } = instr {
                counter.0 = C_ROUTE;
            }
        }
        append(&mut program.stages[li], route);
        // ProgramSetup's declarations are adjusted by the caller below.
        let _ = setup;
    }
}

/// Three probes per endpoint fit in 63 instructions. Four would need 75.
/// Four-slot alignment avoids a multiply in the TinyVM; the fourth slot is
/// never addressed and its exported key remains zero.
fn lookup_stage(blocks: u32, ways: u32) -> wire::StageProgramW {
    let mut body = format!(
        "const r0, 0\nconst r1, 1\nconst r2, {}\nconst r12, {blocks}\n",
        (unknown_slots(blocks) - 1) & !(BUCKET_STRIDE - 1)
    );
    for (name, cid, skip, port, km, im, raw) in [
        ("src", SRC, SKIP_SRC, "ingress_port", KI, II, RAW_IN),
        ("dst", DST, SKIP_DST, "harness_egress", KO, IO, RAW_OUT),
    ] {
        body += &format!(
            "loadm r4, m{skip}\nbif r4 -> @{name}_end\nloadm r7, m{raw}\nload r8, {port}\nadd r8, r7, r8\nand r8, r8, r2\n"
        );
        for probe in 0..ways {
            if probe > 0 {
                body += "add r8, r8, r1\n";
            }
            body += &format!(
                "rread a{STATE}[r8] -> r9\neq r10, r9, r7\nbif r10 -> @{name}_found\neq r10, r9, r0\nbif r10 -> @{name}_empty\n"
            );
        }
        body += &format!(
            "bif r1 -> @{name}_end\n{name}_empty:\nrwrite a{STATE}[r8], r7\nstorem m{km}, r7\n{name}_found:\nstorem m{im}, r8\nadd r4, r12, r8\nstorem m{cid}, r4\n{name}_end:\n"
        );
    }
    body += "noop";
    text::parse_tiny_program(&low_ttl::stage(&body))
        .unwrap()
        .stages
        .remove(0)
}

pub(super) fn usable_unknown_slot(slot: u32) -> bool {
    slot % BUCKET_STRIDE < BUCKET_WAYS
}

fn burst_counter(_me: &OurLogger, counter: u32, offset: u32) -> String {
    format!(
        "loadm r20, m{M_EDGE}\neq r20, r20, r0\nbif r20 -> @burst_end\nload r20, harness_egress\nload r21, ingress_port\nadd r21, r21, r1\neq r20, r20, r21\nbif r20 -> @burst_end\nloadm r20, m26\nconst r21, {offset}\nadd r20, r20, r21\ncounter c{counter}[r20], r1\nburst_end:\n"
    )
}

fn append(a: &mut wire::StageProgramW, b: wire::StageProgramW) {
    let offset = a.instrs.len() as u32; // retain the first noop: old targets remain valid
    a.instrs.extend(b.instrs.into_iter().map(|mut i| {
        if let wire::InstrW::BranchIf { target, .. } = &mut i {
            *target += offset;
        }
        i
    }));
    a.max_alu_ops += b.max_alu_ops;
    a.max_memory_accesses += b.max_memory_accesses;
}
fn offset_route(stage: &mut wire::StageProgramW, offset: u32) {
    let old = std::mem::take(&mut stage.instrs);
    let mut starts = Vec::new();
    for i in &old {
        starts.push(stage.instrs.len() as u32);
        if let wire::InstrW::CounterAdd { counter, index, .. } = i {
            if counter.0 == C_ROUTE {
                stage.instrs.push(wire::InstrW::Const {
                    dst: wire::RegW(31),
                    value: offset as u64,
                });
                stage.instrs.push(wire::InstrW::Add {
                    dst: *index,
                    a: *index,
                    b: wire::RegW(31),
                });
            }
        }
        stage.instrs.push(i.clone());
    }
    for i in &mut stage.instrs {
        if let wire::InstrW::BranchIf { target, .. } = i {
            *target = starts[*target as usize];
        }
    }
    stage.max_alu_ops += 2;
}

pub(super) fn unpack_counters(_me: &OurLogger, mut ev: TimerEvent) -> TimerEvent {
    if cfg!(feature = "links") && !ev.counters.iter().any(|c| c.id.0 == C_LINK) {
        if let Some(c) = ev.counters.iter_mut().find(|c| c.id.0 == C_ROUTE) {
            let n = link_slots() as usize;
            if c.values.len() >= n {
                let links = c.values[..n].to_vec();
                c.values.drain(..n);
                ev.counters.push(CounterSnapshot {
                    id: wire::CounterArrayIdW(C_LINK),
                    values: links,
                });
            }
        }
    }
    ev
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_way_lookup_fills_one_stage_and_four_ways_exceed_it() {
        assert_eq!(lookup_stage(33, 3).instrs.len(), 63);
        assert_eq!(lookup_stage(33, 4).instrs.len(), 75);
    }

    #[test]
    fn full_address_wire_and_dictionary_round_trip() {
        let cells = vec![AddressCell {
            addr: 0xfedcba98,
            prefix: 32,
            class: EGRESS_BIT | 2,
            pkts: 123,
            bytes: 0xabcdef,
        }];
        let raw = Record::AddressTraffic {
            switch: 3,
            sec: 27,
            cells: cells.clone(),
        };
        assert_eq!(raw.encode().len(), 16);
        assert_eq!(Record::decode(&raw.encode()), vec![raw]);
        let (mut logger, _) = OurLogger::new(7, vec![], &[]);
        let mut out = vec![];
        write(&mut logger, 3, 27, &cells, &mut out);
        let encoded = out
            .iter()
            .flat_map(|a| match a {
                Action::LogWrite { bytes } => bytes.clone(),
                _ => vec![],
            })
            .collect::<Vec<_>>();
        let records = Record::decode(&encoded);
        assert!(
            matches!(&records[0],Record::AddressMap {first:1,ranges} if ranges==&vec![(0xfedcba98,32)])
        );
        let normal = normalize(records).unwrap();
        assert!(
            matches!(&normal[1],Record::CustomerDelta{cells,..} if cells[0].cust==1 && cells[0].bytes==0xabcdef)
        );
        let before = logger.address_dictionary.clone();
        logger.logged = LOG_LIMIT_BYTES - 1;
        let mut other = cells.clone();
        other[0].addr = 1;
        let mut rejected = vec![];
        write(&mut logger, 3, 28, &other, &mut rejected);
        assert!(rejected.is_empty());
        assert_eq!(logger.address_dictionary, before);
        assert!(
            normalize(vec![Record::LocalTraffic {
                switch: 1,
                sec: 0,
                cells: vec![Cell {
                    cust: 2,
                    class: 1,
                    pkts: 1,
                    bytes: 1
                }]
            }])
            .is_err()
        );
    }

    #[test]
    #[cfg(not(feature = "run3"))]
    fn actual_packets_keep_local_source_destination_and_unknown_full_ips() {
        if !DELTA_CUSTOMERS {
            return;
        }
        use competitive_net_sim::{tinyvm as vm, *};
        let contract = vec![Customer {
            prefix_addr: 0x0a000000,
            prefix_len: 24,
            cca: wire::CcaW::Withheld,
            ask_bps: None,
        }];
        let (mut logger, setup) = OurLogger::new(3, vec![0, 100, 101, 102, 103], &contract);
        let setup = setup.into_wire();
        let mut state = TinyVmState::default();
        for t in &setup.tables {
            let mut table = MatchActionTable::new(
                TableId::new(t.id.0),
                match t.kind {
                    wire::MatchKindW::Exact => vm::MatchKind::Exact,
                    wire::MatchKindW::Lpm => vm::MatchKind::Lpm,
                },
                t.max_entries as usize,
            );
            for e in &t.initial_entries {
                let wire::TableActionW::SetMeta { key, value } = e.action else {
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
        for r in &setup.registers {
            state.registers.push(RegisterArray::new(
                RegisterArrayId::new(r.id.0),
                r.size as usize,
            ));
        }
        for c in &setup.counters {
            state.counters.push(CounterArray::new(
                CounterArrayId::new(c.id.0),
                c.size as usize,
            ));
        }
        let program = TinyProgram {
            stages: setup
                .program
                .stages
                .iter()
                .map(low_ttl::tests::decode_wire_stage)
                .collect(),
        };
        vm::validate(&program, &state, &vm::ValidatorLimits::default()).unwrap();
        let mut send = |src: u32,
                        dst: u32,
                        ingress: u16,
                        egress: u16,
                        kind: PacketKind,
                        proto: u8,
                        size: u64| {
            let mut p = Packet::new(PacketId::new(0), std::time::Duration::ZERO, size);
            p.write_field(PacketField::IpSrc, src as u64);
            p.write_field(PacketField::IpDst, dst as u64);
            p.kind = kind;
            p.ip_proto = proto;
            p.ip_ttl = 63;
            p.ingress_port = Some(PortId::new(ingress));
            p.harness_egress = Some(PortId::new(egress));
            for stage in &program.stages {
                if vm::run_stage(
                    stage,
                    &mut p,
                    &mut state,
                    &mut vm::PipelineResult::default(),
                ) != vm::StageDecision::Continue
                {
                    break;
                }
            }
        };

        send(0x0a000001, 0xc0000201, 100, 101, PacketKind::Data, 6, 1000);
        send(0xc0000201, 0x0a000001, 101, 100, PacketKind::Ack, 6, 40);
        send(0, 0xffffffff, 102, 101, PacketKind::Data, 17, 80);
        // Same endpoint on another local port must aggregate before compression.
        send(0xc0000201, 0x0a000001, 102, 100, PacketKind::Ack, 6, 40);
        // Four distinct keys with the same bucket exceed its three ways.
        for ip in [0xc0010001, 0xc0020001, 0xc0030001, 0xc0040001] {
            send(ip, 0x0a000001, 109, 100, PacketKind::Data, 17, 50);
        }
        let values = |id: u32| {
            state
                .counters
                .iter()
                .find(|c| c.id.raw() == id)
                .unwrap()
                .data
                .clone()
        };
        let pkts = values(C_PKTS);
        let bytes = values(C_BYTES);
        let cells: Vec<_> = (0..logger.slots())
            .filter(|i| pkts[*i as usize] > 0)
            .map(|i| cell(&logger, i, pkts[i as usize], bytes[i as usize], &bytes))
            .collect();
        let check = |addr, prefix, class, bytes| {
            assert!(
                cells.iter().any(|c| c.addr == addr
                    && c.prefix == prefix
                    && c.class == class
                    && c.pkts == 1
                    && c.bytes == bytes),
                "missing {addr:x}/{prefix} class {class}: {cells:?}"
            )
        };
        check(0x0a000000, 24, 1 | UNNUMBERED_BIT, 1000);
        check(0xc0000201, 32, 1 | EGRESS_BIT, 1000);
        let ack_packets: u16 = cells
            .iter()
            .filter(|c| c.addr == 0xc0000201 && c.class == 3 | UNNUMBERED_BIT)
            .map(|c| c.pkts)
            .sum();
        assert_eq!(ack_packets, 2);
        assert!(cells.iter().any(|c| c.addr == 0x0a000000
            && c.class == 3 | EGRESS_BIT
            && c.pkts == 2
            && c.bytes == 80));
        check(0, 32, 2 | UNNUMBERED_BIT, 80);
        check(0xffffffff, 32, 2 | EGRESS_BIT, 80);
        let unresolved = cells
            .iter()
            .filter(|c| c.prefix == 255 && c.class == 2 | UNNUMBERED_BIT)
            .map(|c| c.pkts as u32)
            .sum::<u32>();
        assert!(unresolved >= 1);
        let retained: Vec<_> = cells
            .iter()
            .filter(|c| [0xc0010001, 0xc0020001, 0xc0030001, 0xc0040001].contains(&c.addr))
            .collect();
        assert_eq!(retained.len(), BUCKET_WAYS as usize);
        assert!(retained.iter().all(|c| c.pkts == 1 && c.bytes == 50));
        assert_eq!(retained.len() as u32 + unresolved, 4);
        let counters = vec![
            CounterSnapshot {
                id: wire::CounterArrayIdW(C_PKTS),
                values: pkts,
            },
            CounterSnapshot {
                id: wire::CounterArrayIdW(C_BYTES),
                values: bytes,
            },
        ];
        let mut reports = vec![];
        logger.count_traffic(SECOND_NS, &counters, &mut reports);
        let matching: Vec<_> = reports
            .iter()
            .filter_map(|r| {
                if let Record::AddressTraffic { cells, .. } = r {
                    Some(cells)
                } else {
                    None
                }
            })
            .flatten()
            .filter(|c| c.addr == 0xc0000201 && c.class == 3 | UNNUMBERED_BIT)
            .collect();
        assert_eq!(matching.len(), 1);
        assert_eq!((matching[0].pkts, matching[0].bytes), (2, 80));
    }
}
