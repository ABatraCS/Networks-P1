//! Actual submission WASM: narrowly scoped outbound home bulk filtering.
#![cfg(feature = "wasm")]
use competitive_net_sim::{
    packet::{IpAddr, Packet},
    tinyvm::{PipelineResult, StageDecision, ValidatorLimits, run_stage, validate},
    types::{MetaKey, PacketId, PortId, TableId},
    wasm::{LoadedProgram, WasmLimits, load_program_observed},
};
use std::{collections::BTreeMap, path::PathBuf, sync::OnceLock, time::Duration};
use switch_program_types as wire;

fn info() -> wire::A4InfoW {
    let mut i = wire::A4InfoW {
        as_id: 1,
        switches: vec![11, 12, 13, 14],
        queue_bytes: 12500,
        internal: vec![
            wire::A4LinkW {
                a: 11,
                a_port: 1,
                b: 13,
                b_port: 1,
            },
            wire::A4LinkW {
                a: 11,
                a_port: 2,
                b: 12,
                b_port: 2,
            },
            wire::A4LinkW {
                a: 12,
                a_port: 1,
                b: 14,
                b_port: 1,
            },
        ],
        borders: vec![
            wire::A4BorderW {
                switch: 11,
                port: 0,
                peer_as: 2,
                rel: wire::A4_PEER,
            },
            wire::A4BorderW {
                switch: 11,
                port: 4,
                peer_as: 99,
                rel: wire::A4_TIER1,
            },
        ],
        routes: vec![
            wire::A4RouteW {
                addr: 0,
                len: 0,
                switch: 11,
                port: 4,
                rel: wire::A4_TIER1,
                as_path: vec![99],
                med: 0,
            },
            wire::A4RouteW {
                addr: 0x0a02_0000,
                len: 16,
                switch: 11,
                port: 0,
                rel: wire::A4_PEER,
                as_path: vec![2],
                med: 0,
            },
        ],
        ..Default::default()
    };
    for (site, class) in [
        (1, 1),
        (2, 2),
        (3, 3),
        (129, 1),
        (130, 2),
        (131, 3),
        (17, 1),
        (18, 2),
        (19, 3),
        (32, 4),
    ] {
        i.own.push(wire::A4PrefixW {
            addr: 0x0a01_0000 | site << 8,
            len: 24,
            class,
            switch: if site >= 128 {
                14
            } else if site == 32 {
                11
            } else {
                13
            },
            port: site as u16 + 10,
        });
    }
    i
}

fn load(i: wire::A4InfoW, me: u32) -> LoadedProgram {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let p = std::env::var_os("A4_SWITCH_WASM")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/switch.wasm")
            });
        std::fs::read(p).expect("make program first")
    });
    load_program_observed(
        bytes,
        me,
        (0..160).collect(),
        vec![1_000_000_000; 160],
        vec![],
        None,
        None,
        Some(i),
        WasmLimits {
            fuel_per_call: 400_000_000,
            max_output_bytes: 1 << 20,
            max_table_entries: 1 << 16,
            ..Default::default()
        },
    )
    .unwrap()
}

fn run(
    l: &mut LoadedProgram,
    src: u32,
    dst: u32,
    class: u8,
    ingress: u16,
) -> (StageDecision, PipelineResult) {
    let mut p = Packet::new(PacketId::new(1), Duration::ZERO, 1000);
    p.ip_src = IpAddr(src);
    p.ip_dst = IpAddr(dst);
    p.ip_dscp = class;
    p.ip_proto = 17;
    p.ingress_port = Some(PortId::new(ingress));
    // Metadata must be reset even after traversing a foreign program.
    for m in [1, 10, 14] {
        p.metadata.insert(MetaKey::new(m), u64::MAX);
    }
    let mut result = PipelineResult::default();
    for stage in &l.program.stages {
        let decision = run_stage(stage, &mut p, &mut l.state, &mut result);
        if decision != StageDecision::Continue {
            return (decision, result);
        }
    }
    (StageDecision::Continue, result)
}

