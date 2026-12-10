//! W1 microwave queueing: gating, queue choice in both modes, entries, the
//! stage-three tail, route flags, and that everything else is unchanged.
use crate::microwave::{self, Mode, Plan, Side};
use crate::tests::switch_in;
use crate::{exit_rank, queues, router};
use std::collections::BTreeSet;
use switch_program_sdk::wire::*;
use switch_program_sdk::*;

const HUB_PORT: u16 = 5;
const FAR_PORT: u16 = 1;

fn link(a: u32, a_port: u16, b: u32, b_port: u16) -> A4LinkW {
    A4LinkW { a, a_port, b, b_port }
}

fn border(switch: u32, port: u16, peer_as: u32, rel: u8) -> A4BorderW {
    A4BorderW { switch, port, peer_as, rel }
}

fn block(as_id: u32, switch: u32, port: u16) -> A4RouteW {
    A4RouteW {
        addr: 0x0a00_0000 | as_id << 16,
        len: 16,
        switch,
        port,
        rel: A4_CUSTOMER,
        as_path: vec![as_id],
        med: 0,
    }
}

/// AS `as_id` laid out as the game numbers it, with a link across the ring
/// from hub `10a+2` (port 5) to switch `10a+5` (port 1), whose ports 2-9
/// reach the ASes at IXP 6 (21-28). Hub `10a+2` also meets AS1 (port 6)
/// and AS9 (port 7) at IXP 2.
fn world(as_id: u32) -> A4InfoW {
    let s = |k: u32| 10 * as_id + k;
    let mut borders = vec![
        border(s(1), 3, 99, A4_TIER1),
        border(s(2), 3, 99, A4_TIER1),
        border(s(2), 6, 1, A4_CUSTOMER),
        border(s(2), 7, 9, A4_CUSTOMER),
    ];
    let mut routes = vec![
        crate::tests::route(0, s(1), 3, A4_TIER1, 0),
        crate::tests::route(0, s(2), 3, A4_TIER1, 0),
        block(1, s(2), 6),
        block(9, s(2), 7),
    ];
    for (i, far) in (21..=28).enumerate() {
        borders.push(border(s(5), 2 + i as u16, far, A4_CUSTOMER));
        if far != 27 {
            routes.push(block(far, s(5), 2 + i as u16));
        }
    }
    A4InfoW {
        as_id,
        switches: (1..=5).map(s).collect(),
        queue_bytes: 12_500,
        internal: vec![
            link(s(1), 1, s(2), 1),
            link(s(1), 2, s(3), 1),
            link(s(2), 2, s(4), 1),
            link(s(2), HUB_PORT, s(5), FAR_PORT),
        ],
        own: vec![
            A4PrefixW { addr: 0x0a00_0100 | as_id << 16, len: 24, switch: s(3), port: 100, class: 1 },
            A4PrefixW { addr: 0x0a00_8100 | as_id << 16, len: 24, switch: s(4), port: 100, class: 1 },
        ],
        borders,
        routes,
    }
}

fn ip(as_id: u32) -> u32 {
    0x0a00_0101 | as_id << 16
}

fn wire_of(setup: ProgramSetup) -> String {
    format!("{:?}", setup.into_wire())
}

fn setup_at(info: &A4InfoW, me: u32, plan: Option<&Plan>) -> ProgramSetup {
    let routes = router::table(info, me, &BTreeSet::new(), exit_rank);
    let tier1 = crate::tier1::prefixes(info);
    router::setup_with(&routes, &tier1, vec![], plan)
}

// ---------------------------------------------------------------- gating

#[test]
fn the_shipped_default_is_price() {
    assert_eq!(microwave::DEFAULT_MODE, Mode::Price);
    if option_env!("A4_MW_QUEUEING").is_none() {
        assert_eq!(microwave::MODE, Mode::Price);
    }
}

#[test]
fn only_the_two_w1_link_switches_get_a_plan() {
    let w1 = world(5);
    for mode in [Mode::Equal, Mode::Price] {
        let hub = microwave::plan(mode, &w1, 52).unwrap();
        assert_eq!((hub.side, hub.port), (Side::Hub, HUB_PORT));
        let far = microwave::plan(mode, &w1, 55).unwrap();
        assert_eq!((far.side, far.port), (Side::Far, FAR_PORT));
        for me in [51, 53, 54] {
            assert!(microwave::plan(mode, &w1, me).is_none(), "switch {me}");
        }
        // Our seats in Worlds 2-4, with the same hardware: nothing.
        for as_id in [13, 29] {
            let other = world(as_id);
            for me in other.switches.clone() {
                assert!(microwave::plan(mode, &other, me).is_none(), "AS{as_id} switch {me}");
            }
        }
    }
    for me in w1.switches.clone() {
        assert!(microwave::plan(Mode::Off, &w1, me).is_none());
    }
}

