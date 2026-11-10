//! The policer and marker's place in the program: the switch's loader
//! limits, and the state they index. The TinyVM itself is out of reach from here (its
//! loader is private to the simulator), so behaviour is checked by runs.

use std::collections::BTreeSet;
use switch_program_sdk::*;

use crate::classes::{Q_BIG_AIMD, Q_BIG_RM, Q_SMALL_AIMD, Q_SMALL_RM};
use crate::dataplane::{A_TOKENS, GREEN_OFFSET, M_GREEN, M_LINE, RM_BIT, T_LINE, cust_entry_id, setup};
use crate::fairrate::MAX_LINES;

const BURST: u64 = 14_500;
const GREEN_BURST: u64 = 3_000;

fn program() -> wire::ProgramSetupW {
    setup(&[], 0, BURST, GREEN_BURST).into_wire()
}

fn is_alu(i: &Instr) -> bool {
    matches!(
        i,
        Instr::Const { .. }
            | Instr::Add { .. }
            | Instr::Sub { .. }
            | Instr::And { .. }
            | Instr::Or { .. }
            | Instr::Xor { .. }
            | Instr::Eq { .. }
            | Instr::Lt { .. }
    )
}

/// The memory resource an instruction touches, as the loader tells them
/// apart (src/tinyvm.rs:329), or None.
fn resource(i: &Instr) -> Option<(u8, u32)> {
    match i {
        Instr::TableLookup { table_id, .. } => Some((1, table_id.0)),
        Instr::RegisterRead { array, .. } | Instr::RegisterWrite { array, .. } => Some((2, array.0)),
        Instr::CounterAdd { counter, .. } => Some((3, counter.0)),
        _ => None,
    }
}

/// What the simulator's loader checks, so a program it would refuse fails
/// here first: 8 stages, 64 instructions, the declared ALU and memory
/// budgets, one memory resource per stage, forward branches only.
#[test]
fn the_program_passes_the_loaders_limits() {
    let stages = program().program.stages;
    assert!(stages.len() <= 8, "{} stages", stages.len());
    for (k, stage) in stages.iter().enumerate() {
        let instrs = &stage.instrs;
        assert!(instrs.len() <= 64, "stage {k}");
        let alu = instrs.iter().filter(|i| is_alu(i)).count() as u32;
        assert!(alu <= stage.max_alu_ops, "stage {k}: {alu} ALU ops over {}", stage.max_alu_ops);
        let mut resources: Vec<(u8, u32)> = instrs.iter().filter_map(resource).collect();
        assert!(resources.len() <= stage.max_memory_accesses as usize, "stage {k}");
        resources.dedup();
        assert!(resources.len() <= 1, "stage {k}: {resources:?}");
        for (at, i) in instrs.iter().enumerate() {
            if let Instr::BranchIf { target, .. } = i {
                assert!((at as u32) < *target && (*target as usize) < instrs.len(), "stage {k} at {at}");
            }
        }
    }
}

/// Slot `customer * 16 + line`, and its green slot past every line slot,
/// must exist for the last customer on the last line, and T_LINE must
/// hold every line, every green line and every port's neighbour.
#[test]
fn every_customer_has_a_token_slot_and_a_green_slot_on_every_line() {
    let setup = program();
    let last_slot = 64 * 16 + MAX_LINES as u32;
    assert!(GREEN_OFFSET > last_slot);
    let tokens = setup.registers.iter().find(|r| r.id.0 == A_TOKENS).unwrap();
    assert!(tokens.size > GREEN_OFFSET + last_slot);
    let lines = setup.tables.iter().find(|t| t.id.0 == T_LINE).unwrap();
    assert!(matches!(lines.kind, MatchKind::Exact));
    assert!(lines.max_entries as usize >= 3 * MAX_LINES);
}

/// A T_CUST id names the customer's slot in its low bits whatever its
/// law, so the byte count and the policer find the same slot.
#[test]
fn a_customer_id_keeps_its_slot_under_the_law_bit() {
    for index in 0..64 {
        let slot = index as u64 + 1;
        assert_eq!(cust_entry_id(index, Cca::Aimd), slot);
        assert_eq!(cust_entry_id(index, Cca::RateMatch), slot + RM_BIT);
        assert_eq!(cust_entry_id(index, Cca::RateMatch) & (RM_BIT - 1), slot);
    }
}

/// The marker sends green to the every-visit queue of the customer's law
/// and yellow to the big one, so the last stage sets all four, and holds
/// the green bucket's depth.
#[test]
fn the_marker_can_send_either_law_to_its_green_or_its_yellow_queue() {
    let last = program().program.stages.pop().unwrap();
    let queues: BTreeSet<u16> = last
        .instrs
        .iter()
        .filter_map(|i| match i {
            Instr::SetQueue { queue } => Some(queue.0),
            _ => None,
        })
        .collect();
    assert_eq!(queues, BTreeSet::from([Q_SMALL_AIMD, Q_SMALL_RM, Q_BIG_AIMD, Q_BIG_RM]));
    assert!(last.instrs.iter().any(|i| matches!(i, Instr::Const { value, .. } if *value == GREEN_BURST + 1)));
}

/// A greeting reads its byte count in stage 5 and the link's count in the
/// last stage, so only the last stage may punt it.
#[test]
fn only_the_last_stage_punts_a_greeting() {
    let mut stages = program().program.stages;
    let last = stages.pop().unwrap();
    assert!(last.instrs.iter().any(|i| matches!(i, Instr::Punt { .. })));
    assert!(stages.iter().all(|s| !s.instrs.iter().any(|i| matches!(i, Instr::Punt { .. }))));
}

/// The bucket depth is baked into the program at init: a packet is let
/// through while the customer is at most `BURST` bytes past the line.
#[test]
fn the_burst_is_written_into_the_policer() {
    let last = program().program.stages.pop().unwrap();
    assert!(last.instrs.iter().any(|i| matches!(i, Instr::Const { value, .. } if *value == BURST + 1)));
    assert!(last.instrs.iter().any(|i| matches!(i, Instr::Drop)));
}

/// The simulator keeps a packet's metadata from switch to switch, and a
/// lookup that misses leaves its keys alone. Uncleared, a packet that hits
/// T_LINE's delete-install gap here is policed against the line of the
/// switch before. So the first stage zeroes every key the program reads.
#[test]
fn the_first_stage_clears_every_metadata_key_the_program_reads() {
    let stages = program().program.stages;
    let read: BTreeSet<u32> = stages
        .iter()
        .flat_map(|s| &s.instrs)
        .filter_map(|i| match i {
            Instr::LoadMeta { key, .. } => Some(key.0),
            _ => None,
        })
        .collect();
    let first = &stages[0].instrs;
    let lookup_at = first.iter().position(|i| matches!(i, Instr::TableLookup { .. })).unwrap();
    let cleared: BTreeSet<u32> = first[..lookup_at]
        .iter()
        .filter_map(|i| match i {
            Instr::StoreMeta { key, .. } => Some(key.0),
            _ => None,
        })
        .collect();
    assert!(read.contains(&M_LINE) && read.contains(&M_GREEN));
    assert_eq!(cleared, read);
    assert!(first[..lookup_at].iter().all(|i| !matches!(i, Instr::Const { value, .. } if *value != 0)));
}
