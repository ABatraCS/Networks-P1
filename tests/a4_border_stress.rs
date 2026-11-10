//! Control-plane stress against the submitted WASM. These tests deliberately
//! drive callbacks directly: they verify generated traffic and controller
//! decisions, not physical delivery or simulator timing. No build is performed.
#![cfg(feature = "wasm")]

use competitive_net_sim::{
    controller::{ControllerAction, PuntEvent, SwitchController},
    packet::{Packet, PuntReason},
    types::{PacketId, PortId, SwitchId},
    wasm::{LoadedProgram, WasmLimits, load_program_observed},
};
use std::{collections::BTreeSet, path::PathBuf, sync::OnceLock, time::Duration};
use switch_program_types as wire;

fn star(degree: u16, borders_per_leaf: u16) -> wire::A4InfoW {
    let mut info = wire::A4InfoW {
        as_id: 1,
        switches: vec![1],
        internal: vec![],
        borders: vec![],
        own: vec![],
        routes: vec![],
        queue_bytes: 12_500,
    };
    for port in 1..=degree {
        let leaf = 100 + u32::from(port);
        info.switches.push(leaf);
        info.internal.push(wire::A4LinkW {
            a: 1,
            a_port: port,
            b: leaf,
            b_port: 1,
        });
        for border in 2..2 + borders_per_leaf {
            let peer = 1000 + leaf * 256 + u32::from(border);
            info.borders.push(wire::A4BorderW {
                switch: leaf,
                port: border,
                peer_as: peer,
                rel: wire::A4_PEER,
            });
            info.routes.push(wire::A4RouteW {
                addr: 0x0a00_0000 + u32::from(port) * 65536 + u32::from(border) * 256,
                len: 24,
                switch: leaf,
                port: border,
                rel: wire::A4_PEER,
                as_path: vec![peer],
                med: 0,
            });
        }
    }
    info
}

fn load(info: wire::A4InfoW, me: u32, ports: u16) -> LoadedProgram {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let path = std::env::var_os("A4_TEST_PROGRAM")
            .or_else(|| std::env::var_os("A4_SWITCH_WASM"))
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/switch.wasm")
            });
        std::fs::read(&path)
            .unwrap_or_else(|e| panic!("build candidate first: {}: {e}", path.display()))
    });
    load_program_observed(
        bytes,
        me,
        (0..ports).collect(),
        vec![1_000_000_000; usize::from(ports)],
        vec![],
        None,
        None,
        Some(info),
        WasmLimits {
            fuel_per_call: 400_000_000,
            max_output_bytes: 1 << 20,
            max_table_entries: 1 << 16,
            ..Default::default()
        },
    )
    .expect("load candidate")
}

/// A hello: the sender's id, then its clock in ns.
fn hello_payload(sender: u32, ms: u64) -> Vec<u8> {
    [sender.to_le_bytes().as_slice(), (ms * 1_000_000).to_le_bytes().as_slice()].concat()
}

fn punt(me: u32, ingress: u16, ms: u64, proto: u8, payload: Vec<u8>) -> PuntEvent {
    let now = Duration::from_millis(ms);
    let mut packet = Packet::new(PacketId::new(1), now, 20 + payload.len() as u64);
    packet.ip_proto = proto;
    packet.payload = payload;
    PuntEvent {
        now,
        arrived: now,
        switch: SwitchId::new(me),
        ingress_port: PortId::new(ingress),
        reason: PuntReason::Custom(u32::from(proto)),
        packet,
    }
}

fn status(origin: u32, seq: u64, down: bool) -> Vec<u8> {
    let mut bytes = vec![1];
    bytes.extend(origin.to_le_bytes());
    bytes.extend(seq.to_le_bytes());
    if down {
        bytes.extend(2u16.to_le_bytes());
    }
    bytes
}

fn bytes(actions: &[ControllerAction]) -> u64 {
    actions
        .iter()
        .filter_map(|a| match a {
            ControllerAction::InjectPacket { packet, .. } => Some(packet.size_bytes),
            _ => None,
        })
        .sum()
}