#[test]
fn w1_without_a_link_across_the_ring_has_no_plan() {
    let mut w1 = world(5);
    w1.internal.retain(|l| l.b != 55);
    w1.switches.retain(|&s| s != 55);
    for me in w1.switches.clone() {
        assert!(microwave::plan(Mode::Equal, &w1, me).is_none());
    }
}

#[test]
fn every_other_switch_and_world_keeps_the_byte_identical_program_and_tables() {
    for as_id in [5, 13, 29] {
        let info = world(as_id);
        for me in info.switches.clone() {
            let plan = microwave::plan(Mode::Equal, &info, me);
            if plan.is_some() {
                continue;
            }
            let routes = router::table(&info, me, &BTreeSet::new(), exit_rank);
            let tier1 = crate::tier1::prefixes(&info);
            assert_eq!(
                wire_of(router::setup_with(&routes, &tier1, vec![], None)),
                wire_of(router::setup(&routes, &tier1, vec![])),
                "AS{as_id} switch {me}"
            );
        }
    }
    assert_eq!(router::pipeline(false), router::pipeline(false));
}

#[test]
fn with_the_mode_off_the_w1_hub_queues_every_port_as_before() {
    // The fairness build has its own seven-queue layout on every port.
    if microwave::MODE != Mode::Off || cfg!(feature = "source-fairness") {
        return;
    }
    let mut s = switch_in(world(5), 52);
    assert!(s.microwave.is_none());
    let configs: Vec<_> = s
        .on_timer(crate::tests::timer(0))
        .into_iter()
        .filter_map(|a| match a {
            Action::SetQueueConfig { discipline, queues, .. } => Some((discipline, queues.len())),
            _ => None,
        })
        .collect();
    assert_eq!(configs, vec![(Discipline::Drr as u8, 5); 3]);
}

// ---------------------------------------------------------------- queue choice

#[test]
fn equal_gives_each_far_customer_its_own_queue() {
    let p = microwave::plan(Mode::Equal, &world(5), 52).unwrap();
    // The far IXP's paying customers, in AS order; AS27 pays nothing.
    assert_eq!(p.slots, vec![21, 22, 23, 24, 25, 26, 28]);
    assert_eq!(p.q_other(), 11);
    for (i, far) in [21, 22, 23, 24, 25, 26, 28].into_iter().enumerate() {
        // Whoever is on our side, the far customer decides the queue.
        for near in [1, 9, 13, 250] {
            assert_eq!(p.queue(near, far), 4 + i as u16, "{near} <-> {far}");
        }
    }
    assert_eq!(p.queue(1, 27), 11, "not a customer: other");
    assert_eq!(p.queue(1, 30), 11, "a customer's customer: other");
    assert_eq!(p.queue(5, 23), microwave::Q_OWN, "our own traffic");
    assert_eq!(p.queue(5, 27), microwave::Q_OWN);
}

#[test]
fn price_puts_the_best_paying_pairs_first() {
    let p = microwave::plan(Mode::Price, &world(5), 52).unwrap();
    assert_eq!(p.slots, vec![1_400_000, 1_200_000, 1_000_000, 900_000, 700_000, 500_000, 400_000, 200_000]);
    assert_eq!(p.q_other(), 12);
    assert_eq!(p.queue(5, 28), 3, "our own traffic above every customer");
    assert_eq!(p.queue(1, 23), 4, "$0.70 near buyer to jknetwork");
    assert_eq!(p.queue(1, 25), 5, "$0.70 near buyer to GPT 1");
    assert_eq!(p.queue(6, 25), 9, "Bmobile is billed every Mb already: level with GPT 1 alone");
    assert_eq!(p.queue(4, 28), 7, "$0.70 near buyer to bevo_baddies");
    assert_eq!(p.queue(13, 23), 8, "jknetwork alone");
    assert_eq!(p.queue(13, 25), 9, "GPT 1 alone");
    assert_eq!(p.queue(13, 28), 11, "bevo_baddies alone");
    assert_eq!(p.queue(8, 27), 12, "network is at its cap, so it adds nothing: last");
    for far in [21, 22, 24, 26] {
        assert_eq!(p.queue(13, far), 8, "Round 8 buyer AS{far}: level with jknetwork");
    }
    assert_eq!(p.discipline(), Discipline::StrictPriority);
}