#[test]
fn only_local_home_bulk_leaving_via_tier1_is_dropped() {
    let mut l = load(info(), 11);
    assert_eq!(l.program.stages.len(), 5);
    validate(&l.program, &l.state, &ValidatorLimits::default()).unwrap();
    for (site, class) in [(1, 1), (2, 2), (129, 1), (130, 2)] {
        assert_eq!(
            run(&mut l, 0x0a01_0001 | site << 8, 0x0a08_0101, class, 1).0,
            StageDecision::Drop
        );
    }
    for (src, dst, class, ingress, exit) in [
        (0x0a01_0101, 0x0a02_0101, 1, 1, 0), // home over peer
        (0x0a01_0301, 0x0a08_0101, 3, 1, 4), // Calls
        (0x0a01_2001, 0x0a08_0101, 4, 1, 4), // Trading
        (0x0a01_1101, 0x0a08_0101, 1, 1, 4), // Amazon
        (0x0a01_1201, 0x0a08_0101, 2, 1, 4), // Netflix
        (0x0a02_0101, 0x0a08_0101, 1, 0, 4), // transit
        (0x0a63_0101, 0x0a01_0101, 1, 4, 1), // incoming external
        (0x0a01_0101, 0x0a08_0101, 1, 0, 4), // foreign ingress with own-looking source
        (0x0a01_0101, 0x0a08_0101, 0, 1, 4), // non-bulk DSCP
    ] {
        let (decision, result) = run(&mut l, src, dst, class, ingress);
        assert_eq!(
            decision,
            StageDecision::Continue,
            "src={src:x}, class={class}"
        );
        assert_eq!(result.egress_port, Some(PortId::new(exit)));
    }
}

#[test]
fn internal_forwarding_is_allowed_but_peer_withdrawal_uses_the_guarded_default() {
    let mut access = load(info(), 13);
    assert_eq!(
        run(&mut access, 0x0a01_0101, 0x0a08_0101, 1, 11).0,
        StageDecision::Continue
    );
    let mut hub = load(info(), 11);
    let table = hub.state.table_mut(TableId::new(1)).unwrap();
    let id = table
        .entries
        .iter()
        .find(|e| e.key == 0x0a02_0000)
        .unwrap()
        .id;
    table.delete(id);
    assert_eq!(
        run(&mut hub, 0x0a01_0101, 0x0a02_0101, 1, 1).0,
        StageDecision::Drop
    );
    assert_eq!(
        run(&mut hub, 0x0a01_1101, 0x0a02_0101, 1, 1).0,
        StageDecision::Continue
    );
}

#[test]
fn an_unrecognized_layout_keeps_forwarding() {
    let mut i = info();
    i.own.pop();
    let mut l = load(i, 11);
    assert_eq!(
        run(&mut l, 0x0a01_0101, 0x0a08_0101, 1, 1).0,
        StageDecision::Continue
    );
}

#[test]
fn recognized_prefixes_match_actual_home_roles_in_both_supplied_worlds() {
    for world in ["practice", "full"] {
        let p =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("worlds/practice/{world}.toml"));
        let w: toml::Value = std::fs::read_to_string(p).unwrap().parse().unwrap();
        let apps = w["app"].as_array().unwrap();
        let roles: BTreeMap<_, _> = w["a4"]["app"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["id"].as_integer().unwrap(), a))
            .collect();
        let owners: BTreeMap<_, _> = w["switch"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s["id"].as_integer().unwrap(),
                    s["as_id"].as_integer().unwrap(),
                )
            })
            .collect();
        for as_id in 1..=if world == "full" { 32 } else { 16 } {
            let mut i = info();
            i.as_id = as_id;
            i.own.clear();
            let mut expected = vec![];
            for a in apps
                .iter()
                .filter(|a| owners[&a["switch"].as_integer().unwrap()] == i64::from(as_id))
            {
                let role = roles[&a["id"].as_integer().unwrap()];
                let prefix = a["prefix"].as_str().unwrap();
                let (addr, len) = prefix.split_once('/').unwrap();
                let addr = u32::from(addr.parse::<std::net::Ipv4Addr>().unwrap());
                let class = role["class"].as_integer().unwrap() as u8;
                i.own.push(wire::A4PrefixW {
                    addr,
                    len: len.parse().unwrap(),
                    class,
                    switch: 13,
                    port: 11,
                });
                if role["role"].as_str() == Some("home") && [1, 2].contains(&class) {
                    expected.push(addr);
                }
            }
            let l = load(i, 11);
            let table = l
                .state
                .tables
                .iter()
                .find(|t| t.table_id.raw() == 2)
                .unwrap();
            let mut actual: Vec<_> = table
                .entries
                .iter()
                .filter(|e| e.key >> 32 == 1)
                .map(|e| e.key as u32)
                .collect();
            actual.sort();
            expected.sort();
            assert_eq!(actual, expected, "{world} AS {as_id}");
            assert_eq!(actual.len(), 4);
        }
    }
}
