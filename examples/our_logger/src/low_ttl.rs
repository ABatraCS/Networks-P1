//! Bounded low-TTL observations. The controller publishes an epoch; the
//! dataplane resets its minimum and refills tokens lazily on the next packet.
use super::*;

pub const ENABLED: bool = cfg!(all(feature = "ttl", feature = "routes"));
pub(crate) const TABLE: u32 = 2;
const STATE: u32 = 2;
const EPOCH_META: u32 = 19;
pub const PUNT: u32 = 5;
pub const PUNT_NEW: u32 = 6;

pub fn epoch_entry(epoch: u64) -> TableEntry {
    TableEntry { id: wire::EntryIdW(epoch + 10), key: 0, prefix_len: 0, priority: epoch as i32,
        action: TableAction::SetMeta { key: wire::MetaKeyW(EPOCH_META), value: epoch } }
}
pub fn setup(setup: &mut ProgramSetup) {
    setup.declare_table(TABLE, MatchKind::Exact, 3);
    if size_quintiles::ENABLED { setup.add_entry(TABLE, size_epoch_entry(size_quintiles::epoch_base(0))); }
    setup.add_entry(TABLE, epoch_entry(1));
    setup.declare_register_array(STATE, 3);
}
pub fn size_epoch_entry(base: u64) -> TableEntry {
    TableEntry { id: wire::EntryIdW(base / 65536 + 1000), key: 1, prefix_len: 0, priority: base as i32,
        action: TableAction::SetMeta { key: wire::MetaKeyW(size_quintiles::WINDOW_META), value: base } }
}
// Install the higher-priority replacement before deleting the old entry.
// TinyVM install appends; it does not update an existing entry ID.
pub fn advance(epoch: u64, old_epoch: u64) -> Vec<Action> {
    let entry = epoch_entry(epoch);
    let old = epoch_entry(old_epoch).id.0;
    vec![actions::install_entry(TABLE, entry), actions::delete_entry(TABLE, old)]
}
pub fn advance_size(base: u64, old_base: u64) -> Vec<Action> {
    let entry = size_epoch_entry(base);
    let old = size_epoch_entry(old_base).id.0;
    vec![actions::install_entry(TABLE, entry), actions::delete_entry(TABLE, old)]
}

