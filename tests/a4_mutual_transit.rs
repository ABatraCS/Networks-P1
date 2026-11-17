//! Mutual transit (examples/agreements/mutual_transit): the deal's bytes,
//! its sender-pays settlement on the built wasm, and that both sides really
//! get transit once our switch announces everything to the partner.
#![cfg(feature = "wasm")]

use std::{collections::BTreeMap, path::PathBuf};
use competitive_net_sim::{
    a4::{self, deal::Deal, policy::{Policy, WasmPolicy}, settle::{self, SettleLimits}},
    sim::Simulator, world::World,
};
use switch_program_types::ReadingW;

fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }

/// Build a crate under `examples/` to wasm with extra build-time env, in its
/// own target dir so differently configured builds never mix.
fn build(dir: &str, artifact: &str, env: &[(&str, &str)], target: &str) -> Vec<u8> {
    let dir = root().join("examples").join(dir);
    let target = dir.join("target").join(target);
    let mut cmd = std::process::Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") || key.starts_with("A4_") { cmd.env_remove(key); }
    }
    cmd.envs(env.iter().copied());
    assert!(cmd.args(["build", "--offline", "--locked", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path").arg(dir.join("Cargo.toml"))
        .arg("--target-dir").arg(&target)
        .status().unwrap().success());
    std::fs::read(target.join("wasm32-unknown-unknown/release").join(artifact)).unwrap()
}

fn agreement() -> Vec<u8> {
    build("agreements/mutual_transit", "agreement_mutual_transit.wasm", &[], "test")
}

#[test]
fn deal_lists_transit_both_ways_with_its_terms() {
    let m = agreement();
    let d = Deal::read(&m).unwrap();
    assert_eq!(d.parties, ["AAA", "BBB"]);
    assert_eq!(d.links, [
        ("AAA".into(), "BBB".into(), "transit".into()),
        ("BBB".into(), "AAA".into(), "transit".into()),
    ]);
    assert_eq!((d.world, d.cap, d.rounds), (1, 60, 2));
    assert_eq!(d.terms.iter().map(|t| (t.0.as_str(), t.3)).collect::<Vec<_>>(),
               [("price", 300_000), ("min_on_time", 900_000), ("refund", 10_000_000), ("min_mb", 5_000_000)]);
    assert_eq!(settle::abi(&m).unwrap(), 2);
    assert!(m.len() <= 1_048_576); // rules.json settlement_program.max_wasm_bytes
    let engine = wasmtime::Engine::default();
    assert_eq!(wasmtime::Module::new(&engine, &m).unwrap().imports().count(), 0);
}

/// A reading from `from` to `to`, class Web: `bytes` crossed, `on_time` of
/// them on time, the rest lost, `returned` (all on time) of them backup.
fn row(from: u32, to: u32, bytes: u64, on_time: u64, returned: u64) -> ReadingW {
    ReadingW { from, to, class: 1, bytes, on_time, lost: bytes - on_time,
        returned, returned_on_time: returned, ..Default::default() }
}

const MB: u64 = 125_000;

#[test]
fn sender_pays_for_on_time_mb_netted_refunded_and_capped() {
    let m = agreement();
    let d = Deal::read(&m).unwrap();
    // Parties: AS 1 (party 0), AS 3 (party 1). $0.30 per Mb, $10 refund
    // below 90% on time once at least 5 Mb was handed over, $60 cap.
    let cases: &[(&str, Vec<ReadingW>, f64)] = &[
        ("nothing crossed", vec![], 0.0),
        ("equal both ways nets to zero", vec![row(1, 3, 10 * MB, 10 * MB, 0), row(3, 1, 10 * MB, 10 * MB, 0)], 0.0),
        ("1 sends 10 Mb", vec![row(1, 3, 10 * MB, 10 * MB, 0)], 3.0),
        ("3 sends 20 Mb", vec![row(3, 1, 20 * MB, 20 * MB, 0)], -6.0),
        ("asymmetric nets", vec![row(1, 3, 30 * MB, 30 * MB, 0), row(3, 1, 10 * MB, 10 * MB, 0)], 6.0),
        // 3 lost everything 1 handed it: 1 pays nothing, 3 refunds $10.
        ("carrier fails to deliver", vec![row(1, 3, 10 * MB, 0, 0)], -10.0),
        // 85% on time: 1 pays 8.5 Mb x $0.30 = $2.55, less the $10 refund.
        ("just under min_on_time", vec![row(1, 3, 20 * MB, 17 * MB, 0)], 5.1 - 10.0),
        ("90% on time, no refund", vec![row(1, 3, 20 * MB, 18 * MB, 0)], 5.4),
        ("under min_mb, no refund", vec![row(1, 3, 4 * MB, 0, 0)], 0.0),
        // Bytes that came straight back into AS 1 are backup, not transit.
        ("returned traffic not billed", vec![row(1, 3, 10 * MB, 10 * MB, 10 * MB)], 0.0),
        ("cap on party 0", vec![row(1, 3, 1_000 * MB, 1_000 * MB, 0)], 60.0),
        ("cap on party 1", vec![row(3, 1, 1_000 * MB, 1_000 * MB, 0)], -60.0),
        ("no overflow", vec![row(1, 3, u64::MAX, u64::MAX, 0), row(1, 3, u64::MAX, u64::MAX, 0)], 60.0),
        // Rows between other ASes never count.
        ("third parties ignored", vec![row(2, 3, 10 * MB, 10 * MB, 0), row(1, 2, 10 * MB, 10 * MB, 0)], 0.0),
    ];
    for (name, rows, expected) in cases {
        let mut input = d.agreement(&[1, 3]).input(5000, 10000, rows.clone(), vec![]);
        input.state = vec![7];
        let (pay, state) = settle::settle(&m, &input, &[60.0, 60.0], &SettleLimits::default()).unwrap();
        assert!((pay[0] - expected).abs() < 1e-6 && (pay[1] + expected).abs() < 1e-6, "{name}: {pay:?}, expected {expected}");
        assert_eq!(state, input.state, "{name}: memory is kept, unused");
    }
}

/// AS 1's route table as its switches see it: the AS paths offered.
fn paths(sim: &Simulator, as_id: u32) -> Vec<Vec<u32>> {
    sim.a4_info[&(as_id * 10 + 1)].routes.iter().map(|r| r.as_path.clone()).collect()
}

/// Practice world: AS 1 peers with AS 2, AS 3 with AS 4, and AS 1 and AS 3
/// hold mutual transit (AS 1 listed first). AS 1 runs `ours`, the rest the
/// starter. Returns the prepared simulator.
fn routes(ours: &[u8], starter: &[u8], deal: &Deal, with_mutual: bool) -> Simulator {
    let mut w = World::load(&root().join("worlds/practice/practice.toml")).unwrap();
    let spec = w.a4.as_mut().unwrap();
    spec.agreements.clear();
    for (a, b) in [(1, 2), (3, 4)] {
        spec.agreements.push(a4::Agreement { kind: "peer".into(), a, b, ..Default::default() });
    }
    if with_mutual {
        spec.agreements.push(deal.agreement(&[1, 3]));
    }
    let spec = w.a4.as_ref().unwrap();
    let mut sim = Simulator::new();
    let h = w.build_with_load(&mut sim, 1.0).unwrap();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> = BTreeMap::new();
    for a in &spec.ases {
        let code = if a.id == 1 { ours } else { starter };
        policies.insert(a.id, Box::new(WasmPolicy::new(code).unwrap().unwrap()));
    }
    let routing = a4::prepare(&w, &h, &mut sim, &mut policies).unwrap();
    assert!(routing.settled && routing.failed.is_empty(), "{routing:?}");
    sim
}

#[test]
fn both_sides_get_transit_only_when_our_switch_announces_to_the_partner() {
    let deal = Deal::read(&agreement()).unwrap();
    let starter = build("a4_starter", "a4_starter.wasm", &[], "test");
    let plain = build("a4_switch", "a4_switch.wasm", &[], "test");
    let mutual = build("a4_switch", "a4_switch.wasm", &[("A4_MUTUAL_TRANSIT", "1:3")], "test-mutual-1-3");

    // Without the deal neither reaches the other's peer except by the Tier-1.
    let none = routes(&plain, &starter, &deal, false);
    assert!(!paths(&none, 1).contains(&vec![3, 4]));
    assert!(!paths(&none, 3).contains(&vec![1, 2]));

    // The first link labels AS 3 our provider: AS 3 (usual rule) gives us
    // its peer AS 4, but our default build gives AS 3 only our own routes.
    let one_way = routes(&plain, &starter, &deal, true);
    assert!(paths(&one_way, 1).contains(&vec![3, 4]), "AS 1 should reach AS 4 through AS 3");
    assert!(!paths(&one_way, 3).contains(&vec![1, 2]), "default build must not export peers to the partner");
    assert!(paths(&one_way, 3).contains(&vec![1]));

    // With AS 3 listed as our mutual transit partner, AS 3 also reaches AS 2.
    let both = routes(&mutual, &starter, &deal, true);
    assert!(paths(&both, 1).contains(&vec![3, 4]));
    assert!(paths(&both, 3).contains(&vec![1, 2]), "AS 3 should reach AS 2 through AS 1");
    // We still do not resell AS 3's routes to our peer AS 2.
    assert!(!paths(&both, 2).iter().any(|p| p.starts_with(&[1, 3])), "{:?}", paths(&both, 2));
}

#[test]
fn the_mutual_build_exports_to_the_partner_only() {
    let mutual = build("a4_switch", "a4_switch.wasm", &[("A4_MUTUAL_TRANSIT", "1:3")], "test-mutual-1-3");
    let mut policy = WasmPolicy::new(&mutual).unwrap().unwrap();
    use switch_program_types::{AnnounceInputW, PolicyRouteW, A4_PEER, A4_PROVIDER};
    let peer_route = PolicyRouteW { neighbour: 2, rel: A4_PEER, as_path: vec![2] };
    let ask = |policy: &mut WasmPolicy, as_id: u32, to: u32, to_rel: u8| {
        policy.announce(&AnnounceInputW { as_id, dest: 2, route: peer_route.clone(), to, to_rel }).unwrap()
    };
    assert!(ask(&mut policy, 1, 3, A4_PROVIDER), "partner hears our peer route");
    assert!(!ask(&mut policy, 1, 4, A4_PROVIDER), "another provider does not");
    assert!(!ask(&mut policy, 1, 5, A4_PEER), "a peer does not");
    assert!(!ask(&mut policy, 3, 1, A4_PROVIDER), "the pair is one direction: our_as:partner");
}

