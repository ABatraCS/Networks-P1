//! Actual-WASM fault tests on the supplied A4 practice rings.
//!
//! No failure notifications are enabled and peers need not speak our hello
//! protocol. Assertions inspect simulator truth only from the test harness.
//! Set A4_TEST_PROGRAM to an already-built candidate WASM to freeze a build.
#![cfg(feature = "wasm")]

use std::{collections::BTreeMap, path::PathBuf, process::Command, sync::OnceLock, time::Duration};

use competitive_net_sim::{
    a4::{
        self, Agreement,
        policy::{Policy, WasmPolicy},
    },
    sim::Simulator,
    tinyvm::TableAction,
    types::{AppId, OwnerId, SwitchId, TableId},
    wasm::WasmLimits,
    world::{World, WorldHandles},
};

struct Programs {
    candidate: Vec<u8>,
    starter: Vec<u8>,
    tier1: Vec<u8>,
}

fn build(crate_dir: &str, name: &str) -> Vec<u8> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = root.join(crate_dir);
    let mut cmd = Command::new(env!("CARGO"));
    // Cargo's enclosing test environment must not redirect a standalone crate.
    for (key, _) in std::env::vars() {
        if key.starts_with("CARGO_") {
            cmd.env_remove(key);
        }
    }
    let status = cmd
        .args([
            "build",
            "--offline",
            "--locked",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(dir.join("target"))
        .status()
        .expect("build WASM fixture");
    assert!(status.success(), "could not build {crate_dir}");
    std::fs::read(dir.join(format!("target/wasm32-unknown-unknown/release/{name}.wasm"))).unwrap()
}

fn programs() -> &'static Programs {
    static PROGRAMS: OnceLock<Programs> = OnceLock::new();
    PROGRAMS.get_or_init(|| Programs {
        candidate: std::env::var_os("A4_TEST_PROGRAM")
            .map(|path| std::fs::read(path).expect("read A4_TEST_PROGRAM"))
            .unwrap_or_else(|| build("examples/a4_switch", "a4_switch")),
        starter: build("examples/a4_starter", "a4_starter"),
        tier1: build("examples/a4_tier1", "a4_tier1"),
    })
}

fn world(name: &str) -> World {
    World::load(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("worlds/practice/{name}.toml")),
    )
    .unwrap()
}

fn agreement(world: &mut World, kind: &str, a: u32, b: u32) {
    // These tests inspect actual border meters, not settlement execution;
    // ordinary transit/settlement coverage is a separate integration target.
    world.a4.as_mut().unwrap().agreements.push(Agreement {
        kind: kind.into(),
        a,
        b,
        program: String::new(),
        terms: BTreeMap::new(),
        max: 1000.0,
        ..Default::default()
    });
}

fn run(world: &World, candidate_ases: &[u32], load: f64) -> (Simulator, WorldHandles) {
    let p = programs();
    let spec = world.a4.as_ref().unwrap();
    let mut sim = Simulator::new();
    let handles = world.build_with_load(&mut sim, load).unwrap();
    let candidate_policy = WasmPolicy::new(&p.candidate).unwrap().unwrap();
    let starter_policy = WasmPolicy::new(&p.starter).unwrap().unwrap();
    let mut policies: BTreeMap<u32, Box<dyn Policy>> = spec
        .ases
        .iter()
        .map(|a| {
            let policy = if candidate_ases.contains(&a.id) {
                &candidate_policy
            } else {
                &starter_policy
            };
            (a.id, Box::new(policy.clone()) as Box<dyn Policy>)
        })
        .collect();
    let routing = a4::prepare(world, &handles, &mut sim, &mut policies).unwrap();
    assert!(routing.settled, "routing failed to converge");
    assert!(
        routing.failed.is_empty(),
        "policy failures: {:?}",
        routing.failed
    );
    let limits = WasmLimits {
        fuel_per_call: 400_000_000,
        max_output_bytes: 1 << 20,
        max_table_entries: 1 << 16,
        ..Default::default()
    };
    for a in &spec.ases {
        let bytes = if candidate_ases.contains(&a.id) {
            &p.candidate
        } else {
            &p.starter
        };
        let mut limits = limits.clone();
        if let Some(n) = a.memory_bytes {
            limits.max_memory_bytes = n;
        }
        sim.install_program(OwnerId::new(a.id), bytes, limits)
            .unwrap();
    }
    sim.install_program(OwnerId::new(spec.tier1_as), &p.tier1, limits)
        .unwrap();
    let mut ids: Vec<_> = world.switches.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    for id in ids {
        sim.schedule_controller_timer(SwitchId::new(id), Duration::ZERO);
    }
    assert!(
        !sim.notify_link_events,
        "test must not tell controllers the failed link"
    );
    (sim, handles)
}

fn healthy(sim: &Simulator) {
    for (id, switch) in &sim.switches {
        assert!(
            switch.controller.failure().is_none(),
            "switch {id:?}: {:?}",
            switch.controller.failure()
        );
    }
}

