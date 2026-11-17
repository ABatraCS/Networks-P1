//! Check the shipped agreement bytes, first-match routing, and actual failover.
#![cfg(feature = "wasm")]

use std::{collections::BTreeMap, path::PathBuf, time::Duration};
use competitive_net_sim::{
    a4::{self, deal::Deal, policy::{Policy, WasmPolicy}, settle::{self, SettleLimits}},
    sim::Simulator, types::{OwnerId, SwitchId}, wasm::WasmLimits, world::World,
};
use switch_program_types::{ReadingW, A4_BACKUP};

const OFFERS: &[(u32, &str, &str)] = &[
    (1, "network", "network"), (1, "stray_lanterns", "Stray Lanterns"),
    (2, "bevo_baddies", "bevo_baddies"), (2, "burst_lanterns", "Burst Lanterns"),
    (3, "jknetwork", "jknetwork"), (3, "stray_otters", "Stray Otters"),
    (4, "anycast_owls", "Anycast Owls"), (4, "boneless", "boneless"),
];

fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }
fn module(world: u32, slug: &str) -> Vec<u8> {
    std::fs::read(root().join(format!("submission/backup_ordered/backup_ordered_w{world}_{slug}.wasm")))
        .expect("run python3 examples/agreements/backup_ordered/build.py first")
}

#[test]
fn all_eight_embedded_deals_match_the_requested_order_and_terms() {
    let engine = wasmtime::Engine::default();
    for &(world, slug, partner) in OFFERS {
        let m = module(world, slug);
        let d = Deal::read(&m).unwrap();
        assert_eq!(d.world, world);
        assert_eq!(d.parties, ["JalebiStreet", partner]);
        assert_eq!(d.links, [
            ("JalebiStreet".into(), partner.into(), "backup".into()),
            (partner.into(), "JalebiStreet".into(), "backup".into()),
        ]);
        assert_eq!((d.cap, d.rounds), (40, 3));
        assert_eq!(d.terms.iter().map(|t| (t.0.as_str(), t.3)).collect::<Vec<_>>(),
                   [("fee", 1_000_000), ("price", 100_000)]);
        assert_eq!(settle::abi(&m).unwrap(), 2);
        assert!(m.len() <= 1_048_576); // rules.json settlement_program.max_wasm_bytes
        assert_eq!(wasmtime::Module::new(&engine, &m).unwrap().imports().count(), 0);
    }
}

#[test]
fn actual_wasms_net_fees_bill_only_returned_on_time_and_cap_either_payer() {
    for &(world, slug, _) in OFFERS {
        let m = module(world, slug);
        let d = Deal::read(&m).unwrap();
        // 125,000 bytes = 1 Mb; $0.10 per Mb. Exercise both directions,
        // cancellation, the platform cap, and counts far beyond one round.
        for (ours, theirs, expected) in [
            (0, 0, 0.0), (1_250_000, 0, 1.0), (0, 2_500_000, -2.0),
            (1_250_000, 1_250_000, 0.0), (75_000_000, 0, 40.0),
            (0, 75_000_000, -40.0), (u64::MAX, 0, 40.0),
            (u64::MAX, u64::MAX, 0.0),
        ] {
            let rows = vec![
                ReadingW { from: 1, to: 3, class: 1, bytes: ours,
                    returned: ours, returned_on_time: ours, ..Default::default() },
                ReadingW { from: 3, to: 1, class: 3, bytes: theirs,
                    returned: theirs, returned_on_time: theirs, ..Default::default() },
                // Ordinary peering, late returned traffic, and third-party rows
                // must not inflate the price.
                ReadingW { from: 1, to: 3, class: 2, bytes: 9_000_000,
                    on_time: 8_000_000, returned: 1_000_000, ..Default::default() },
                ReadingW { from: 2, to: 3, returned_on_time: 9_000_000, ..Default::default() },
            ];
            let mut input = d.agreement(&[1, 3]).input(5000, 10000, rows, vec![]);
            input.state = vec![42];
            input.rounds_run = 2;
            let (pay, state) = settle::settle(&m, &input, &[40.0, 40.0], &SettleLimits::default()).unwrap();
            assert_eq!(pay, [expected, -expected], "{slug}: {ours}/{theirs}");
            assert_eq!(state, input.state);
        }
    }
}