#[test]
fn queue_layouts_keep_control_trading_and_calls_first() {
    for (mode, n, discipline) in [(Mode::Equal, 12, Discipline::Drr), (Mode::Price, 13, Discipline::StrictPriority)] {
        let p = microwave::plan(mode, &world(5), 55).unwrap();
        assert_eq!(p.discipline(), discipline);
        for bytes in [12_500, 25_000] {
            let specs = p.specs(bytes);
            assert_eq!(specs.len(), n, "{mode:?}");
            assert!(specs.len() <= 16);
            let prior = queues::prior(bytes);
            let caps: Vec<u32> = specs.iter().map(|q| q.max_packets).collect();
            assert_eq!(caps[..3], prior[..3], "Control, Trading, Calls at their usual caps");
            assert!(caps[3..].iter().all(|&c| c == microwave::CAP));
            let weights: Vec<u32> = specs.iter().map(|q| q.weight).collect();
            assert!(weights[..4].iter().all(|&w| w == u32::MAX));
            assert!(weights[4..].iter().all(|&w| w == 1));
        }
    }
    // Calls and Trading go where every port sends them.
    assert_eq!(queues::class_queue(A4_TRADING), 1);
    assert_eq!(queues::class_queue(A4_CALLS), 2);
}

#[test]
fn too_many_customers_share_queues_within_sixteen() {
    let mut w1 = world(5);
    for far in 33..45 {
        w1.borders.push(border(55, far as u16, far, A4_CUSTOMER));
    }
    // Unknown ASes pay nothing, so only listed customers get slots: still 7.
    let p = microwave::plan(Mode::Equal, &w1, 52).unwrap();
    assert!(p.specs(12_500).len() <= 16);
    let fake = Plan { slots: (100..120).collect(), ..p };
    assert_eq!(fake.specs(12_500).len(), 16);
    assert_eq!(fake.queue(1, 100), 4);
    assert_eq!(fake.queue(1, 111), 4, "slot 11 wraps onto slot 0");
    assert_eq!(fake.q_other(), 15);
}

// ---------------------------------------------------------------- entries and pipeline

fn queue_of(entries: &[TableEntry], key: u64) -> Option<u16> {
    entries.iter().find(|e| e.key == key).map(|e| match e.action {
        TableAction::SetQueue { queue } => queue.0,
        ref a => panic!("{a:?}"),
    })
}

#[test]
fn entries_match_the_far_customer_on_the_right_header_field() {
    let w1 = world(5);
    let hub = microwave::plan(Mode::Equal, &w1, 52).unwrap();
    let far = microwave::plan(Mode::Equal, &w1, 55).unwrap();
    let (he, fe) = (hub.entries(), far.entries());
    assert_eq!(he.len(), 33 * 33 * 2);
    // Leaving the hub, AS1 -> AS25: the far AS is the destination.
    assert_eq!(queue_of(&he, Plan::key(ip(1), ip(25), A4_WEB)), Some(8));
    assert_eq!(queue_of(&he, Plan::key(ip(25), ip(1), A4_WEB)), Some(11), "AS1 is not a far customer");
    // Leaving the far switch, AS25 -> AS1: the far AS is the source.
    assert_eq!(queue_of(&fe, Plan::key(ip(25), ip(1), A4_VIDEO)), Some(8));
    assert_eq!(queue_of(&fe, Plan::key(ip(25), ip(5), A4_VIDEO)), Some(microwave::Q_OWN));
    // Calls and Trading miss and keep queues 2 and 1.
    for dscp in [A4_CALLS, A4_TRADING, 0, 5, 63] {
        assert_eq!(queue_of(&he, Plan::key(ip(1), ip(25), dscp)), None);
    }
    // Keys stay apart from the DSCP entries (0-63) already in the class table.
    assert!(he.iter().chain(&fe).all(|e| e.key & microwave::KEY != 0 && e.key > 63));
    let keys: BTreeSet<u64> = he.iter().map(|e| e.key).collect();
    assert_eq!(keys.len(), he.len(), "no duplicate keys");
}

/// Stage three's tail, step by step, as the TinyVM runs it: the key it
/// looks up must be `Plan::key`.
fn tail_key(src: u32, dst: u32, dscp: u8) -> u64 {
    let r3 = ((dst as u64 & 16_711_680) << 8) | (src as u64 & 16_760_832) | 17_179_869_184;
    ((r3 & 4_294_901_760) | dscp as u64) | 34_359_738_368
}

