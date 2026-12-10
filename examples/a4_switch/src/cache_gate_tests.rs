//! Shared-cache gate: the list (cache_access.txt -> BLOCKED), its keys and
//! entries, the pipeline budgets, and the diary record.
use crate::cache_access::{self, Line, PARTNERS};
use crate::cache_gate::{self, BLOCKED};
use crate::tests::switch_in;
use std::collections::BTreeSet;
use switch_program_sdk::wire::*;
use switch_program_sdk::*;

fn parse(text: &str) -> Result<Vec<Line>, String> {
    cache_access::parse(text, PARTNERS)
}

fn blocked(text: &str) -> Vec<(u32, u32)> {
    cache_access::blocked(&parse(text).unwrap())
}

fn err(text: &str) -> String {
    parse(text).unwrap_err()
}

// ---------------------------------------------------------------- the list

/// Every partner, allowed: the list as committed. `tools/sync_sales.py`
/// rewrites the shipped file's allow/block words before a cutoff, so tests
/// that need the all-allow list build it here rather than read the file.
fn all_allow() -> String {
    PARTNERS.iter().map(|(w, _, team)| format!("w{w} {team} allow\n")).collect()
}

#[test]
fn the_shipped_list_names_every_partner_once() {
    // allow or block is the person's (or sync_sales.py's) choice; the shape is fixed.
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/cache_access.txt")).unwrap();
    let lines = parse(&text).unwrap();
    assert_eq!(lines.len(), PARTNERS.len(), "one line per partner");
    for &(world, their_as, team) in PARTNERS {
        let l = lines.iter().find(|l| l.world == world && l.their_as == their_as).unwrap();
        assert_eq!(l.team.as_str(), team);
    }
    if option_env!("A4_CACHE_ACCESS").is_none() {
        assert_eq!(BLOCKED, cache_access::blocked(&lines).as_slice(), "the build blocks what the list says");
    }
}

#[test]
fn the_all_allow_list_blocks_nothing() {
    let lines = parse(&all_allow()).unwrap();
    assert_eq!(lines.len(), PARTNERS.len());
    assert!(cache_access::blocked(&lines).is_empty());
}

#[test]
fn allow_and_block_resolve_to_our_seat_and_theirs() {
    assert_eq!(blocked("w2 Burst Lanterns block\nw2 spatulameow allow"), vec![(29, 31)]);
    assert_eq!(blocked("w1 123455 block   # #1234, read 17:00"), vec![(5, 3)]);
    assert_eq!(blocked("w2 spatulameow block\nw1 Bmobile block"), vec![(5, 6), (29, 3)]);
    assert_eq!(blocked("w2   Rapid   Otters   block"), vec![(29, 26)], "spacing does not matter");
    assert!(blocked("# nothing\n\n  \nw4 Bmobile allow").is_empty());
}

#[test]
fn an_unlisted_partner_is_allowed() {
    // Only Burst Lanterns is named: the other W2 partners keep their traffic.
    assert_eq!(blocked("w2 Burst Lanterns block"), vec![(29, 31)]);
    assert!(blocked("").is_empty());
}

#[test]
fn typos_and_unknown_teams_fail() {
    let e = err("w2 Burst Lantern block");
    assert!(e.contains("line 1") && e.contains("not a World 2 cache partner") && e.contains("Burst Lanterns (AS31)"), "{e}");
    assert!(err("w2 burst lanterns block").contains("not a World 2 cache partner"), "names are case-sensitive");
    // A real team, but not a cache partner in that world.
    assert!(err("w1 spatulameow block").contains("not a World 1 cache partner"));
    assert!(err("w2 GPT 2 block").contains("not a World 2 cache partner"));
}

#[test]
fn a_missing_or_bad_world_fails() {
    assert!(err("Burst Lanterns block").contains("start the line with w1"));
    assert!(err("w5 Bmobile block").contains("start the line with w1"));
    assert!(err("W1 Bmobile block").contains("start the line with w1"));
    assert!(err("block").contains("expected"));
    assert!(err("w1 block").contains("expected"));
}