fn out_port(sim: &Simulator, switch: u32, ip: u32) -> u16 {
    let table = sim.switches[&SwitchId::new(switch)]
        .state
        .table(TableId::new(1))
        .unwrap();
    match &table
        .lookup(ip as u64)
        .expect("destination must have a route")
        .action
    {
        TableAction::SetEgress { port } => port.raw(),
        other => panic!("expected forwarding, got {other:?}"),
    }
}

fn returned(sim: &Simulator, buyer: u32, seller: u32) -> u64 {
    sim.a4_meter
        .as_ref()
        .unwrap()
        .readings
        .iter()
        .filter(|((a, b, _, _), _)| *a == buyer && *b == seller)
        .map(|(_, row)| row.returned)
        .sum()
}

fn deliveries(sim: &Simulator, source_app: u32, destination_app: u32) -> u64 {
    let source_ip = sim.apps[&AppId::new(source_app)].ip.0;
    sim.apps[&AppId::new(destination_app)]
        .metrics
        .received_by_src
        .get(&source_ip)
        .copied()
        .unwrap_or(0)
}

#[test]
fn failed_peer_exit_is_replaced_and_restored_with_starter_or_our_peer() {
    for peer_is_ours in [false, true] {
        let mut w = world("practice");
        agreement(&mut w, "peer", 1, 3);
        // This is a full practice traffic mix; no special traffic triggers
        // are injected by the test. The starter peer sends no custom hellos.
        let own = if peer_is_ours { vec![1, 3] } else { vec![1] };
        let (mut sim, h) = run(&w, &own, 1.0);
        let direct = w.port_toward(11, 31).unwrap();
        let other_exit = w.port_toward(11, 12).unwrap();
        let dest = 0x0a03_0001;
        sim.run_until(Duration::from_secs(2));
        assert_eq!(out_port(&sim, 11, dest), direct);
        sim.fail_link(h.links[&(11, 31)]);
        sim.run_until(Duration::from_millis(2600));
        assert_eq!(
            out_port(&sim, 11, dest),
            if peer_is_ours { other_exit } else { direct },
            "enrolled peer accelerates; starter retains ordinary timeout"
        );
        sim.run_until(Duration::from_secs(3));
        assert_eq!(
            out_port(&sim, 11, dest),
            other_exit,
            "must avoid failed peer exit even when peer uses starter; peer_is_ours={peer_is_ours}"
        );
        let before = deliveries(&sim, 7, 21); // AS1 Amazon -> AS3 west Web home.
        sim.run_until(Duration::from_secs(4));
        assert!(
            deliveries(&sim, 7, 21) > before,
            "alternate peer exit must deliver customer packets, not merely install a route"
        );
        sim.restore_link(h.links[&(11, 31)]);
        sim.run_until(Duration::from_secs(5));
        assert_eq!(
            out_port(&sim, 11, dest),
            direct,
            "recovery must restore shortest peer exit"
        );
        healthy(&sim);
    }
}

#[test]
fn whole_west_ixp_outage_recovers_without_customer_traffic_or_peer_hellos() {
    let mut w = world("practice");
    for peer in [2, 3, 4] {
        agreement(&mut w, "peer", 1, peer);
    }
    let (mut sim, h) = run(&w, &[1], 1.0);
    // Silence the test's customer generators, keeping every controller event.
    // The workload otherwise emits an initial packet even at tiny rates.
    let mut keep = Vec::new();
    while let Some(event) = sim.queue.pop() {
        if !matches!(event.kind, competitive_net_sim::event::EventKind::AppTick { .. }) {
            keep.push(event);
        }
    }
    for event in keep { sim.queue.schedule(event.time, event.kind); }
    let links: Vec<_> = w
        .links
        .iter()
        .filter(|l| {
            let other = if l.a == 11 {
                l.b
            } else if l.b == 11 {
                l.a
            } else {
                return false;
            };
            w.switches
                .iter()
                .find(|s| s.id == other)
                .is_some_and(|s| s.as_id != 1 && s.as_id != w.a4.as_ref().unwrap().tier1_as)
        })
        .map(|l| h.links[&(l.a, l.b)])
        .collect();
    assert!(links.len() >= 3);
    sim.run_until(Duration::from_secs(2));
    for &link in &links {
        sim.fail_link(link);
    }
    sim.run_until(Duration::from_secs(3));
    for peer in [2, 3, 4] {
        assert_eq!(
            out_port(&sim, 11, (10 << 24) | (peer << 16) | 1),
            w.port_toward(11, 12).unwrap()
        );
    }
    for &link in &links {
        sim.restore_link(link);
    }
    sim.run_until(Duration::from_secs(4));
    for peer in [2, 3, 4] {
        assert_eq!(
            out_port(&sim, 11, (10 << 24) | (peer << 16) | 1),
            w.port_toward(11, peer * 10 + 1).unwrap()
        );
    }
    assert!(sim.apps.values().all(|app| app.metrics.packets_sent == 0));
    healthy(&sim);
}