// Resolve symbolic forward labels so changes cannot silently move a branch.
pub(crate) fn stage(body: &str) -> String {
    let lines: Vec<_> = body.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
    let mut labels = HashMap::new();
    let mut at = 0;
    for line in &lines {
        if let Some(label) = line.strip_suffix(':') { labels.insert(label, at); }
        else { at += 1; }
    }
    let instructions = lines.into_iter().filter(|s| !s.ends_with(':')).map(|line| {
        if let Some((prefix, label)) = line.split_once("-> @") { format!("{prefix}-> {}", labels[label]) }
        else { line.to_owned() }
    }).collect::<Vec<_>>().join("\n");
    format!("\nstage alu=40 mem=8\n{instructions}\n")
}
pub fn epoch_stage() -> String {
    stage(&format!("
        load r0, kind
        const r1, {KIND_KEEPALIVE}
        eq r2, r0, r1
        bif r2 -> @keepalive
        load r3, ip_proto
        const r4, {PROTO_REPORT}
        eq r2, r3, r4
        bif r2 -> @report
        const r0, 0
        lookup t{TABLE}, r0 -> m{M_HIT}
        const r1, 1
        table t{TABLE}, r1 -> m{M_HIT}
        bif r1 -> @end
        keepalive:
        punt 1
        report:
        punt 2
        end:
        noop
    ").replace("lookup", "table"))
}
pub fn event_stage() -> String {
    stage(&format!("
        const r0, 0
        const r1, 1
        const r2, 2
        rread a{STATE}[r0] -> r3
        rread a{STATE}[r1] -> r4
        rread a{STATE}[r2] -> r5
        loadm r6, m{EPOCH_META}
        eq r7, r3, r6
        bif r7 -> @candidate
        const r4, 59
        sub r7, r6, r3
        add r5, r5, r7
        const r8, 5
        eq r9, r3, r0
        bif r9 -> @full
        lt r9, r5, r8
        bif r9 -> @reset
        full:
        const r5, 5
        reset:
        rwrite a{STATE}[r0], r6
        rwrite a{STATE}[r1], r4
        candidate:
        load r10, ip_ttl
        lt r11, r10, r4
        eq r12, r11, r0
        bif r12 -> @save
        eq r12, r5, r0
        bif r12 -> @save
        sub r5, r5, r1
        rwrite a{STATE}[r1], r10
        rwrite a{STATE}[r2], r5
        loadm r13, m{M_NEW}
        bif r13 -> @low_new
        punt {PUNT}
        low_new:
        punt {PUNT_NEW}
        save:
        rwrite a{STATE}[r2], r5
        loadm r13, m{M_NEW}
        bif r13 -> @new
        bif r1 -> @end
        new:
        punt {PUNT_NEW_PAIR}
        end:
        noop
    "))
}

pub fn customer(addr: u32, customers: &[(u32, u8)]) -> u8 {
    customers.iter().enumerate().filter(|(_, (prefix, len))| {
        let mask = if *len == 0 { 0 } else { u32::MAX << (32 - *len as u32) };
        addr & mask == *prefix & mask
    }).max_by_key(|(i, (_, len))| (*len, std::cmp::Reverse(*i)))
      .map_or(0, |(i, _)| (i + 1) as u8)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use competitive_net_sim::{tinyvm as vm, StageProgram, TinyVmState, Instr, Reg, PacketField, MetaKey, RegisterArrayId, InstrIndex, RegisterArray, TinyProgram, Packet, PacketId};

    // Execute the actual generated instructions in the simulator VM, rather
    // than testing a separate Rust implementation of the limiter.
    pub(crate) fn decode_stage(source: &str) -> StageProgram {
        let program = text::parse_tiny_program(source).unwrap();
        decode_wire_stage(&program.stages[0])
    }
    pub(crate) fn decode_wire_stage(stage: &wire::StageProgramW) -> StageProgram {
        use wire::InstrW as W;
        let instructions = stage.instrs.iter().map(|i| match *i {
            W::Const { dst, value } => Instr::Const { dst: Reg::new(dst.0), value },
            W::LoadField { dst, field } => Instr::LoadField { dst: Reg::new(dst.0), field: match field {
                wire::PacketFieldW::IngressPort => PacketField::IngressPort,
                wire::PacketFieldW::HarnessEgress => PacketField::HarnessEgress,
                wire::PacketFieldW::Seq => PacketField::Seq,
                wire::PacketFieldW::SrcPort => PacketField::SrcPort,
                wire::PacketFieldW::DstPort => PacketField::DstPort,
                wire::PacketFieldW::IpTtl => PacketField::IpTtl, wire::PacketFieldW::Size => PacketField::Size,
                wire::PacketFieldW::IpSrc => PacketField::IpSrc, wire::PacketFieldW::IpDst => PacketField::IpDst,
                wire::PacketFieldW::Kind => PacketField::Kind, wire::PacketFieldW::IpProto => PacketField::IpProto,
                _ => panic!("unexpected field {field:?}"),
            } },
            W::TableLookup { table_id, key_reg, result_meta } => Instr::TableLookup {
                table_id: competitive_net_sim::TableId::new(table_id.0), key_reg: Reg::new(key_reg.0), result_meta: MetaKey::new(result_meta.0) },
            W::StoreMeta { key, src } => Instr::StoreMeta { key: MetaKey::new(key.0), src: Reg::new(src.0) },
            W::And { dst, a, b } => Instr::And { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::Or { dst, a, b } => Instr::Or { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::Xor { dst, a, b } => Instr::Xor { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::LoadMeta { dst, key } => Instr::LoadMeta { dst: Reg::new(dst.0), key: MetaKey::new(key.0) },
            W::RegisterRead { array, index, dst } => Instr::RegisterRead { array: RegisterArrayId::new(array.0), index: Reg::new(index.0), dst: Reg::new(dst.0) },
            W::RegisterWrite { array, index, src } => Instr::RegisterWrite { array: RegisterArrayId::new(array.0), index: Reg::new(index.0), src: Reg::new(src.0) },
            W::Add { dst, a, b } => Instr::Add { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::Sub { dst, a, b } => Instr::Sub { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::Eq { dst, a, b } => Instr::Eq { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::Lt { dst, a, b } => Instr::Lt { dst: Reg::new(dst.0), a: Reg::new(a.0), b: Reg::new(b.0) },
            W::BranchIf { cond, target } => Instr::BranchIf { cond: Reg::new(cond.0), target: InstrIndex::new(target) },
            W::Punt { reason: wire::PuntReasonW::Custom(n) } => Instr::Punt { reason: competitive_net_sim::PuntReason::Custom(n) },
            W::CounterAdd { counter, index, value } => Instr::CounterAdd { counter: competitive_net_sim::CounterArrayId::new(counter.0), index: Reg::new(index.0), value: Reg::new(value.0) },
            W::Noop => Instr::Noop,
            _ => panic!("unhandled test instruction {i:?}"),
        }).collect();
        StageProgram { instrs: instructions, max_alu_ops: stage.max_alu_ops, max_memory_accesses: stage.max_memory_accesses }
    }
    fn stage_and_state() -> (StageProgram, TinyVmState) {
        let stage = decode_stage(&event_stage());
        let mut state = TinyVmState::default();
        state.registers.push(RegisterArray::new(RegisterArrayId::new(STATE), 3));
        vm::validate(&TinyProgram { stages: vec![stage.clone()] }, &state, &vm::ValidatorLimits::default()).unwrap();
        (stage, state)
    }
    fn observe(stage: &StageProgram, state: &mut TinyVmState, epoch: u64, ttl: u8, new: bool) -> vm::StageDecision {
        let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 64);
        packet.write_field(PacketField::IpTtl, ttl as u64);
        packet.metadata.insert(MetaKey::new(EPOCH_META), epoch);
        packet.metadata.insert(MetaKey::new(M_NEW), u64::from(new));
        vm::run_stage(stage, &mut packet, state, &mut vm::PipelineResult::default())
    }
    #[test]
    fn minima_survive_normal_packets_and_refill_is_bounded() {
        let (stage, mut state) = stage_and_state();
        let yes = vm::StageDecision::Punt(competitive_net_sim::PuntReason::Custom(PUNT));
        let no = vm::StageDecision::Continue;
        assert_eq!(observe(&stage, &mut state, 1, 59, false), no);
        for ttl in [58, 40, 20, 10, 5] { assert_eq!(observe(&stage, &mut state, 1, ttl, false), yes); }
        assert_eq!(observe(&stage, &mut state, 1, 63, false), no);
        assert_eq!(observe(&stage, &mut state, 1, 4, false), no);
        assert_eq!(state.registers[0].data[1], 5, "denied events must not lower the threshold");
        assert_eq!(observe(&stage, &mut state, 2, 58, false), yes, "reset and report in same packet");
        assert_eq!(observe(&stage, &mut state, 2, 1, false), no, "only one token replenished");
        assert_eq!(observe(&stage, &mut state, 20, 58, false), yes);
        assert_eq!(state.registers[0].data[2], 4, "idle refill caps at five");
    }
    #[test]
    fn higher_or_equal_ttls_do_not_erase_a_minimum_or_spend_tokens() {
        let (stage, mut state) = stage_and_state();
        observe(&stage, &mut state, 1, 3, false);
        for ttl in [63, 3, 4, 58] { assert_eq!(observe(&stage, &mut state, 1, ttl, false), vm::StageDecision::Continue); }
        assert_eq!(state.registers[0].data, [1, 3, 4]);
        assert_eq!(observe(&stage, &mut state, 1, 2, true), vm::StageDecision::Punt(competitive_net_sim::PuntReason::Custom(PUNT_NEW)));
    }
    #[test]
    fn customer_lookup_is_longest_prefix_and_unknown_is_zero() {
        let map = [(0x0a000000, 8), (0x0a010000, 16)];
        assert_eq!(customer(0x0a010203, &map), 2);
        assert_eq!(customer(0x0a020304, &map), 1);
        assert_eq!(customer(0x0b000001, &map), 0);
    }
}

#[cfg(test)]
mod record_tests {
    use super::*;
    #[test]
    fn event_preserves_arrival_time_and_actual_ack_endpoints() {
        let map = vec![Customer { prefix_addr: 0x0a010000, prefix_len: 24, cca: wire::CcaW::Withheld, ask_bps: None },
            Customer { prefix_addr: 0x0a020000, prefix_len: 24, cca: wire::CcaW::Withheld, ask_bps: None }];
        let mut logger = OurLogger::new(LOGGER, vec![], &map).0;
        logger.on_punt(PuntEvent { now_ns: 9_000_000_000, arrived_ns: 1_234_567_890,
            switch_id: LOGGER, ingress_port: 300, reason: PuntReason::Custom(PUNT),
            packet_size: 40, ip_src: 0x0a020001, ip_dst: 0x0a010001, ip_proto: 6,
            ip_ttl: 7, payload: vec![], seq: 99, harness_egress: None });
        let expected = Record::LowTtlHosts { at_ms: 1234, switch: LOGGER as u8, port: 300, ttl: 7,
            src: CustomerHost { customer: 2, host: 1 }, dst: CustomerHost { customer: 1, host: 1 } };
        if ENABLED { assert_eq!(logger.low_ttl_events, vec![expected.clone()]); }
        let bytes = expected.encode();
        assert_eq!(bytes.len(), 11);
        assert_eq!(Record::decode(&bytes), vec![expected]);
        for cut in 0..bytes.len() { assert_eq!(Record::decode_with_consumed(&bytes[..cut]), (vec![], 0)); }
    }
}

#[cfg(test)]
mod endpoint_tests {
    use super::*;
    #[test]
    fn fixed_endpoints_round_trip_overlapping_ranges_and_host_extremes() {
        let map = [(0x0a010000, 24), (0x0a0100c8, 32)];
        for (addr, expected) in [
            (0x0a010000, CustomerHost { customer: 1, host: 0 }),
            (0x0a0100ff, CustomerHost { customer: 1, host: 255 }),
            (0x0a0100c8, CustomerHost { customer: 2, host: 0 }),
        ] {
            let endpoint = CustomerHost::from_ip(addr, &map);
            assert_eq!(endpoint, expected);
            assert_eq!(endpoint.ip(&map), Some(addr));
        }
        assert_eq!(CustomerHost::from_ip(0x0b010001, &map), CustomerHost { customer: 0, host: 0 });
        assert_eq!(CustomerHost { customer: 0, host: 0 }.ip(&map), None);
        assert_eq!(CustomerHost { customer: 3, host: 0 }.ip(&map), None);
        assert_eq!(CustomerHost { customer: 2, host: 1 }.ip(&map), None);
        let broad = [(0x0a000000, 8)];
        assert_eq!(CustomerHost::from_ip(0x0a010203, &broad).ip(&broad), None);
    }
    #[test]
    fn new_events_have_fixed_layout_and_legacy_events_still_decode() {
        let old = Record::LowTtl { at_ms: 42, switch: 4, port: 100, ttl: 3, src_customer: 1, dst_customer: 2 };
        let new = Record::LowTtlHosts { at_ms: 1234, switch: 4, port: 100, ttl: 3,
            src: CustomerHost { customer: 1, host: 255 }, dst: CustomerHost { customer: 2, host: 0 } };
        let bytes = new.encode();
        assert_eq!(bytes, [TAG_LOW_TTL_HOSTS, 0xd2, 4, 4, 100, 0, 3, 1, 255, 2, 0]);
        let mixed = [old.encode(), bytes.clone()].concat();
        assert_eq!(Record::decode_with_consumed(&mixed), (vec![old, new.clone()], mixed.len()));
        let mut logger = OurLogger::new(LOGGER, vec![], &[]).0;
        let mut writes = vec![];
        logger.write(&new, &mut writes);
        assert!(matches!(&writes[0], Action::LogWrite { bytes: logged } if *logged == bytes));
    }
}

#[cfg(test)]
mod epoch_tests {
    use super::*;
    use competitive_net_sim::{tinyvm as vm, Packet, PacketId, MetaKey, TableId, EntryId, MatchActionTable, TinyVmState};
    #[test]
    fn lookup_preserves_published_epoch_values_instead_of_entry_ids() {
        let stage = tests::decode_stage(&epoch_stage());
        let mut state = TinyVmState::default();
        let mut table = MatchActionTable::new(TableId::new(TABLE), competitive_net_sim::MatchKind::Exact, 2);
        for (entry, key, meta, value) in [(1, 0, EPOCH_META, 17), (2, 1, size_quintiles::WINDOW_META, 4 * 65536)] {
            table.install(competitive_net_sim::TableEntry { id: EntryId::new(entry), key, prefix_len: 0, priority: 0,
                action: competitive_net_sim::TableAction::SetMeta { key: MetaKey::new(meta), value } }).unwrap();
        }
        state.tables.push(table);
        let mut packet = Packet::new(PacketId::new(0), std::time::Duration::ZERO, 100);
        assert_eq!(vm::run_stage(&stage, &mut packet, &mut state, &mut vm::PipelineResult::default()), vm::StageDecision::Continue);
        assert_eq!(packet.metadata[&MetaKey::new(EPOCH_META)], 17);
        assert_eq!(packet.metadata[&MetaKey::new(size_quintiles::WINDOW_META)], 4 * 65536);
    }
}

#[cfg(test)]
mod replacement_tests {
    use super::*;
    use competitive_net_sim::{MatchActionTable, TableId, EntryId, MetaKey};
    fn install(table: &mut MatchActionTable, entry: TableEntry) {
        let TableAction::SetMeta { key, value } = entry.action else { panic!() };
        table.install(competitive_net_sim::TableEntry { id: EntryId::new(entry.id.0), key: entry.key,
            prefix_len: entry.prefix_len, priority: entry.priority,
            action: competitive_net_sim::TableAction::SetMeta { key: MetaKey::new(key.0), value } }).unwrap();
    }
    #[test]
    fn repeated_and_skipped_epoch_updates_replace_without_table_full_or_lookup_gap() {
        let mut table = MatchActionTable::new(TableId::new(TABLE), competitive_net_sim::MatchKind::Exact, 3);
        install(&mut table, epoch_entry(1));
        install(&mut table, size_epoch_entry(65536));
        let mut previous = 1;
        for epoch in [2, 3, 6, 7, 17, 18, 39, 40] {
            for action in advance(epoch, previous) {
                match action {
                    Action::InstallTableEntry { entry, .. } => install(&mut table, entry),
                    Action::DeleteTableEntry { entry_id, .. } => { assert!(table.delete(EntryId::new(entry_id.0))); }
                    _ => panic!(),
                }
                assert!(table.lookup(0).is_some());
                assert!(table.lookup(1).is_some());
            }
            assert!(matches!(table.lookup(0).unwrap().action,
                competitive_net_sim::TableAction::SetMeta { value, .. } if value == epoch));
            previous = epoch;
        }
        for action in advance_size(2 * 65536, 65536) {
            match action {
                Action::InstallTableEntry { entry, .. } => install(&mut table, entry),
                Action::DeleteTableEntry { entry_id, .. } => { assert!(table.delete(EntryId::new(entry_id.0))); }
                _ => panic!(),
            }
        }
        assert!(matches!(table.lookup(1).unwrap().action,
            competitive_net_sim::TableAction::SetMeta { value, .. } if value == 2 * 65536));
    }
}
