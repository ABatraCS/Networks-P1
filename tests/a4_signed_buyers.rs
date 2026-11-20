//! Signed transit buyers in actual WASM (examples/a4_switch/signed.txt).
//!
//! Builds a second switch with A4_SIGNED_LIST pointing at a fixture that
//! lists `w1_silent_falcons_transit` (W1 AS11), and runs the practice world
//! (W1 seat layout: we are AS5) with AS11 holding a peer file AND a transit
//! file with us, the peer file first, so the platform labels it a peer as
//! the real game did in Round 3. AS12 is an unsigned peer, AS3 a peer of
//! ours in sector 0 (not covered by the W1 AS10 swap rules).
//!
//! The control is the shipped build (empty list, `make program` first, or
//! A4_SWITCH_WASM). Optionally A4_BASE_WASM names a switch built from the
//! commit before this change: the empty-list build must then answer every
//! policy question on a grid exactly as it does.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    a4::{self, Agreement, policy::{Policy, WasmPolicy}},
    sim::Simulator,
    sim_log::{LogEvent, writer::for_each_frame},
    types::{OwnerId, SwitchId},
    wasm::WasmLimits,
    world::{Prefix, World},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use switch_program_types as wire;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const US: u32 = 5;
const BUYER: u32 = 11;
const UNSIGNED: u32 = 12;
const FAR: u32 = 3;