#[test]
fn the_last_word_must_be_allow_or_block() {
    assert!(err("w1 Bmobile blocked").contains("allow or block"));
    assert!(err("w1 Bmobile").contains("expected"), "no access word");
    assert!(err("w1 Bmobile ALLOW").contains("allow or block"));
}

#[test]
fn a_partner_listed_twice_fails() {
    let e = err("w1 Bmobile allow\nw1 Bmobile block");
    assert!(e.contains("line 2") && e.contains("twice"), "{e}");
}

#[test]
fn world_3_and_world_4_merge_on_the_shared_seat() {
    // AS13 in both; no AS is a partner in both, so each block stands alone.
    assert_eq!(blocked("w3 jknetwork block\nw4 Bmobile block"), vec![(13, 10), (13, 15)]);
    assert_eq!(blocked("w3 spatulameow block\nw4 Bmobile allow"), vec![(13, 19)]);
    // The same team in W2 and W3 is a different seat (our AS differs).
    assert_eq!(blocked("w3 spatulameow block"), vec![(13, 19)]);
    // Two worlds blocking the same AS13 seat write one row.
    let partners: &[(u32, u32, &str)] = &[(3, 15, "A"), (4, 15, "B")];
    let lines = cache_access::parse("w3 A block\nw4 B block", partners).unwrap();
    assert_eq!(cache_access::blocked(&lines), vec![(13, 15)]);
    assert_eq!(cache_access::render(&lines).matches("(13, 15)").count(), 1);
}

#[test]
fn a_block_that_also_hits_an_allowed_partner_in_the_other_world_is_relaxed_to_allow() {
    // [user] Lean to allow on cross-world conflicts. Hypothetical: AS15 is a
    // cache partner in both W3 and W4.
    let partners: &[(u32, u32, &str)] = &[(3, 15, "A"), (4, 15, "B"), (4, 10, "C")];
    for text in ["w3 A block\nw4 B allow", "w3 A block", "w4 B block\nw3 A allow", "w4 B block"] {
        let lines = cache_access::parse(text, partners).unwrap();
        assert!(cache_access::blocked(&lines).is_empty(), "{text}");
        assert_eq!(lines.iter().filter(|l| l.relaxed).count(), 1, "{text}");
        assert!(cache_access::render(&lines).contains("relaxed to allow"), "{text}");
    }
    // Both worlds blocking still blocks, and nothing is relaxed.
    let lines = cache_access::parse("w3 A block\nw4 B block", partners).unwrap();
    assert_eq!(cache_access::blocked(&lines), vec![(13, 15)]);
    assert!(lines.iter().all(|l| !l.relaxed));
    // Blocking an AS that is no partner in the other world is fine.
    assert_eq!(cache_access::blocked(&cache_access::parse("w4 C block\nw3 A allow", partners).unwrap()), vec![(13, 10)]);
    assert!(cache_access::parse("w3 A allow\nw4 B allow", partners).unwrap().iter().all(|l| !l.block));
}

#[test]
fn the_generated_table_is_rust_the_switch_includes() {
    let lines = parse("w2 bevo_baddies block\nw2 Burst Lanterns allow").unwrap();
    let text = cache_access::render(&lines);
    assert!(text.contains("World 2 bevo_baddies (AS32): block"));
    assert!(text.contains("    (29, 32),\n"));
    assert!(!text.contains("(29, 31)"));
    assert!(cache_access::render(&[]).ends_with("&[\n]\n"));
}

// ----------------------------------------------------------- keys, entries

const OUR_HOME_SUBNETS: [u32; 10] = [1, 2, 3, 17, 18, 19, 32, 129, 130, 131];
const CACHE_SUBNETS: [u32; 6] = [65, 66, 73, 74, 75, 76];

fn addr(asn: u32, subnet: u32, host: u32) -> u32 {
    0x0a00_0000 | asn << 16 | subnet << 8 | host
}

