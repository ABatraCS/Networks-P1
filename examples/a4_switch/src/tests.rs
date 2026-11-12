use super::*;
use wire::*;

pub(crate) fn info() -> A4InfoW {
    A4InfoW {
        as_id: 1,
        switches: vec![11, 12, 13, 14],
        queue_bytes: 12500,
        internal: vec![
            A4LinkW {
                a: 11,
                a_port: 1,
                b: 12,
                b_port: 1,
            },
            A4LinkW {
                a: 11,
                a_port: 2,
                b: 13,
                b_port: 1,
            },
            A4LinkW {
                a: 12,
                a_port: 2,
                b: 14,
                b_port: 1,
            },
        ],
        own: vec![
            A4PrefixW {
                addr: 0x0a000100,
                len: 24,
                switch: 13,
                port: 100,
                class: 1,
            },
            A4PrefixW {
                addr: 0x0a000200,
                len: 24,
                switch: 14,
                port: 100,
                class: 1,
            },
        ],
        borders: vec![
            A4BorderW {
                switch: 11,
                port: 3,
                peer_as: 99,
                rel: A4_TIER1,
            },
            A4BorderW {
                switch: 12,
                port: 3,
                peer_as: 99,
                rel: A4_TIER1,
            },
        ],
        routes: vec![route(0, 11, 3, A4_TIER1, 0), route(0, 12, 3, A4_TIER1, 0)],
    }
}

pub(crate) fn route(addr: u32, switch: u32, port: u16, rel: u8, med: u32) -> A4RouteW {
    A4RouteW {
        addr,
        len: if addr == 0 { 0 } else { 24 },
        switch,
        port,
        rel,
        as_path: vec![99],
        med,
    }
}

pub(crate) fn switch(me: u32) -> A4Switch {
    switch_in(info(), me)
}

pub(crate) fn switch_in(a4: A4InfoW, me: u32) -> A4Switch {
    A4Switch::init_with(InitInput {
        switch_id: me,
        local_ports: vec![1, 2, 3],
        port_capacity_bps: vec![10_000_000; 3],
        customers: vec![],
        observe: None,
        harness: None,
        a4: Some(a4),
    })
    .0
}

pub(crate) fn timer(now_ns: u64) -> TimerEvent {
    TimerEvent {
        now_ns,
        port_drops: vec![],
        counters: vec![],
    }
}

pub(crate) fn packet(proto: u8, port: u16, payload: Vec<u8>, now: u64) -> PuntEvent {
    PuntEvent {
        now_ns: now,
        arrived_ns: now,
        switch_id: 11,
        ingress_port: port,
        reason: PuntReason::Custom(proto as u32),
        packet_size: 20 + payload.len() as u64,
        ip_src: 0,
        ip_dst: router::CTRL_IP,
        ip_proto: proto,
        ip_ttl: 1,
        payload,
        seq: 0,
        harness_egress: None,
    }
}

pub(crate) fn hello(port: u16, neighbour: u32, now: u64) -> PuntEvent {
    hello_sent(port, neighbour, now, now)
}

/// A hello the neighbour sent at `sent`, arriving at `now`.
pub(crate) fn hello_sent(port: u16, neighbour: u32, sent: u64, now: u64) -> PuntEvent {
    packet(
        router::PROTO_HELLO,
        port,
        link_delay::hello_payload(neighbour, sent),
        now,
    )
}

fn advertisement(origin: u32, seq: u32, neighbours: Vec<u32>, port: u16) -> PuntEvent {
    packet(
        control::PROTO_LSA,
        port,
        lsa::encode(
            origin,
            &lsa::Lsa {
                seq,
                neighbours,
                prefixes: vec![],
            },
        ),
        1,
    )
}

fn port_for(s: &A4Switch, addr: u32) -> Option<u16> {
    s.installed
        .iter()
        .find(|(_, a, _, _)| *a == addr)
        .map(|(_, _, _, p)| *p)
}

#[test]
fn crossing_timeout_withdraws_own_route_and_recovery_restores_it() {
    let mut s = switch(11);
    assert_eq!(port_for(&s, 0x0a000200), Some(1));
    s.on_timer(timer(0));
    // The access link stays alive; only the crossing times out.
    s.on_punt(hello(2, 13, control::DEAD_NS));
    let actions = s.on_timer(timer(control::DEAD_NS + 1));
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::DeclareLink { port, up: false } if port.0 == 1))
    );
    assert_eq!(port_for(&s, 0x0a000200), None);
    assert_eq!(port_for(&s, 0), Some(3));
    assert_eq!(port_for(&s, 0x0a000100), Some(2));
    s.on_punt(hello(1, 12, control::DEAD_NS + 2));
    assert_eq!(port_for(&s, 0x0a000200), Some(1));
}

