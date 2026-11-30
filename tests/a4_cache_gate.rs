//! Shared-cache gate in actual WASM (examples/a4_switch/cache_access.txt).
//!
//! The practice world has W1's seat layout, so we sit at AS5 as in W1, and
//! `tools/try-hardware.py --as 5 shared-cache=3,6` gives us a shared cache
//! on switch 53 serving AS3 (123455 in W1) and AS6 (Bmobile), our W1 cache
//! partners. We peer with both, so cache packets leave over the IXP and not
//! the Tier-1 (whose drop rule would otherwise hide the gate).
//!
//! Two builds of our switch run in the same world: the shipped one (all
//! partners allowed; `make program` first, or A4_SWITCH_WASM) and one built
//! with A4_CACHE_ACCESS naming a list that blocks 123455. With 123455
//! blocked, every cache packet to AS3 dies by policy at switch 53, the first
//! switch it meets; cache packets to AS6 and to our own homes, and every
//! other packet to AS3, are delivered as with the shipped build.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    a4::{self, Agreement, policy::{Policy, WasmPolicy}},
    sim::Simulator,
    sim_log::{DropReasonW, LogEvent, NodeRefW, writer::for_each_frame},
    tinyvm::{ValidatorLimits, validate},
    types::{OwnerId, SwitchId},
    wasm::{WasmLimits, load_program_observed},
    world::World,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const US: u32 = 5;
const BLOCKED: u32 = 3;
const ALLOWED: u32 = 6;
const CACHE_SWITCH: u32 = 10 * US + 3;

fn build(dir: &str, name: &str, target: &str, env: &[(&str, PathBuf)]) -> Vec<u8> {
    let dir = Path::new(ROOT).join(dir);
    let mut cmd = Command::new(env!("CARGO"));
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") || key == "A4_CACHE_ACCESS" || key == "A4_SIGNED_LIST" {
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
    world: PathBuf,
    programs: BTreeMap<&'static str, Vec<u8>>,
    paths: BTreeMap<&'static str, String>,
}