#[test]
fn second_cable_still_fails_with_pass_and_repair_restores_internal_route() {
    let mut w = world("practice");
    agreement(&mut w, "backup", 1, 3);
    let crossing = w.links.iter_mut().find(|l| (l.a, l.b) == (11, 12)).unwrap();
    crossing.capacity_mbps = Some(20); // 200 real Mb/s at practice scale.
    let (mut sim, h) = run(&w, &[1, 3], 1.0);
    let dest = h.app_prefixes[&4].first_host(); // Our east-town home.
    sim.run_until(Duration::from_secs(2));
    assert_eq!(
        sim.links[&h.links[&(11, 12)]].config.bandwidth_bps,
        20_000_000
    );
    assert_eq!(out_port(&sim, 11, dest), w.port_toward(11, 12).unwrap());
    // Both pass-mates fail; a second cable is extra capacity, not another pass.
    for pair in [(11, 12), (21, 22)] {
        sim.fail_link(h.links[&pair]);
    }
    sim.run_until(Duration::from_secs(3));
    assert_eq!(out_port(&sim, 11, dest), w.port_toward(11, 31).unwrap());
    sim.run_until(Duration::from_secs(4));
    assert!(
        returned(&sim, 1, 3) > 0,
        "backup must actually carry traffic back into buyer AS"
    );
    // Repair crew restores AS1 halfway through a 2..6s pass outage.
    sim.restore_link(h.links[&(11, 12)]);
    sim.run_until(Duration::from_millis(4500));
    assert_eq!(out_port(&sim, 11, dest), w.port_toward(11, 12).unwrap());
    assert!(
        sim.links[&h.links[&(21, 22)]].failed,
        "repair must not heal pass-mate"
    );
    healthy(&sim);
}

#[test]
fn signing_backup_does_not_make_an_unmodified_starter_sell_working_backup() {
    let mut w = world("practice");
    agreement(&mut w, "backup", 1, 3);
    let mut volumes = Vec::new();
    for seller_is_ours in [false, true] {
        let own = if seller_is_ours { vec![1, 3] } else { vec![1] };
        let (mut sim, h) = run(&w, &own, 1.0);
        sim.run_until(Duration::from_secs(2));
        sim.fail_link(h.links[&(11, 12)]);
        sim.run_until(Duration::from_secs(4));
        volumes.push(returned(&sim, 1, 3));
        healthy(&sim);
    }
    assert_eq!(
        volumes[0], 0,
        "starter refuses backup routes; agreement alone cannot fulfill the promise"
    );
    assert!(
        volumes[1] > 0,
        "our seller should carry buyer traffic between towns"
    );
}

#[test]
fn microwave_and_buffer_upgrade_require_far_peer_agreement_to_carry_traffic() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut text = std::fs::read_to_string(root.join("worlds/practice/full.toml")).unwrap();
    text += "\n[[switch]]\nid = 15\nas_id = 1\nqueue_capacity_bytes = 25000\n\n[[link]]\na = 11\nb = 15\ncapacity_mbps = 5\nlatency_us = 12000\n";
    for peer in [171, 181, 191, 201, 132, 142, 152, 162] {
        text += &format!("\n[[link]]\na = 15\nb = {peer}\ncapacity_mbps = 20\nlatency_us = 1000\n");
    }
    for signed in [false, true] {
        let mut w = World::from_str(&text).unwrap();
        if signed {
            agreement(&mut w, "peer", 1, 17);
            agreement(&mut w, "peer", 1, 13);
        }
        let (mut sim, _) = run(&w, &[1], 1.0);
        assert_eq!(sim.a4_info[&15].queue_bytes, 25000);
        assert_eq!(
            sim.switches[&SwitchId::new(15)].buffer_budget,
            25000 * sim.switches[&SwitchId::new(15)].egress.len() as u64
        );
        assert_eq!(
            sim.a4_info[&15]
                .routes
                .iter()
                .any(|r| r.switch == 15 && r.as_path == [17]),
            signed
        );
        sim.run_until(Duration::from_secs(3));
        let meter = &sim.a4_meter.as_ref().unwrap().readings;
        let carried: u64 = meter
            .iter()
            .filter(|((a, b, _, _), _)| *a == 1 && [13, 17].contains(b))
            .map(|(_, r)| r.bytes)
            .sum();
        if signed {
            assert!(
                carried > 0,
                "microwave must carry actual customer traffic to far peers"
            );
        } else {
            assert_eq!(carried, 0);
            for peer in [171, 181, 191, 201, 132, 142, 152, 162] {
                let port = w.port_toward(15, peer).unwrap() as usize;
                assert_eq!(
                    sim.switches[&SwitchId::new(15)].egress[port].bytes_sent,
                    0,
                    "neither traffic nor probes should be sent without an agreement"
                );
            }
        }
        healthy(&sim);
    }
}