#[test]
fn a_link_down_from_the_start_is_detected_without_a_first_hello() {
    let mut s = switch(11);
    s.on_timer(timer(control::DEAD_NS + 1));
    assert!(s.control.down(&s.info, s.me).contains(&(11, 1)));
}

#[test]
fn access_switch_learns_partition_and_deduplicates_old_lsa() {
    let mut s = switch(13);
    s.on_punt(advertisement(11, 2, vec![13], 1));
    assert_eq!(port_for(&s, 0x0a000200), None);
    assert_eq!(port_for(&s, 0), Some(1));
    s.on_punt(advertisement(11, 1, vec![12, 13], 1));
    assert_eq!(port_for(&s, 0x0a000200), None);
    s.on_punt(advertisement(11, 3, vec![12, 13], 1));
    assert_eq!(port_for(&s, 0x0a000200), Some(1));
}

#[test]
fn remote_down_endpoint_blocks_link_even_if_local_endpoint_is_up() {
    let mut s = switch(11);
    s.on_punt(advertisement(12, 1, vec![14], 1));
    assert_eq!(port_for(&s, 0x0a000200), None);
    s.on_punt(advertisement(12, 2, vec![11, 14], 1));
    assert_eq!(port_for(&s, 0x0a000200), Some(1));
}

#[test]
fn backup_used_only_when_internal_destination_is_unreachable() {
    let mut i = info();
    i.routes.push(route(0x0a000200, 11, 4, A4_BACKUP, 0));
    let up = router::table(&i, 11, &BTreeSet::new(), exit_rank);
    assert!(up.contains(&(0x0a000200, 24, 1)));
    let down = router::table(&i, 11, &BTreeSet::from([(11, 1)]), exit_rank);
    assert!(down.contains(&(0x0a000200, 24, 4)));
}

#[test]
fn backup_seller_respects_med_to_reach_the_buyers_other_town() {
    let mut i = info();
    i.routes.extend([
        route(0x0a000300, 11, 4, A4_BACKUP, 3),
        route(0x0a000300, 12, 4, A4_BACKUP, 1),
    ]);
    let routes = router::table(&i, 11, &BTreeSet::new(), exit_rank);
    assert!(routes.contains(&(0x0a000300, 24, 1)));
}

#[test]
fn control_stays_internal_and_external_hellos_cannot_change_routes() {
    let mut s = switch(11);
    let actions = s.on_timer(timer(0));
    assert!(
        actions
            .iter()
            .filter_map(|a| match a {
                Action::InjectPacket { port, .. } => Some(port.0),
                _ => None,
            })
            .all(|p| p == 1 || p == 2)
    );
    let before = s.installed.clone();
    assert!(s.on_punt(advertisement(12, 9, vec![], 3)).is_empty());
    assert!(s.on_punt(hello(1, 999, 1)).is_empty());
    assert_eq!(s.installed, before);
}

#[test]
fn malformed_and_foreign_lsas_are_ignored() {
    let mut s = switch(11);
    for payload in [
        vec![],
        vec![3, 0],
        lsa::encode(
            999,
            &lsa::Lsa {
                seq: 1,
                neighbours: vec![],
                prefixes: vec![],
            },
        ),
    ] {
        assert!(
            s.on_punt(packet(control::PROTO_LSA, 1, payload, 1))
                .is_empty()
        );
    }
    assert!(s.on_punt(advertisement(12, 1, vec![999], 1)).is_empty());
}

#[test]
fn queues_use_hardware_budget_and_are_configured_only_once() {
    for bytes in [12500, 25000, 37500] {
        let q = queues::specs(bytes);
        assert_eq!(q.len(), 5);
        assert!(q.iter().map(|s| s.max_packets as u64 * 1000).sum::<u64>() <= bytes);
        assert!(q[..3].iter().all(|s| s.weight == u32::MAX));
        assert_eq!((q[3].weight, q[4].weight), (1, 1));
    }
    let mut s = switch(11);
    assert_eq!(
        s.on_timer(timer(0))
            .iter()
            .filter(|a| matches!(a, Action::SetQueueConfig { .. }))
            .count(),
        3
    );
    assert!(
        !s.on_timer(timer(control::TICK_NS))
            .iter()
            .any(|a| matches!(a, Action::SetQueueConfig { .. }))
    );
}

#[test]
fn every_dscp_explicitly_selects_a_queue_without_inheriting_metadata() {
    let setup = router::setup(&[]).into_wire();
    let table = setup
        .tables
        .iter()
        .find(|t| t.id.0 == router::T_CLASS)
        .unwrap();
    assert_eq!(table.initial_entries.len(), 64);
    for entry in &table.initial_entries {
        assert!(
            matches!(entry.action, TableAction::SetQueue { queue } if queue.0 == queues::class_queue(entry.key as u8))
        );
    }
    assert_eq!([1, 2, 3, 4].map(queues::class_queue), [3, 4, 2, 1]);
}