fn artifacts() -> &'static Artifacts {
    static A: OnceLock<Artifacts> = OnceLock::new();
    A.get_or_init(|| {
        let shipped = std::env::var_os("A4_SWITCH_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(ROOT).join("submission/switch.wasm"));
        let shipped =
            std::fs::read(&shipped).unwrap_or_else(|e| panic!("read {}: {e}; run make program first", shipped.display()));
        let list = Path::new(ROOT).join("tests/fixtures/a4-cache-gate/w1_123455_block.txt");
        let gated = build("examples/a4_switch", "a4_switch", "target/cache-gate-test", &[("A4_CACHE_ACCESS", list)]);
        assert_ne!(gated, shipped, "the fixture list must change the build");
        let dir = Path::new(ROOT).join("target/a4-cache-gate").join(format!(
            "{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let world = dir.join("practice-shared-cache.toml");
        let status = Command::new("python3")
            .arg(Path::new(ROOT).join("tools/try-hardware.py"))
            .arg(Path::new(ROOT).join("worlds/practice/practice.toml"))
            .arg(&world)
            .args(["--as", &US.to_string(), &format!("shared-cache={BLOCKED},{ALLOWED}")])
            .output()
            .unwrap();
        assert!(status.status.success(), "try-hardware: {}", String::from_utf8_lossy(&status.stderr));
        let programs = BTreeMap::from([
            ("shipped", shipped),
            ("gated", gated),
            ("starter", build("examples/a4_starter", "a4_starter", "target", &[])),
            ("tier1", build("examples/a4_tier1", "a4_tier1", "target", &[])),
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
        Artifacts { dir, world, programs, paths }
    })
}

fn peer(a: u32, b: u32) -> Agreement {
    Agreement {
        parties: vec![a, b],
        links: vec![(a, b, "peer".into())],
        program: artifacts().paths["peering"].clone(),
        caps: vec![1_000.0, 1_000.0],
        ..Default::default()
    }
}

fn limits() -> WasmLimits {
    WasmLimits { fuel_per_call: 400_000_000, max_output_bytes: 1 << 20, max_table_entries: 1 << 16, ..Default::default() }
}

/// What happened to the packets that entered our AS, by kind.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Fate {
    sent: u64,
    delivered: u64,
    /// Dropped by a switch program on purpose, at the first switch of ours it met.
    policy_first: u64,
    /// Dropped by a switch program anywhere else.
    policy_later: u64,
    other_drops: u64,
}

#[derive(Debug, Default)]
struct Report {
    cache_to_blocked: Fate,
    cache_to_allowed: Fate,
    cache_to_us: Fate,
    other_to_blocked: Fate,
    /// Switches where a cache packet to the blocked partner was dropped.
    drop_switches: BTreeSet<u32>,
    cache_sources: BTreeSet<u32>,
}

fn run(build: &'static str) -> Report {
    let art = artifacts();
    let mut world = World::load(&art.world).unwrap();
    world.params.duration_ms = 3_000;
    let spec = world.a4.as_mut().unwrap();
    spec.agreements = vec![peer(US, BLOCKED), peer(US, ALLOWED)];
    spec.tier1_program = art.paths["tier1"].clone();
    let chosen: BTreeMap<u32, &'static str> =
        spec.ases.iter().map(|a| (a.id, if a.id == US { build } else { "starter" })).collect();
    for a in &mut spec.ases {
        a.program = art.paths[chosen[&a.id]].clone();
    }
    let dir = art.dir.join(build);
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

    // The website validates every switch's pipeline after init; so do we.
    let info = sim.a4_info[&CACHE_SWITCH].clone();
    assert!(info.own.iter().any(|p| (p.addr >> 8) & 0xc0 == 0x40), "the cache is an own prefix on switch 53");
    let loaded = load_program_observed(
        &art.programs[build],
        CACHE_SWITCH,
        (0..8).collect(),
        vec![1_000_000_000; 8],
        vec![],
        None,
        None,
        Some(info),
        limits(),
    )
    .unwrap();
    assert_eq!(loaded.program.stages.len(), 4, "the gate must not add a stage");
    validate(&loaded.program, &loaded.state, &ValidatorLimits::default()).unwrap();

    for (&id, n) in &chosen {
        sim.install_program(OwnerId::new(id), &art.programs[n], limits()).unwrap();
    }
    sim.install_program(OwnerId::new(world.a4.as_ref().unwrap().tier1_as), &art.programs["tier1"], limits()).unwrap();
    for s in &world.switches {
        sim.schedule_controller_timer(SwitchId::new(s.id), Duration::ZERO);
    }
    sim.run_until(Duration::from_millis(world.params.duration_ms));
    sim.log = None;

    let owner: BTreeMap<u32, u32> = world.switches.iter().map(|s| (s.id, s.as_id)).collect();
    let as_of = |ip: u32| (ip >> 16) & 0xff;
    let is_cache = |ip: u32| as_of(ip) == US && (ip >> 8) & 0xc0 == 0x40;
    // Packet id -> (kind, first switch of ours it entered).
    let mut seen: BTreeMap<u64, (u8, u32)> = BTreeMap::new();
    let mut report = Report::default();
    for_each_frame(&dir.join("run.simlog"), |frame| match frame.event {
        LogEvent::PacketIngress { switch, packet, .. } => {
            if owner.get(&switch) != Some(&US) || seen.contains_key(&packet.id) || packet.kind != 0 {
                return;
            }
            let kind = match (is_cache(packet.ip_src), as_of(packet.ip_dst)) {
                (true, BLOCKED) => 0,
                (true, ALLOWED) => 1,
                (true, US) => 2,
                (false, BLOCKED) => 3,
                _ => return,
            };
            if is_cache(packet.ip_src) {
                report.cache_sources.insert((packet.ip_src >> 8) & 0xff);
            }
            seen.insert(packet.id, (kind, switch));
        }
        LogEvent::PacketDelivered { packet_id, .. } => {
            if let Some((kind, _)) = seen.remove(&packet_id) {
                fate(&mut report, kind).delivered += 1;
            }
        }
        LogEvent::PacketDropped { at, reason, packet_id } => {
            if let Some((kind, first)) = seen.remove(&packet_id) {
                let f = fate(&mut report, kind);
                match (reason, at) {
                    (DropReasonW::Policy, NodeRefW::Switch(s)) => {
                        if s == first {
                            f.policy_first += 1;
                        } else {
                            f.policy_later += 1;
                        }
                        if kind == 0 {
                            report.drop_switches.insert(s);
                        }
                    }
                    _ => f.other_drops += 1,
                }
            }
        }
        _ => {}
    })
    .unwrap();
    // Packets still in flight at the end count as sent only.
    for (kind, _) in seen.into_values() {
        fate(&mut report, kind);
    }
    report
}

fn fate(r: &mut Report, kind: u8) -> &mut Fate {
    let f = match kind {
        0 => &mut r.cache_to_blocked,
        1 => &mut r.cache_to_allowed,
        2 => &mut r.cache_to_us,
        _ => &mut r.other_to_blocked,
    };
    f.sent += 1;
    f
}

/// Counted once per packet: `fate` adds to `sent` on every outcome.
fn reports() -> &'static (Report, Report) {
    static R: OnceLock<(Report, Report)> = OnceLock::new();
    R.get_or_init(|| {
        let (shipped, gated) = (run("shipped"), run("gated"));
        eprintln!("shipped: {shipped:#?}\ngated: {gated:#?}");
        (shipped, gated)
    })
}

#[test]
fn the_shipped_build_carries_cache_traffic_to_both_partners() {
    let (shipped, _) = reports();
    assert!(shipped.cache_sources.iter().all(|s| (64..128).contains(s)), "{:?}", shipped.cache_sources);
    for (name, f) in [("AS3", shipped.cache_to_blocked), ("AS6", shipped.cache_to_allowed)] {
        assert!(f.sent > 100, "{name}: {f:?}");
        assert_eq!(f.policy_first + f.policy_later, 0, "{name}: nothing gates cache traffic: {f:?}");
        assert!(f.delivered * 10 >= f.sent * 9, "{name}: {f:?}");
    }
}

#[test]
fn a_blocked_partner_loses_its_cache_packets_at_our_first_switch() {
    let (_, gated) = reports();
    let f = gated.cache_to_blocked;
    assert!(f.sent > 100, "{f:?}");
    assert_eq!(f.delivered, 0, "{f:?}");
    assert_eq!(f.policy_first, f.sent, "every one dropped by policy where it entered: {f:?}");
    assert_eq!(gated.drop_switches, BTreeSet::from([CACHE_SWITCH]));
}

#[test]
fn the_allowed_partner_and_our_own_homes_keep_their_cache_traffic() {
    let (shipped, gated) = reports();
    for (name, s, g) in [
        ("AS6", shipped.cache_to_allowed, gated.cache_to_allowed),
        ("our homes", shipped.cache_to_us, gated.cache_to_us),
    ] {
        assert!(g.sent > 100, "{name}: {g:?}");
        assert_eq!(g.policy_first + g.policy_later, 0, "{name}: {g:?}");
        assert!(g.delivered * 10 >= g.sent * 9, "{name}: {g:?}");
        assert!(g.delivered * 10 >= s.delivered * 9, "{name}: shipped {s:?}, gated {g:?}");
    }
}

#[test]
fn other_traffic_to_the_blocked_partner_is_untouched() {
    let (shipped, gated) = reports();
    let (s, g) = (shipped.other_to_blocked, gated.other_to_blocked);
    assert!(g.sent > 100, "{g:?}");
    // Only the gate's policy drops would show here; Tier-1 drops do not
    // apply (AS3 is a peer route).
    assert_eq!(g.policy_first + g.policy_later, s.policy_first + s.policy_later, "shipped {s:?}, gated {g:?}");
    assert!(g.delivered * 10 >= s.delivered * 9, "shipped {s:?}, gated {g:?}");
}