fn switch_program(name: &str) -> Vec<u8> {
    let dir = root().join(format!("examples/{name}"));
    let mut build = std::process::Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") { build.env_remove(key); }
    }
    assert!(build.args(["build", "--offline", "--locked", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path").arg(dir.join("Cargo.toml"))
        .arg("--target-dir").arg(dir.join("target"))
        .status().unwrap().success());
    std::fs::read(root().join(format!("examples/{name}/target/wasm32-unknown-unknown/release/{name}.wasm")))
        .expect("read built switch fixture")
}

#[test]
fn first_link_wins_and_only_its_buyer_gets_working_failover() {
    let candidate = switch_program("a4_switch");
    let starter = switch_program("a4_starter");
    let tier1 = switch_program("a4_tier1");
    let d = Deal::read(&module(2, "burst_lanterns")).unwrap();
    // Same supplied practice world and packet stream in all cases. Two
    // capable switches are used locally; no claim about an opponent's code.
    for (reverse, earlier_reverse, expected_buyer) in [(false, false, 1), (true, false, 3), (false, true, 3)] {
        let mut w = World::load(&root().join("worlds/practice/practice.toml")).unwrap();
        let spec = w.a4.as_mut().unwrap();
        spec.agreements.clear();
        let mut agreement = d.agreement(&[1, 3]);
        if reverse { agreement.links.reverse(); }
        if earlier_reverse {
            let mut earlier = d.agreement(&[1, 3]);
            earlier.links = vec![(3, 1, "backup".into())];
            spec.agreements.push(earlier);
        }
        spec.agreements.push(agreement);
        // Existing peering coexists with backup and must remain ordinary peering.
        spec.agreements.push(a4::Agreement {
            kind: "peer".into(), a: 1, b: 3, ..Default::default()
        });
        let spec = w.a4.as_ref().unwrap();
        let mut sim = Simulator::new();
        let h = w.build_with_load(&mut sim, 1.0).unwrap();
        let mut policies: BTreeMap<u32, Box<dyn Policy>> = BTreeMap::new();
        for a in &spec.ases {
            let code = if [1, 3].contains(&a.id) { &candidate } else { &starter };
            policies.insert(a.id, Box::new(WasmPolicy::new(code).unwrap().unwrap()));
        }
        let routing = a4::prepare(&w, &h, &mut sim, &mut policies).unwrap();
        assert!(routing.settled && routing.failed.is_empty());
        for me in [1, 3] {
            let info = &sim.a4_info[&(10 * me + 1)];
            assert_eq!(info.routes.iter().any(|r| r.rel == A4_BACKUP), me == expected_buyer);
        }
        let limits = WasmLimits { fuel_per_call: 400_000_000,
            max_output_bytes: 1 << 20, max_table_entries: 1 << 16, ..Default::default() };
        for a in &spec.ases {
            let code = if [1, 3].contains(&a.id) { &candidate } else { &starter };
            sim.install_program(OwnerId::new(a.id), code, limits.clone()).unwrap();
        }
        sim.install_program(OwnerId::new(spec.tier1_as), &tier1, limits).unwrap();
        let mut ids: Vec<_> = w.switches.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        for id in ids { sim.schedule_controller_timer(SwitchId::new(id), Duration::ZERO); }
        sim.run_until(Duration::from_secs(2));
        sim.fail_link(h.links[&(11, 12)]);
        sim.run_until(Duration::from_secs(4));
        sim.restore_link(h.links[&(11, 12)]);
        sim.run_until(Duration::from_secs(5));
        sim.fail_link(h.links[&(31, 32)]);
        sim.run_until(Duration::from_secs(7));
        let returned_on_time = |from, to| -> u64 {
            sim.a4_meter.as_ref().unwrap().readings.iter()
                .filter(|((a, b, _, _), _)| *a == from && *b == to)
                .map(|(_, r)| r.returned_on_time).sum()
        };
        let ours = returned_on_time(1, 3);
        let theirs = returned_on_time(3, 1);
        println!("reverse={reverse}, earlier_reverse={earlier_reverse}: on-time returned bytes ours={ours}, theirs={theirs}");
        if expected_buyer == 1 { assert!(ours > 0); assert_eq!(theirs, 0); }
        else { assert_eq!(ours, 0); assert!(theirs > 0); }
        assert!(sim.switches.values().all(|s| s.controller.failure().is_none()));
    }
}
