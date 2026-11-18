//! W2-EXPORT-001: actual compiled policy, settled on a full-ring topology.
//! Run make program first; A4_SWITCH_WASM may select a different artifact.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    a4::{self, Agreement, policy::{Policy, WasmPolicy}},
    sim::Simulator,
    world::World,
};
use std::{collections::BTreeMap, path::PathBuf};

fn fixture() -> World {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut text = std::fs::read_to_string(root.join("worlds/practice/full.toml")).unwrap();
    // 123455's ordinary cross-ring link, landing beside our W2 east hub.
    text.push_str("\n[[switch]]\nid = 195\nas_id = 19\n");
    text.push_str("\n[[link]]\na = 191\nb = 195\ncapacity_mbps = 10\nlatency_us = 22000\n");
    text.push_str("\n[[link]]\na = 195\nb = 292\ncapacity_mbps = 20\nlatency_us = 1000\n");
    let mut world = World::from_str(&text).unwrap();
    // Synthetic customer AS30 is deliberate: the saved W2 snapshot has none.
    // It makes the difference from default exports observable in both directions.
    world.a4.as_mut().unwrap().agreements = [
        ("transit", 29, 19),
        ("transit", 30, 29),
        ("peer", 29, 31),
        ("peer", 19, 20),
    ].into_iter().map(|(kind, a, b)| Agreement {
        kind: kind.into(), a, b,
        // No settlement is executed by this route-convergence test.
        program: String::new(), terms: BTreeMap::new(), max: 0.0, ..Default::default()
    }).collect();
    world
}

fn prepare(world: &World, candidate: Option<WasmPolicy>) -> Simulator {
    let mut sim = Simulator::new();
    let handles = world.build(&mut sim).unwrap();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> = BTreeMap::new();
    if let Some(policy) = candidate {
        policies.insert(29, Box::new(policy));
    }
    let routing = a4::prepare(world, &handles, &mut sim, &mut policies).unwrap();
    assert!(routing.settled && routing.failed.is_empty(), "{routing:?}");
    sim
}

fn has_path(sim: &Simulator, as_id: u32, path: &[u32]) -> bool {
    sim.a4_info[&(as_id * 10 + 1)].routes.iter().any(|r| r.as_path == path)
}

#[test]
fn w2_private_cross_ring_routes_are_usable_but_not_resold_in_either_direction() {
    let candidate = std::env::var_os("A4_SWITCH_WASM").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/switch.wasm"));
    let bytes = std::fs::read(&candidate).expect("build the candidate with make program first");
    let policy = WasmPolicy::new(&bytes).unwrap().expect("candidate must export a routing policy");
    let world = fixture();
    let baseline = prepare(&world, None);
    let private = prepare(&world, Some(policy));

    // Control: the ordinary policy really would sell the provider's routes
    // and advertise the customer's return routes across the connection.
    assert!(has_path(&baseline, 30, &[29, 19, 20]));
    assert!(has_path(&baseline, 20, &[19, 29, 30]));
    assert!(has_path(&baseline, 19, &[29, 30]));

    // Both directions of our own endpoint connectivity survive.
    assert!(has_path(&private, 29, &[19, 20]));
    assert!(has_path(&private, 20, &[19, 29]));
    assert!(has_path(&private, 19, &[29]));
    assert_eq!(private.a4_info[&291].routes, baseline.a4_info[&291].routes);

    assert!(!has_path(&private, 30, &[29, 19]));
    assert!(!has_path(&private, 30, &[29, 19, 20]));
    assert!(!has_path(&private, 19, &[29, 30]));
    assert!(!has_path(&private, 20, &[19, 29, 30]));
    // Ordinary transit elsewhere still works: customer AS30 can reach peer31.
    assert!(has_path(&private, 30, &[29, 31]));
    assert!(has_path(&private, 31, &[29, 30]));

    // Without the provider agreement even our own AS gets no AS19 route.
    let mut unsigned = world.clone();
    unsigned.a4.as_mut().unwrap().agreements.retain(|g| !(g.a == 29 && g.b == 19));
    let no_provider = prepare(&unsigned, Some(WasmPolicy::new(&bytes).unwrap().unwrap()));
    assert!(!has_path(&no_provider, 29, &[19, 20]));
}

/// W2-EXPORT-002: RedBull's microwave cross-ring link (AS14's far switch
/// 145 beside our east hub 291), with the same synthetic customer AS30.
fn redbull_fixture() -> World {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut text = std::fs::read_to_string(root.join("worlds/practice/full.toml")).unwrap();
    text.push_str("\n[[switch]]\nid = 145\nas_id = 14\n");
    text.push_str("\n[[link]]\na = 141\nb = 145\ncapacity_mbps = 5\nlatency_us = 12000\n");
    text.push_str("\n[[link]]\na = 145\nb = 291\ncapacity_mbps = 20\nlatency_us = 1000\n");
    let mut world = World::from_str(&text).unwrap();
    world.a4.as_mut().unwrap().agreements = [
        ("transit", 29, 14),
        ("transit", 30, 29),
        ("peer", 29, 31),
        ("peer", 14, 13),
    ].into_iter().map(|(kind, a, b)| Agreement {
        kind: kind.into(), a, b,
        program: String::new(), terms: BTreeMap::new(), max: 0.0, ..Default::default()
    }).collect();
    world
}

#[test]
fn w2_redbull_routes_are_usable_but_not_resold_in_either_direction() {
    let candidate = std::env::var_os("A4_SWITCH_WASM").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/switch.wasm"));
    let bytes = std::fs::read(&candidate).expect("build the candidate with make program first");
    let policy = WasmPolicy::new(&bytes).unwrap().expect("candidate must export a routing policy");
    let world = redbull_fixture();
    let baseline = prepare(&world, None);
    let private = prepare(&world, Some(policy));

    // Control: the usual rule would resell RedBull's routes to customer AS30.
    assert!(has_path(&baseline, 30, &[29, 14, 13]));
    assert!(has_path(&baseline, 13, &[14, 29, 30]));
    assert!(has_path(&baseline, 14, &[29, 30]));

    // Our own homes/companies still use it, both ways.
    assert!(has_path(&private, 29, &[14, 13]));
    assert!(has_path(&private, 13, &[14, 29]));
    assert!(has_path(&private, 14, &[29]));

    // Nothing of AS30's crosses to or from RedBull through us.
    assert!(!has_path(&private, 30, &[29, 14]));
    assert!(!has_path(&private, 30, &[29, 14, 13]));
    assert!(!has_path(&private, 14, &[29, 30]));
    assert!(!has_path(&private, 13, &[14, 29, 30]));
    assert!(has_path(&private, 30, &[29, 31]));
}