#[test]
fn only_our_cache_packets_to_a_blocked_partner_match() {
    let entries = cache_gate::entries(&[(29, 31)], 29);
    assert_eq!(entries.len(), 2, "one entry per cache class, Web and Video");
    let hit = |src: u32, dst: u32| {
        [A4_WEB, A4_VIDEO].iter().all(|&d| entries.iter().any(|e| e.key == cache_gate::key(src, dst) | d as u64))
    };
    for subnet in CACHE_SUBNETS {
        for home in [1, 2, 3, 17, 129] {
            assert!(hit(addr(29, subnet, 7), addr(31, home, 9)), "cache .{subnet} to AS31 .{home}");
        }
        assert!(!hit(addr(29, subnet, 7), addr(29, 1, 9)), "our own homes keep the cache");
        assert!(!hit(addr(29, subnet, 7), addr(32, 1, 9)), "an allowed partner keeps the cache");
        assert!(!hit(addr(30, subnet, 7), addr(31, 1, 9)), "another AS's cache in transit");
    }
    for subnet in OUR_HOME_SUBNETS {
        assert!(!hit(addr(29, subnet, 7), addr(31, 1, 9)), "our homes' traffic to the partner, .{subnet}");
    }
    assert!(!hit(addr(31, 1, 9), addr(29, 65, 7)), "the partner's traffic to us");
}

#[test]
fn entries_sit_only_on_the_blocking_seat_and_never_for_our_own_as() {
    let blocked = [(5, 3), (29, 31), (13, 10), (13, 13)];
    assert_eq!(cache_gate::blocked_for(&blocked, 13), vec![10]);
    assert_eq!(cache_gate::entries(&blocked, 5).len(), 2);
    assert!(cache_gate::entries(&blocked, 1).is_empty(), "practice seat, nothing listed");
    for e in cache_gate::entries(&blocked, 29) {
        assert!(matches!(e.action, TableAction::Drop));
        assert_eq!((e.id.0, e.prefix_len, e.priority), (e.key, 64, 0));
    }
}

#[test]
fn gate_keys_stay_apart_from_sample_probe_and_tier1_keys() {
    for us in 1..=255 {
        for them in 1..=255 {
            let k = cache_gate::seat_key(us, them);
            assert_ne!(k & cache_gate::KEY, 0);
            assert_eq!(k & (crate::tier1::FLAG | crate::tier1::KEY), 0, "sample keys carry bit 32, Tier-1 bit 33");
            assert!(k >= 1 << 32, "probe keys stay below 2^32");
            assert!(k < 1 << 35);
        }
    }
    let gate: BTreeSet<u64> = cache_gate::entries(&[(5, 3), (5, 6)], 5).iter().map(|e| e.id.0).collect();
    let tier1: BTreeSet<u64> = crate::tier1::entries(u64::MAX).iter().map(|e| e.id.0).collect();
    assert!(gate.is_disjoint(&tier1));
}

fn tables(setup: ProgramSetupW) -> Vec<(u32, Vec<(u64, u64, String)>)> {
    setup
        .tables
        .into_iter()
        .map(|t| (t.id.0, t.initial_entries.iter().map(|e| (e.id.0, e.key, format!("{:?}", e.action))).collect()))
        .collect()
}

#[test]
fn an_all_allow_list_installs_exactly_the_tables_it_did_before() {
    let tier1 = BTreeSet::from([(0, 0)]);
    let routes = [(0, 0, 3), (0x0a00_0100, 24, 1)];
    let before = tables(crate::router::setup(&routes, &tier1, vec![]).into_wire());
    for us in [5, 29, 13] {
        let gate = cache_gate::entries(&blocked(&all_allow()), us);
        assert_eq!(tables(crate::router::setup(&routes, &tier1, gate).into_wire()), before, "AS{us}");
    }
    // A block adds a probe-table drop entry per cache class and nothing else.
    let after = tables(crate::router::setup(&routes, &tier1, cache_gate::entries(&[(29, 31)], 29)).into_wire());
    for ((id, a), (_, b)) in after.iter().zip(&before) {
        if *id == crate::border::T_PROBE {
            assert_eq!(a.len(), b.len() + 2);
            let video = cache_gate::seat_key(29, 31) | A4_VIDEO as u64;
            assert!(a.contains(&(video, video, "Drop".into())));
        } else {
            assert_eq!(a, b);
        }
    }
}

