//! Real-WASM transit and mixed-neighbour regressions on the supplied practice
//! world. Run `make program` first; optionally set A4_SWITCH_WASM. The candidate
//! is snapshotted once, so parallel work cannot replace it during a test run.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    a4::{
        self, Agreement,
        policy::{Policy, WasmPolicy},
    },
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

struct Artifacts {
    dir: PathBuf,
    programs: BTreeMap<&'static str, Vec<u8>>,
    paths: BTreeMap<&'static str, String>,
}

fn build(dir: &str, name: &str) -> Vec<u8> {
    let dir = Path::new(ROOT).join(dir);
    let mut cmd = Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") {
            cmd.env_remove(key);
        }
    }
    let output = cmd
        .args([
            "build",
            "--locked",
            "--offline",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(dir.join("target"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "fixture build {}: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read(dir.join(format!("target/wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
}

fn artifacts() -> &'static Artifacts {
    static ARTIFACTS: OnceLock<Artifacts> = OnceLock::new();
    ARTIFACTS.get_or_init(|| {
        let candidate = std::env::var_os("A4_SWITCH_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(ROOT).join("submission/switch.wasm"));
        let candidate = std::fs::read(&candidate).unwrap_or_else(|e| {
            panic!(
                "read candidate {}: {e}; run make program first",
                candidate.display()
            )
        });
        let dir = Path::new(ROOT)
            .join("target/a4-transit-realistic")
            .join(format!(
                "{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        // A process ID can be reused (especially by the command sandbox).
        // Never overwrite evidence from an earlier build with the same PID.
        std::fs::create_dir(&dir).unwrap();
        let programs = BTreeMap::from([
            ("candidate", candidate),
            ("starter", build("examples/a4_starter", "a4_starter")),
            ("tier1", build("examples/a4_tier1", "a4_tier1")),
            (
                "peer",
                build("tests/fixtures/a4-transit/peer", "a4_transit_peer_fixture"),
            ),
            (
                "transit",
                build("examples/agreements/transit", "agreement_transit"),
            ),
            (
                "peering",
                build("examples/agreements/peering", "agreement_peering"),
            ),
        ]);
        let paths = programs
            .iter()
            .map(|(&name, bytes)| {
                let path = dir.join(format!("{name}.wasm"));
                std::fs::write(&path, bytes).unwrap();
                (name, path.to_string_lossy().into_owned())
            })
            .collect();
        Artifacts {
            dir,
            programs,
            paths,
        }
    })
}

fn agreement(kind: &str, a: u32, b: u32) -> Agreement {
    Agreement {
        parties: vec![a, b],
        links: vec![(a, b, kind.into())],
        program: artifacts().paths[if kind == "peer" { "peering" } else { "transit" }].clone(),
        terms: if kind == "transit" {
            BTreeMap::from([("price".into(), 0.25)])
        } else {
            BTreeMap::new()
        },
        caps: vec![1_000.0, 1_000.0],
        ..Default::default()
    }
}

struct Run {
    world: World,
    sim: Simulator,
    dir: PathBuf,
}

fn prepare(
    name: &str,
    overrides: &[(u32, &'static str)],
    agreements: Vec<Agreement>,
    load: f64,
) -> Run {
    let artifact = artifacts();
    let mut world = World::load(Path::new(ROOT).join("worlds/practice/practice.toml")).unwrap();
    world.params.duration_ms = 2_000;
    let spec = world.a4.as_mut().unwrap();
    spec.agreements = agreements;
    spec.tier1_program = artifact.paths["tier1"].clone();
    let mut chosen: BTreeMap<u32, &'static str> =
        spec.ases.iter().map(|a| (a.id, "starter")).collect();
    chosen.extend(overrides.iter().copied());
    for a in &mut spec.ases {
        a.program = artifact.paths[chosen[&a.id]].clone();
    }
    let dir = artifact.dir.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("world.toml"), toml::to_string(&world).unwrap()).unwrap();
    std::fs::write(dir.join("load.txt"), format!("{load}\n")).unwrap();
    let mut sim = Simulator::new();
    sim.start_logging(&dir.join("run.simlog")).unwrap();
    let handles = world.build_with_load(&mut sim, load).unwrap();
    // Compile each kind once, but policies still instantiate fresh WASM calls.
    let compiled: BTreeMap<_, _> = chosen
        .values()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|name| {
            (
                name,
                WasmPolicy::new(&artifact.programs[name]).unwrap().unwrap(),
            )
        })
        .collect();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> = chosen
        .iter()
        .map(|(&id, name)| (id, Box::new(compiled[name].clone()) as Box<dyn Policy>))
        .collect();
    let routing = a4::prepare(&world, &handles, &mut sim, &mut policies).unwrap();
    assert!(routing.settled && routing.failed.is_empty(), "{routing:?}");
    std::fs::write(
        dir.join("a4-inputs.json"),
        serde_json::to_vec_pretty(&sim.a4_info).unwrap(),
    )
    .unwrap();
    for (&id, name) in &chosen {
        sim.install_program(OwnerId::new(id), &artifact.programs[name], limits())
            .unwrap();
    }
    sim.install_program(
        OwnerId::new(world.a4.as_ref().unwrap().tier1_as),
        &artifact.programs["tier1"],
        limits(),
    )
    .unwrap();
    for switch in &world.switches {
        sim.schedule_controller_timer(SwitchId::new(switch.id), Duration::ZERO);
    }
    Run { world, sim, dir }
}

fn limits() -> WasmLimits {
    WasmLimits {
        fuel_per_call: 400_000_000,
        max_output_bytes: 1 << 20,
        max_table_entries: 1 << 16,
        ..Default::default()
    }
}

fn finish(mut run: Run) -> (Run, Vec<a4::Settled>, Vec<wire::SettleInput2W>) {
    run.sim
        .run_until(Duration::from_millis(run.world.params.duration_ms));
    run.sim.log = None;
    let stopped: Vec<_> = run
        .sim
        .switches
        .iter()
        .filter_map(|(s, v)| v.controller.failure().map(|f| (s, f)))
        .collect();
    assert!(stopped.is_empty(), "stopped controllers: {stopped:?}");
    let modules = ["peering", "transit"]
        .into_iter()
        .map(|name| {
            (
                artifacts().paths[name].clone(),
                artifacts().programs[name].clone(),
            )
        })
        .collect();
    let inputs = a4::settle_inputs(&run.world, &run.sim, None, run.world.params.duration_ms);
    let settled = a4::settle_all(
        &run.world,
        &run.sim,
        None,
        run.world.params.duration_ms,
        &modules,
    );
    assert!(settled.iter().all(|s| s.error.is_none()), "{settled:?}");
    let statements = a4::statement(&run.world, &run.sim, &settled);
    std::fs::write(
        run.dir.join("statements.json"),
        serde_json::to_vec_pretty(&statements).unwrap(),
    )
    .unwrap();
    std::fs::write(
        run.dir.join("settlement-inputs.json"),
        serde_json::to_vec_pretty(&inputs).unwrap(),
    )
    .unwrap();
    std::fs::write(
        run.dir.join("settlements.json"),
        serde_json::to_vec_pretty(&settled).unwrap(),
    )
    .unwrap();
    (run, settled, inputs)
}

fn path_offered(run: &Run, as_id: u32, dest: u32, path: &[u32]) -> bool {
    let block = &run
        .world
        .a4
        .as_ref()
        .unwrap()
        .ases
        .iter()
        .find(|a| a.id == dest)
        .unwrap()
        .blocks[0];
    let prefix = Prefix::parse(&block.prefix).unwrap();
    run.sim.a4_info[&(as_id * 10 + 1)]
        .routes
        .iter()
        .any(|r| r.addr == prefix.addr && r.len == prefix.len && r.as_path == path)
}

fn delivered_path_count(run: &Run, wanted: &[u32]) -> u64 {
    let owner: BTreeMap<_, _> = run.world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    let mut paths: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
    let mut count = 0;
    for_each_frame(&run.dir.join("run.simlog"), |frame| match frame.event {
        LogEvent::PacketIngress { switch, packet, .. } => {
            let p = paths.entry(packet.id).or_default();
            let as_id = owner[&switch];
            if p.last() != Some(&as_id) {
                p.push(as_id);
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

fn assert_transit_payment(
    settled: &[a4::Settled],
    inputs: &[wire::SettleInput2W],
    customer: u32,
    provider: u32,
    cap: f64,
) {
    let i = inputs
        .iter()
        .find(|i| i.parties == [customer, provider])
        .unwrap();
    let up: u64 = i
        .readings
        .iter()
        .filter(|r| r.from == customer)
        .map(|r| r.bytes)
        .sum();
    let down: u64 = i
        .readings
        .iter()
        .filter(|r| r.from == provider)
        .map(|r| r.bytes)
        .sum();
    assert!(
        up > 0 && down > 0,
        "must exercise metered traffic in both directions"
    );
    let expected = ((up + down) as f64 * 8.0 / 1e6 * 0.25).min(cap);
    let paid = settled
        .iter()
        .find(|s| s.parties == [customer, provider])
        .unwrap()
        .pay[0];
    assert!(
        (paid - expected).abs() <= 1e-6,
        "paid {paid}, expected {expected}"
    );
    assert!(paid > 0.0, "customer pays provider");
    assert!(
        settled
            .iter()
            .filter(|s| s.parties != [customer, provider])
            .all(|s| s.pay.iter().all(|p| *p == 0.0)),
        "free peers must not receive transit payments"
    );
}

#[test]
fn candidate_buys_transit_to_a_starter_providers_peer() {
    let run = prepare(
        "buyer",
        &[(1, "candidate")],
        vec![agreement("transit", 1, 3), agreement("peer", 3, 5)],
        1.0,
    );
    assert!(path_offered(&run, 1, 5, &[3, 5]));
    assert!(path_offered(&run, 5, 1, &[3, 1]));
    // Unconnected far AS 9 is available only through the Tier-1 default.
    assert!(!path_offered(&run, 1, 9, &[3, 9]));
    let (run, settled, inputs) = finish(run);
    assert!(
        delivered_path_count(&run, &[1, 3, 5]) >= 5,
        "buyer data must actually traverse the provider and its peer"
    );
    assert!(delivered_path_count(&run, &[5, 3, 1]) >= 5);
    assert_transit_payment(&settled, &inputs, 1, 3, 1000.0);
}

#[test]
fn candidate_sells_transit_with_a_mix_of_customer_peer_and_unsigned_neighbours() {
    let mut transit = agreement("transit", 1, 3);
    transit.caps = vec![2.0, 2.0];
    let run = prepare(
        "seller-capped",
        &[(3, "candidate"), (5, "candidate")],
        vec![transit, agreement("peer", 3, 5), agreement("peer", 3, 2)],
        1.5,
    );
    assert!(path_offered(&run, 1, 5, &[3, 5]));
    assert!(path_offered(&run, 5, 1, &[3, 1]));
    assert!(
        !path_offered(&run, 2, 5, &[3, 5]),
        "a provider's two peers must not receive one another's routes"
    );
    assert!(
        !path_offered(&run, 4, 1, &[3, 1]),
        "physical adjacency without an agreement must not supply a route"
    );
    let (run, settled, inputs) = finish(run);
    assert!(delivered_path_count(&run, &[1, 3, 5]) >= 5);
    assert!(delivered_path_count(&run, &[5, 3, 1]) >= 5);
    assert_transit_payment(&settled, &inputs, 1, 3, 2.0);
    assert_eq!(settled[0].pay[0], 2.0, "signed maximum caps the bill");
}

#[test]
fn w1_route_swap_carries_as10_and_sector_0_through_our_crossing() {
    // W1-EXPORT-001/002 in the practice world, which has W1's seat layout:
    // our hub 51 meets AS3/AS4 at IXP1, hub 52 meets AS10 at IXP2, and the
    // only way between them inside our AS is the crossing. AS13 buys transit
    // from AS10, so AS10 gives us its route; we must not pass it on. AS6 is
    // an ordinary peer that must see no change.
    let run = prepare(
        "w1-route-swap",
        &[(5, "candidate")],
        vec![
            agreement("peer", 5, 3),
            agreement("peer", 5, 4),
            agreement("peer", 5, 10),
            agreement("peer", 5, 6),
            agreement("transit", 13, 10),
        ],
        1.0,
    );
    let tier1 = run.world.a4.as_ref().unwrap().tier1_as;
    for sector0 in [3, 4] {
        assert!(path_offered(&run, 10, sector0, &[5, sector0]), "W1-EXPORT-001");
        // W1-EXPORT-002 (return): delete with its rule if AS10 declines.
        assert!(path_offered(&run, sector0, 10, &[5, 10]), "W1-EXPORT-002");
        assert!(!path_offered(&run, 6, sector0, &[5, sector0]));
    }
    assert!(!path_offered(&run, 6, 10, &[5, 10]));
    // Usable by us, never re-exported: AS10's sector-3 route.
    assert!(path_offered(&run, 5, 13, &[10, 13]));
    for other in [3, 4, 6] {
        assert!(!path_offered(&run, other, 13, &[5, 10, 13]));
    }
    // No agreement with AS1: nothing to swap.
    assert!(!path_offered(&run, 10, 1, &[5, 1]));
    let (run, _, _) = finish(run);
    for sector0 in [3, 4] {
        let forward = delivered_path_count(&run, &[10, 5, sector0]);
        eprintln!("delivered AS10 -> AS5 -> AS{sector0}: {forward}");
        assert!(forward >= 5, "AS10 -> AS{sector0} via us");
        assert_eq!(delivered_path_count(&run, &[10, tier1, sector0]), 0);
        // W1-EXPORT-002 (return): delete with its rule if AS10 declines.
        let back = delivered_path_count(&run, &[sector0, 5, 10]);
        eprintln!("delivered AS{sector0} -> AS5 -> AS10: {back}");
        assert!(back >= 5, "AS{sector0} -> AS10 via us");
        assert_eq!(delivered_path_count(&run, &[sector0, tier1, 10]), 0);
    }
    assert_eq!(delivered_path_count(&run, &[3, 5, 10, 13]), 0);
}

#[test]
fn selective_provider_withholds_its_peer_and_buyer_keeps_losing_classes_off_tier1() {
    let run = prepare(
        "selective-provider",
        &[(1, "candidate"), (3, "peer")],
        vec![agreement("transit", 1, 3), agreement("peer", 3, 5)],
        1.0,
    );
    assert!(path_offered(&run, 1, 3, &[3]));
    assert!(
        !path_offered(&run, 1, 5, &[3, 5]),
        "signed transit cannot force the provider to export a route"
    );
    let tier1 = run.world.a4.as_ref().unwrap().tier1_as;
    let (run, settled, inputs) = finish(run);
    assert_eq!(delivered_path_count(&run, &[1, 3, 5]), 0);
    // AS 1's traffic to AS 5 could only leave over the Tier-1. All of it is
    // Web, Video or Trading, which lose money there, so our switch drops it
    // at the first switch instead of paying the fee (tier1.rs).
    assert_eq!(delivered_path_count(&run, &[1, tier1, 5]), 0);
    assert!(policy_drops(&run, 1, 5) >= 5);
    assert_transit_payment(&settled, &inputs, 1, 3, 1000.0);
}

/// Packets from AS `from` to AS `to` that a switch of AS `from` dropped on
/// purpose. Addresses are 10.<as>.x.x.
fn policy_drops(run: &Run, from: u32, to: u32) -> u64 {
    use competitive_net_sim::sim_log::{DropReasonW, NodeRefW};
    let owner: BTreeMap<_, _> = run.world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    let mut ends: BTreeMap<u64, (u32, u32)> = BTreeMap::new();
    let mut count = 0;
    for_each_frame(&run.dir.join("run.simlog"), |frame| match frame.event {
        LogEvent::PacketIngress { packet, .. } => {
            ends.entry(packet.id).or_insert(((packet.ip_src >> 16) & 0xff, (packet.ip_dst >> 16) & 0xff));
        }
        LogEvent::PacketDropped { at: NodeRefW::Switch(s), reason: DropReasonW::Policy, packet_id } => {
            if owner.get(&s) == Some(&from) && ends.get(&packet_id) == Some(&(from, to)) {
                count += 1;
            }
        }
        _ => {}
    })
    .unwrap();
    count
}

#[test]
fn blackhole_provider_can_bill_accepted_traffic_without_delivering_it() {
    let run = prepare(
        "blackhole-provider",
        &[(1, "candidate"), (4, "peer")],
        vec![agreement("transit", 1, 4), agreement("peer", 4, 5)],
        1.0,
    );
    assert!(path_offered(&run, 1, 5, &[4, 5]));
    let (run, settled, inputs) = finish(run);
    let input = &inputs[0];
    let accepted: u64 = input
        .readings
        .iter()
        .filter(|r| r.from == 1 && r.to == 4)
        .map(|r| r.bytes)
        .sum();
    let lost: u64 = input
        .readings
        .iter()
        .filter(|r| r.from == 1 && r.to == 4)
        .map(|r| r.lost)
        .sum();
    assert!(
        accepted > 0 && lost > 0,
        "a functioning policy is not proof of a functioning provider"
    );
    assert_eq!(delivered_path_count(&run, &[1, 4, 5]), 0);
    let bytes: u64 = input.readings.iter().map(|r| r.bytes).sum();
    assert!((settled[0].pay[0] - bytes as f64 * 8.0 / 1e6 * 0.25).abs() <= 1e-6);
    assert!(settled[0].pay[0] > 0.0);
}