#[test]
fn flooded_status_updates_respect_injection_budget_and_keep_timers_and_routes() {
    let mut loaded = load(star(8, 2), 1, 10);
    let mut total = 0;
    let mut exhausted_route_updates = 0;
    let mut seq = 0;
    for tick in 0..=40 {
        let ms = tick * 50;
        for port in 1..=8 {
            let hello = punt(
                1,
                port,
                ms,
                89,
                hello_payload(100 + u32::from(port), ms),
            );
            total += bytes(&loaded.controller.on_punt(hello));
        }
        // Correctly shaped, fresh internal advertisements create much more
        // forwarding demand than the injection budget. Alternating status
        // also requires route deletion/reinstallation after credits run out.
        for _ in 0..80 {
            seq += 1;
            let actions =
                loaded
                    .controller
                    .on_punt(punt(1, 1, ms, 92, status(101, seq, seq % 2 == 0)));
            let generated = bytes(&actions);
            if generated == 0
                && actions.iter().any(|a| {
                    matches!(
                        a,
                        ControllerAction::InstallTableEntry { .. }
                            | ControllerAction::DeleteTableEntry { .. }
                    )
                })
            {
                exhausted_route_updates += 1;
            }
            total += generated;
        }
        // The identical advertisement arriving from an external/customer port
        // must not amplify into our internal network.
        let external = loaded
            .controller
            .on_punt(punt(1, 9, ms, 92, status(101, u64::MAX, true)));
        assert!(external.is_empty(), "external status accepted");
        let actions = loaded.controller.on_timer(Duration::from_millis(ms));
        assert!(
            actions
                .iter()
                .any(|a| matches!(a, ControllerAction::ScheduleTimer { .. })),
            "timer lost under injection pressure"
        );
        total += bytes(&actions);
        assert!(
            total <= 8_000 + 8 * ms,
            "generated {total} bytes by {ms}ms exceeds 8KB burst + 8KB/s"
        );
        assert!(
            !loaded.controller.failed,
            "controller stopped: {:?}",
            loaded.controller.failure()
        );
    }
    assert!(
        exhausted_route_updates > 100,
        "did not exercise route updates after budget exhaustion"
    );
}

#[test]
fn many_border_targets_receive_a_complete_probe_sweep_without_premature_withdrawal() {
    let info = star(1, 129);
    let mut helper = load(info.clone(), 1, 2);
    let mut hub = load(info, 101, 132);
    let mut targets = BTreeSet::new();
    for tick in 0..=20 {
        let ms = tick * 50;
        helper
            .controller
            .on_punt(punt(1, 1, ms, 89, hello_payload(101, ms)));
        hub.controller
            .on_punt(punt(101, 1, ms, 89, hello_payload(1, ms)));
        for a in helper.controller.on_timer(Duration::from_millis(ms)) {
            if let ControllerAction::InjectPacket { packet, port, .. } = a {
                if packet.ip_proto == 91 {
                    assert_eq!(port.raw(), 1);
                    targets.insert((packet.ip_src.0 >> 16) as u16);
                }
            }
        }
        let actions = hub.controller.on_timer(Duration::from_millis(ms));
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, ControllerAction::DeclareLink { up: false, .. })),
            "healthy helper sweep cannot cover 129 borders in 750ms; premature withdrawal at {ms}ms"
        );
    }
    assert_eq!(
        targets,
        (2..131).collect(),
        "budget or scheduler starved some probe targets"
    );
    assert!(!helper.controller.failed && !hub.controller.failed);
}

#[test]
fn upgraded_high_degree_switch_does_not_permanently_starve_late_port_hellos() {
    let mut loaded = load(star(24, 1), 1, 25);
    let mut seen = BTreeSet::new();
    for tick in 0..=100 {
        let ms = tick * 50;
        for port in 1..=24 {
            loaded.controller.on_punt(punt(
                1,
                port,
                ms,
                89,
                hello_payload(100 + u32::from(port), ms),
            ));
        }
        let actions = loaded.controller.on_timer(Duration::from_millis(ms));
        if ms >= 4_000 {
            for action in actions {
                if let ControllerAction::InjectPacket { packet, port, .. } = action {
                    if packet.ip_proto == 89 {
                        seen.insert(port.raw());
                    }
                }
            }
        }
        assert!(!loaded.controller.failed);
    }
    assert_eq!(
        seen,
        (1..=24).collect(),
        "after startup credit drains, a port must not lose every hello for a full second"
    );
}