#[test]
fn the_shipped_build_puts_no_gate_entry_on_any_switch() {
    if !BLOCKED.is_empty() {
        return; // built with A4_CACHE_ACCESS naming another list
    }
    for as_id in [5, 29, 13] {
        let mut info = crate::tests::info();
        info.as_id = as_id;
        let (_, setup) = <crate::A4Switch as SwitchProgram>::init_with(InitInput {
            switch_id: 13,
            local_ports: vec![1, 2, 3],
            port_capacity_bps: vec![10_000_000; 3],
            customers: vec![],
            observe: None,
            harness: None,
            a4: Some(info),
        });
        let setup = setup.into_wire();
        let probe = setup.tables.iter().find(|t| t.id.0 == crate::border::T_PROBE).unwrap();
        assert!(probe.initial_entries.iter().all(|e| e.key & cache_gate::KEY == 0), "AS{as_id}");
    }
}

// --------------------------------------------------------------- pipeline

#[test]
fn the_pipeline_keeps_four_stages_within_their_declared_budgets() {
    let setup = crate::router::setup(&[], &BTreeSet::new(), vec![]).into_wire();
    let stages = &setup.program.stages;
    assert_eq!(stages.len(), 4, "the gate must not add a stage");
    let budgets: Vec<(u32, u8)> = stages.iter().map(|s| (s.max_alu_ops, s.max_memory_accesses)).collect();
    assert_eq!(budgets, vec![(12, 1), (4, 1), (16, 1), (22, 4)]);
    for (i, s) in stages.iter().enumerate() {
        let alu = s
            .instrs
            .iter()
            .filter(|x| {
                matches!(
                    x,
                    InstrW::Add { .. }
                        | InstrW::Sub { .. }
                        | InstrW::And { .. }
                        | InstrW::Or { .. }
                        | InstrW::Xor { .. }
                        | InstrW::Eq { .. }
                        | InstrW::Lt { .. }
                        | InstrW::Const { .. }
                )
            })
            .count() as u32;
        let tables: Vec<u32> = s
            .instrs
            .iter()
            .filter_map(|x| match x {
                InstrW::TableLookup { table_id, .. } => Some(table_id.0),
                _ => None,
            })
            .collect();
        assert!(alu <= s.max_alu_ops, "stage {i}: {alu} ALU ops");
        assert!(tables.len() as u8 <= s.max_memory_accesses, "stage {i}: {} lookups", tables.len());
        assert!(tables.iter().collect::<BTreeSet<_>>().len() <= 1, "stage {i}: one table per stage");
        assert!(s.instrs.len() <= 64, "stage {i}: {} instructions", s.instrs.len());
        for (at, x) in s.instrs.iter().enumerate() {
            if let InstrW::BranchIf { target, .. } = x {
                assert!((*target as usize) > at && (*target as usize) < s.instrs.len(), "stage {i} branch at {at}");
            }
        }
    }
    // Stage three writes the key; stage four looks it up in the probe table
    // after the Tier-1 drop lookup and before the probe path.
    let m14 = |x: &InstrW| matches!(x, InstrW::StoreMeta { key, .. } if key.0 == 14);
    assert!(stages[2].instrs.iter().any(m14));
    let lookups: Vec<usize> = stages[3]
        .instrs
        .iter()
        .enumerate()
        .filter(|(_, x)| matches!(x, InstrW::TableLookup { .. }))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(lookups, vec![15, 27, 30, 38]);
    assert!(matches!(stages[3].instrs[29], InstrW::LoadMeta { key, .. } if key.0 == 14));
}

// ------------------------------------------------------------------ diary

#[test]
fn the_diary_logs_blocked_partners_once_and_nothing_when_all_are_allowed() {
    let mut s = switch_in(crate::tests::info(), 11);
    assert!(s.diary.cache_gate(&[]).is_empty());
    let out = s.diary.cache_gate(&[31, 3]);
    assert!(matches!(&out[..], [Action::LogWrite { bytes }] if bytes == &vec![22, 2, 31, 3]), "{out:?}");
}