#[test]
fn standard_policy_does_not_export_a_peer_to_another_peer() {
    let input = AnnounceInputW {
        as_id: 1,
        dest: 3,
        route: PolicyRouteW {
            neighbour: 2,
            rel: A4_PEER,
            as_path: vec![2, 3],
        },
        to: 4,
        to_rel: A4_PEER,
    };
    assert!(!policy::announce(&input));
    assert!(policy::announce(&AnnounceInputW {
        to_rel: A4_CUSTOMER,
        ..input
    }));
}

#[test]
fn w2_local_only_provider_keeps_own_routes_and_blocks_both_transit_directions() {
    // W2-EXPORT-001: cover every normal neighbour relationship, including
    // a future transit customer, and both direct and downstream destinations.
    for learned_rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
        for to_rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
            for dest in [19, 20] {
                let input = AnnounceInputW {
                    as_id: 29,
                    dest,
                    route: PolicyRouteW {
                        neighbour: 19,
                        rel: learned_rel,
                        as_path: if dest == 19 { vec![19] } else { vec![19, dest] },
                    },
                    to: 30,
                    to_rel,
                };
                assert!(!policy::announce(&input), "{input:?}");
            }
            let reverse = AnnounceInputW {
                as_id: 29,
                dest: 30,
                route: PolicyRouteW { neighbour: 30, rel: learned_rel, as_path: vec![30] },
                to: 19,
                to_rel,
            };
            assert!(!policy::announce(&reverse), "{reverse:?}");
            let own = AnnounceInputW {
                dest: 29,
                route: PolicyRouteW { neighbour: 29, rel: A4_OWN, as_path: vec![] },
                ..reverse
            };
            assert!(policy::announce(&own), "return routes must remain advertised");
        }
    }
}

#[test]
fn local_only_exception_does_not_change_other_seats_neighbours_or_ranking() {
    for as_id in [1, 5, 13, 29] {
        for neighbour in [14, 19, 30] {
            for to in [19, 31] {
                for rel in [A4_OWN, A4_CUSTOMER, A4_PEER, A4_PROVIDER] {
                    for to_rel in [A4_CUSTOMER, A4_PEER, A4_PROVIDER] {
                        let input = AnnounceInputW {
                            as_id,
                            dest: if rel == A4_OWN { as_id } else { neighbour },
                            route: PolicyRouteW {
                                neighbour: if rel == A4_OWN { as_id } else { neighbour },
                                rel,
                                as_path: vec![neighbour],
                            },
                            to,
                            to_rel,
                        };
                        if as_id != 29 || (neighbour != 19 && to != 19) || rel == A4_OWN {
                            assert_eq!(policy::announce(&input), usual_announce(&input), "{input:?}");
                        }
                    }
                }
            }
        }
    }
    let mut input = RankInputW {
        as_id: 29,
        dest: 20,
        routes: vec![
            PolicyRouteW { neighbour: 19, rel: A4_PROVIDER, as_path: vec![19, 20] },
            PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 20] },
        ],
    };
    assert_eq!(policy::rank(&input), 0, "private routes are still usable locally");
    input.routes.push(PolicyRouteW { neighbour: 14, rel: A4_PEER, as_path: vec![14, 20] });
    assert_eq!(policy::rank(&input), 2, "do not force the provider over a peer");
}


#[test]
fn a_hello_carries_the_sender_and_its_clock() {
    let mut s = switch(11);
    let hellos: Vec<_> = s
        .on_timer(timer(123_456_789))
        .into_iter()
        .filter_map(|a| match a {
            Action::InjectPacket { ip_proto, payload, size_bytes, .. } if ip_proto == router::PROTO_HELLO => Some((payload, size_bytes)),
            _ => None,
        })
        .collect();
    assert_eq!(hellos.len(), 2, "one per internal link");
    for (payload, size_bytes) in hellos {
        assert_eq!(link_delay::sent_ns(&payload, 11), Some(123_456_789));
        assert_eq!(size_bytes, 32);
    }
}

#[test]
fn an_id_only_hello_or_one_from_the_wrong_sender_does_not_keep_a_link_alive() {
    let mut s = switch(11);
    s.on_timer(timer(0));
    let mut old = packet(router::PROTO_HELLO, 1, 12u32.to_le_bytes().to_vec(), control::DEAD_NS);
    old.arrived_ns = control::DEAD_NS;
    s.on_punt(old);
    s.on_punt(hello_sent(1, 13, control::DEAD_NS, control::DEAD_NS));
    s.on_punt(hello(2, 13, control::DEAD_NS));
    let actions = s.on_timer(timer(control::DEAD_NS + 1));
    let down: Vec<_> = actions.iter().filter_map(|a| match a { Action::DeclareLink { port, up: false } => Some(port.0), _ => None }).collect();
    assert_eq!(down, vec![1]);
}