fn build(dir: &str, name: &str, target: &str, env: &[(&str, PathBuf)]) -> Vec<u8> {
    let dir = Path::new(ROOT).join(dir);
    let mut cmd = Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") || key == "A4_SIGNED_LIST" {
            cmd.env_remove(key);
        }
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd
        .args(["build", "--locked", "--offline", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(dir.join(target))
        .output()
        .unwrap();
    assert!(output.status.success(), "build {}: {}", dir.display(), String::from_utf8_lossy(&output.stderr));
    std::fs::read(dir.join(target).join(format!("wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
}

struct Artifacts {
    dir: PathBuf,
    programs: BTreeMap<&'static str, Vec<u8>>,
    paths: BTreeMap<&'static str, String>,
}

fn artifacts() -> &'static Artifacts {
    static A: OnceLock<Artifacts> = OnceLock::new();
    A.get_or_init(|| {
        let candidate = std::env::var_os("A4_SWITCH_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(ROOT).join("submission/switch.wasm"));
        let candidate = std::fs::read(&candidate)
            .unwrap_or_else(|e| panic!("read {}: {e}; run make program first", candidate.display()));
        let list = Path::new(ROOT).join("tests/fixtures/a4-signed/w1_silent_falcons.txt");
        let signed = build("examples/a4_switch", "a4_switch", "target/signed-test", &[("A4_SIGNED_LIST", list)]);
        assert_ne!(signed, candidate, "the fixture list must change the build");
        let dir = Path::new(ROOT).join("target/a4-signed-buyers").join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let programs = BTreeMap::from([
            ("candidate", candidate),
            ("signed", signed),
            ("starter", build("examples/a4_starter", "a4_starter", "target", &[])),
            ("tier1", build("examples/a4_tier1", "a4_tier1", "target", &[])),
            ("transit", build("examples/agreements/transit", "agreement_transit", "target", &[])),
            ("peering", build("examples/agreements/peering", "agreement_peering", "target", &[])),
        ]);
        let paths = programs
            .iter()
            .map(|(&name, bytes)| {
                let path = dir.join(format!("{name}.wasm"));
                std::fs::write(&path, bytes).unwrap();
                (name, path.to_string_lossy().into_owned())
            })
            .collect();
        Artifacts { dir, programs, paths }
    })
}

fn agreement(kind: &str, a: u32, b: u32) -> Agreement {
    Agreement {
        parties: vec![a, b],
        links: vec![(a, b, kind.into())],
        program: artifacts().paths[if kind == "peer" { "peering" } else { "transit" }].clone(),
        terms: if kind == "transit" { BTreeMap::from([("price".into(), 0.25)]) } else { BTreeMap::new() },
        caps: vec![1_000.0, 1_000.0],
        ..Default::default()
    }
}

struct Run {
    world: World,
    sim: Simulator,
    dir: PathBuf,
}

fn limits() -> WasmLimits {
    WasmLimits { fuel_per_call: 400_000_000, max_output_bytes: 1 << 20, max_table_entries: 1 << 16, ..Default::default() }
}

fn agreements() -> Vec<Agreement> {
    vec![
        // Peer file first: the kit labels a pair by its first link, so AS11
        // is a peer to us while the transit file still bills.
        agreement("peer", US, BUYER),
        agreement("transit", BUYER, US),
        agreement("peer", US, UNSIGNED),
        agreement("peer", US, FAR),
    ]
}

fn prepare(name: &str, ours: &'static str) -> Run {
    let art = artifacts();
    let mut world = World::load(Path::new(ROOT).join("worlds/practice/practice.toml")).unwrap();
    world.params.duration_ms = 2_000;
    let spec = world.a4.as_mut().unwrap();
    spec.agreements = agreements();
    spec.tier1_program = art.paths["tier1"].clone();
    let chosen: BTreeMap<u32, &'static str> =
        spec.ases.iter().map(|a| (a.id, if a.id == US { ours } else { "starter" })).collect();
    for a in &mut spec.ases {
        a.program = art.paths[chosen[&a.id]].clone();
    }
    let dir = art.dir.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let mut sim = Simulator::new();
    sim.start_logging(&dir.join("run.simlog")).unwrap();
    let handles = world.build_with_load(&mut sim, 1.0).unwrap();
    let compiled: BTreeMap<_, _> = chosen
        .values()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|n| (n, WasmPolicy::new(&art.programs[n]).unwrap().unwrap()))
        .collect();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> =
        chosen.iter().map(|(&id, n)| (id, Box::new(compiled[n].clone()) as Box<dyn Policy>)).collect();
    let routing = a4::prepare(&world, &handles, &mut sim, &mut policies).unwrap();
    assert!(routing.settled && routing.failed.is_empty(), "{routing:?}");
    for (&id, n) in &chosen {
        sim.install_program(OwnerId::new(id), &art.programs[n], limits()).unwrap();
    }
    sim.install_program(OwnerId::new(world.a4.as_ref().unwrap().tier1_as), &art.programs["tier1"], limits()).unwrap();
    for s in &world.switches {
        sim.schedule_controller_timer(SwitchId::new(s.id), Duration::ZERO);
    }
    Run { world, sim, dir }
}

fn finish(mut run: Run) -> (Run, Vec<a4::Settled>) {
    run.sim.run_until(Duration::from_millis(run.world.params.duration_ms));
    run.sim.log = None;
    let modules = ["peering", "transit"]
        .into_iter()
        .map(|n| (artifacts().paths[n].clone(), artifacts().programs[n].clone()))
        .collect();
    let settled = a4::settle_all(&run.world, &run.sim, None, run.world.params.duration_ms, &modules);
    assert!(settled.iter().all(|s| s.error.is_none()), "{settled:?}");
    (run, settled)
}

fn offered(run: &Run, as_id: u32, dest: u32, path: &[u32]) -> bool {
    let block = &run.world.a4.as_ref().unwrap().ases.iter().find(|a| a.id == dest).unwrap().blocks[0];
    let p = Prefix::parse(&block.prefix).unwrap();
    run.sim.a4_info[&(as_id * 10 + 1)].routes.iter().any(|r| r.addr == p.addr && r.len == p.len && r.as_path == path)
}

fn delivered(run: &Run, wanted: &[u32]) -> u64 {
    let owner: BTreeMap<_, _> = run.world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    let mut paths: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
    let mut count = 0;
    for_each_frame(&run.dir.join("run.simlog"), |frame| match frame.event {
        LogEvent::PacketIngress { switch, packet, .. } => {
            let p = paths.entry(packet.id).or_default();
            if p.last() != Some(&owner[&switch]) {
                p.push(owner[&switch]);
            }
        }
        LogEvent::PacketDelivered { packet_id, .. } => {
            if paths.remove(&packet_id).is_some_and(|p| p == wanted) {
                count += 1;
            }
        }
        LogEvent::PacketDropped { packet_id, .. } | LogEvent::PacketPunted { packet_id, .. } => {
            paths.remove(&packet_id);
        }
        _ => {}
    })
    .unwrap();
    count
}

fn buyer_pays(settled: &[a4::Settled]) -> f64 {
    settled.iter().find(|s| s.parties == [BUYER, US]).unwrap().pay[0]
}

#[test]
fn peer_labelled_signed_buyer_reaches_a_far_peer_through_us_and_back() {
    let run = prepare("signed", "signed");
    // Routes: the buyer gets our peer's route, the peer gets the buyer's.
    assert!(offered(&run, BUYER, FAR, &[US, FAR]));
    assert!(offered(&run, FAR, BUYER, &[US, BUYER]));
    // The unsigned peer gets no transit; like any peer it does hear the
    // buyer's route, as it would a customer's (the buyer pays for those Mb).
    assert!(!offered(&run, UNSIGNED, FAR, &[US, FAR]));
    assert!(offered(&run, UNSIGNED, BUYER, &[US, BUYER]));
    let (run, settled) = finish(run);
    let forward = delivered(&run, &[BUYER, US, FAR]);
    let back = delivered(&run, &[FAR, US, BUYER]);
    eprintln!("signed: AS11->AS5->AS3 {forward}, AS3->AS5->AS11 {back}, AS12->AS5->AS3 {}",
              delivered(&run, &[UNSIGNED, US, FAR]));
    assert!(forward >= 5, "buyer traffic must cross us to the far peer");
    assert!(back >= 5, "return traffic must come back through us");
    assert_eq!(delivered(&run, &[UNSIGNED, US, FAR]), 0);
    let paid = buyer_pays(&settled);
    eprintln!("signed: AS11 pays AS5 {paid}");
    assert!(paid > 0.0, "the transit file bills the buyer");
}

#[test]
fn same_world_with_the_empty_list_carries_nothing_for_the_peer_labelled_buyer() {
    let run = prepare("control", "candidate");
    assert!(!offered(&run, BUYER, FAR, &[US, FAR]));
    assert!(!offered(&run, FAR, BUYER, &[US, BUYER]));
    assert!(!offered(&run, UNSIGNED, FAR, &[US, FAR]));
    let (run, _) = finish(run);
    let forward = delivered(&run, &[BUYER, US, FAR]);
    let back = delivered(&run, &[FAR, US, BUYER]);
    eprintln!("control: AS11->AS5->AS3 {forward}, AS3->AS5->AS11 {back}");
    assert_eq!(forward, 0);
    assert_eq!(back, 0);
    assert_eq!(delivered(&run, &[UNSIGNED, US, FAR]), 0);
}

/// Empty-list build vs the switch built from the commit before this change,
/// on the actual WASM policy exports. Skipped unless A4_BASE_WASM is set.
#[test]
fn empty_list_wasm_answers_like_the_base_wasm() {
    let Some(base) = std::env::var_os("A4_BASE_WASM") else {
        eprintln!("A4_BASE_WASM not set: skipped");
        return;
    };
    let mut base = WasmPolicy::new(&std::fs::read(base).unwrap()).unwrap().unwrap();
    let mut new = WasmPolicy::new(&artifacts().programs["candidate"]).unwrap().unwrap();
    let ns = [1u32, 3, 9, 10, 11, 14, 18, 19, 25, 27, 28, 30];
    let mut n_ann = 0;
    for as_id in [5u32, 13, 29] {
        for &n in &ns {
            for rel in [wire::A4_OWN, wire::A4_CUSTOMER, wire::A4_PEER, wire::A4_PROVIDER] {
                for far in [None, Some(20u32)] {
                    let (dest, path, neighbour) = match (rel, far) {
                        (wire::A4_OWN, None) => (as_id, vec![], as_id),
                        (wire::A4_OWN, Some(_)) => continue,
                        (_, None) => (n, vec![n], n),
                        (_, Some(d)) => (d, vec![n, d], n),
                    };
                    for &to in &ns {
                        if to == dest || path.contains(&to) {
                            continue;
                        }
                        for to_rel in [wire::A4_CUSTOMER, wire::A4_PEER, wire::A4_PROVIDER] {
                            let input = wire::AnnounceInputW {
                                as_id, dest, route: wire::PolicyRouteW { neighbour, rel, as_path: path.clone() }, to, to_rel,
                            };
                            assert_eq!(new.announce(&input).unwrap(), base.announce(&input).unwrap(), "{input:?}");
                            n_ann += 1;
                        }
                    }
                }
            }
        }
        for &a in &ns {
            for &b in &ns {
                for (ra, rb) in [(wire::A4_PEER, wire::A4_CUSTOMER), (wire::A4_PROVIDER, wire::A4_PEER), (wire::A4_PEER, wire::A4_PEER)] {
                    let input = wire::RankInputW {
                        as_id,
                        dest: 20,
                        routes: vec![
                            wire::PolicyRouteW { neighbour: a, rel: ra, as_path: vec![a, 20] },
                            wire::PolicyRouteW { neighbour: b, rel: rb, as_path: vec![b, 7, 20] },
                            wire::PolicyRouteW { neighbour: 100, rel: wire::A4_TIER1, as_path: vec![100, 20] },
                        ],
                    };
                    assert_eq!(new.rank(&input).unwrap(), base.rank(&input).unwrap(), "{input:?}");
                }
            }
        }
    }
    eprintln!("compared {n_ann} announce questions with the base wasm");
}