#[test]
fn the_stage_three_tail_builds_the_entry_key() {
    for (src, dst) in [(ip(1), ip(22)), (0x0a05_4001, ip(28)), (0x0afa_0001, 0x0a15_8301)] {
        for dscp in 0..64u8 {
            assert_eq!(tail_key(src, dst, dscp), Plan::key(src, dst, dscp));
        }
    }
    assert_eq!(68_719_476_736, microwave::FLAG);
    assert_eq!(34_359_738_368, microwave::KEY);
}

#[test]
fn the_microwave_pipeline_keeps_four_stages_and_its_budgets() {
    let plain = text::parse_tiny_program(&router::pipeline(false)).unwrap();
    let mw = text::parse_tiny_program(&router::pipeline(true)).unwrap();
    let (plain, mw) = (format!("{plain:?}"), format!("{mw:?}"));
    assert_ne!(plain, mw);
    let setup = setup_at(&world(5), 52, microwave::plan(Mode::Price, &world(5), 52).as_ref()).into_wire();
    assert_eq!(setup.program.stages.len(), 4);
    let three = &setup.program.stages[2];
    assert_eq!(three.instrs.len(), 36);
    assert!(three.instrs.len() <= 64);
    assert_eq!((three.max_alu_ops, three.max_memory_accesses), (25, 2));
    // Every branch in stage three lands on its final noop.
    let last = three.instrs.len() as u32 - 1;
    for i in &three.instrs {
        if let Instr::BranchIf { target, .. } = i {
            assert_eq!(*target, last);
        }
    }
    let class = setup.tables.iter().find(|t| t.id.0 == router::T_CLASS).unwrap();
    assert_eq!(class.initial_entries.len(), 64 + 33 * 33 * 2);
    assert!(class.initial_entries.len() <= class.max_entries as usize);
    // The other three stages are untouched.
    let base = router::setup(&[], &BTreeSet::new(), vec![]).into_wire();
    for k in [0, 1, 3] {
        assert_eq!(format!("{:?}", setup.program.stages[k]), format!("{:?}", base.program.stages[k]));
    }
}

#[test]
fn only_routes_out_of_the_microwave_port_carry_the_flag() {
    let w1 = world(5);
    for me in [52, 55] {
        let plan = microwave::plan(Mode::Equal, &w1, me).unwrap();
        let setup = setup_at(&w1, me, Some(&plan)).into_wire();
        let routes = setup.tables.iter().find(|t| t.id.0 == router::T_ROUTE).unwrap();
        let mut flagged = 0;
        for e in &routes.initial_entries {
            let TableAction::SetEgress { port } = e.action else { panic!() };
            assert_eq!(e.id.0 & microwave::FLAG != 0, port.0 == plan.port, "switch {me} {:#x}", e.key);
            flagged += (port.0 == plan.port) as usize;
        }
        assert!(flagged > 0, "switch {me}");
    }
    // At the hub the far ASes' blocks leave on the microwave; AS1 does not.
    let routes = router::table(&w1, 52, &BTreeSet::new(), exit_rank);
    assert!(routes.iter().any(|&(a, _, p)| a == 0x0a15_0000 && p == HUB_PORT));
    assert!(routes.iter().any(|&(a, _, p)| a == 0x0a01_0000 && p == 6));
}

#[test]
fn reinstall_keeps_the_flag_with_the_port() {
    let w1 = world(5);
    let tier1 = crate::tier1::prefixes(&w1);
    let routes = router::table(&w1, 52, &BTreeSet::new(), exit_rank);
    let mut installed = Vec::new();
    let mut next = 1000;
    router::reinstall_with(&mut installed, &routes, &mut next, &tier1, Some(HUB_PORT));
    assert!(installed.iter().all(|&(id, _, _, p)| (id & microwave::FLAG != 0) == (p == HUB_PORT)));
    // The microwave fails: AS21's block moves off it and loses the flag.
    let down = BTreeSet::from([(52, HUB_PORT)]);
    let routes = router::table(&w1, 52, &down, exit_rank);
    router::reinstall_with(&mut installed, &routes, &mut next, &tier1, Some(HUB_PORT));
    assert!(installed.iter().all(|&(id, _, _, p)| (id & microwave::FLAG != 0) == (p == HUB_PORT)));
    assert!(!installed.iter().any(|&(_, _, _, p)| p == HUB_PORT));
}
