//! Test support: the kit's own VM types for an assembled program, so the
//! tests execute the real instructions (the kit's converter is crate-private).

use competitive_net_sim::{
    CounterArrayId, Instr, InstrIndex, MetaKey, PacketField, PuntReason, Reg, RegisterArrayId, StageProgram,
};
use switch_program_sdk::wire;

fn field(field: wire::PacketFieldW) -> PacketField {
    use wire::PacketFieldW as F;
    match field {
        F::IngressPort => PacketField::IngressPort,
        F::HarnessEgress => PacketField::HarnessEgress,
        F::Seq => PacketField::Seq,
        F::Size => PacketField::Size,
        F::Kind => PacketField::Kind,
        F::IpProto => PacketField::IpProto,
        other => panic!("field {other:?} is not used by the echo program"),
    }
}

pub fn stage(stage: &wire::StageProgramW) -> StageProgram {
    use wire::InstrW as W;
    let reg = |r: wire::RegW| Reg::new(r.0);
    let instrs = stage
        .instrs
        .iter()
        .map(|i| match *i {
            W::Const { dst, value } => Instr::Const { dst: reg(dst), value },
            W::LoadField { dst, field: f } => Instr::LoadField { dst: reg(dst), field: field(f) },
            W::StoreMeta { key, src } => Instr::StoreMeta { key: MetaKey::new(key.0), src: reg(src) },
            W::LoadMeta { dst, key } => Instr::LoadMeta { dst: reg(dst), key: MetaKey::new(key.0) },
            W::Add { dst, a, b } => Instr::Add { dst: reg(dst), a: reg(a), b: reg(b) },
            W::Sub { dst, a, b } => Instr::Sub { dst: reg(dst), a: reg(a), b: reg(b) },
            W::And { dst, a, b } => Instr::And { dst: reg(dst), a: reg(a), b: reg(b) },
            W::Xor { dst, a, b } => Instr::Xor { dst: reg(dst), a: reg(a), b: reg(b) },
            W::Eq { dst, a, b } => Instr::Eq { dst: reg(dst), a: reg(a), b: reg(b) },
            W::Lt { dst, a, b } => Instr::Lt { dst: reg(dst), a: reg(a), b: reg(b) },
            W::RegisterRead { array, index, dst } => {
                Instr::RegisterRead { array: RegisterArrayId::new(array.0), index: reg(index), dst: reg(dst) }
            }
            W::RegisterWrite { array, index, src } => {
                Instr::RegisterWrite { array: RegisterArrayId::new(array.0), index: reg(index), src: reg(src) }
            }
            W::CounterAdd { counter, index, value } => {
                Instr::CounterAdd { counter: CounterArrayId::new(counter.0), index: reg(index), value: reg(value) }
            }
            W::BranchIf { cond, target } => Instr::BranchIf { cond: reg(cond), target: InstrIndex::new(target) },
            W::Punt { reason: wire::PuntReasonW::Custom(n) } => Instr::Punt { reason: PuntReason::Custom(n) },
            W::Noop => Instr::Noop,
            ref other => panic!("instruction {other:?} is not used by the echo program"),
        })
        .collect();
    StageProgram { instrs, max_alu_ops: stage.max_alu_ops, max_memory_accesses: stage.max_memory_accesses }
}
