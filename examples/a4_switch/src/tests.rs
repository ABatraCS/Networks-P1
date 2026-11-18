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
fn tied_exits_go_to_the_lower_med_not_the_lower_switch_id() {
    // From hub 11: our own exit (0 hops + MED 1) ties the far hub's exit
    // (1 hop + MED 0). The far hub is nearer the destination, so take it.
    let mut i = info();
    i.routes.extend([
        route(0x0a000300, 11, 4, A4_BACKUP, 1),
        route(0x0a000300, 12, 4, A4_BACKUP, 0),
    ]);
    let routes = router::table(&i, 11, &BTreeSet::new(), exit_rank);
    assert!(routes.contains(&(0x0a000300, 24, 1)));
    // From hub 12 the near exit wins outright either way.
    let routes = router::table(&i, 12, &BTreeSet::new(), exit_rank);
    assert!(routes.contains(&(0x0a000300, 24, 4)));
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
    let setup = router::setup(&[], &BTreeSet::new()).into_wire();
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
    // W2-EXPORT-001 (AS19) and W2-EXPORT-002 (AS14): cover every normal
    // neighbour relationship, including a future transit customer, and both
    // direct and downstream destinations.
    for (provider, downstream) in [(19, 20), (14, 13)] {
    for learned_rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
        for to_rel in [A4_PEER, A4_PROVIDER, A4_CUSTOMER] {
            for dest in [provider, downstream] {
                let input = AnnounceInputW {
                    as_id: 29,
                    dest,
                    route: PolicyRouteW {
                        neighbour: provider,
                        rel: learned_rel,
                        as_path: if dest == provider { vec![provider] } else { vec![provider, dest] },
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
                to: provider,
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
}

#[test]
fn local_only_exception_does_not_change_other_seats_neighbours_or_ranking() {
    for as_id in [1, 5, 13, 29] {
        for neighbour in [14, 19, 26, 30] {
            for to in [14, 19, 31] {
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
                        let local_only = |n: u32| n == 14 || n == 19;
                        if as_id != 29 || (!local_only(neighbour) && !local_only(to)) || rel == A4_OWN {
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

/// A route we use to `dest`, learned from `neighbour` as `rel` along `path`,
/// announced by `as_id` to `to` (who is `to_rel` to us).
fn swap_input(as_id: u32, dest: u32, neighbour: u32, rel: u8, path: &[u32], to: u32, to_rel: u8) -> AnnounceInputW {
    AnnounceInputW {
        as_id,
        dest,
        route: PolicyRouteW { neighbour, rel, as_path: path.to_vec() },
        to,
        to_rel,
    }
}

#[test]
fn w1_route_swap_forward_exports_sector_0_peer_routes_to_as10() {
    // W1-EXPORT-001: our direct sector-0 peer routes to AS10.
    for dest in [1, 2, 3, 4] {
        let input = swap_input(5, dest, dest, A4_PEER, &[dest], 10, A4_PEER);
        assert!(!usual_announce(&input), "usual rule would withhold {input:?}");
        assert!(policy::announce(&input), "{input:?}");
    }
}

/// Delete this test with the W1-EXPORT-002 entry if AS10 declines it.
#[test]
fn w1_route_swap_return_exports_as10_peer_route_to_sector_0() {
    // W1-EXPORT-002: our direct AS10 peer route to sector-0 peers.
    for to in [1, 2, 3, 4] {
        let input = swap_input(5, 10, 10, A4_PEER, &[10], to, A4_PEER);
        assert!(!usual_announce(&input), "usual rule would withhold {input:?}");
        assert!(policy::announce(&input), "{input:?}");
    }
}

#[test]
fn w1_route_swap_near_misses_follow_the_usual_rule() {
    let mut cases = Vec::new();
    for (dest, to) in [(3, 10), (10, 3)] {
        // Other seats: AS13 (W3/W4), AS29 (W2), and an unrelated seat.
        for as_id in [13, 29, 6] {
            cases.push(swap_input(as_id, dest, dest, A4_PEER, &[dest], to, A4_PEER));
        }
        // Not a peer on either side: a customer is the usual rule's business,
        // a provider or the Tier-1 must never be leaked.
        for rel in [A4_PROVIDER, A4_TIER1] {
            cases.push(swap_input(5, dest, dest, rel, &[dest], to, A4_PEER));
        }
        cases.push(swap_input(5, dest, dest, A4_PEER, &[dest], to, A4_PROVIDER));
        // Learned from someone else, or along a longer path.
        let other = if dest == 10 { 9 } else { 4 };
        cases.push(swap_input(5, dest, other, A4_PEER, &[other, dest], to, A4_PEER));
        cases.push(swap_input(5, dest, dest, A4_PEER, &[dest, other], to, A4_PEER));
        // Towards neighbours not named in the rule (same sector or far).
        for to in [6, 9, 11, 13] {
            cases.push(swap_input(5, dest, dest, A4_PEER, &[dest], to, A4_PEER));
        }
    }
    // Destinations outside the rule, towards AS10 and towards sector 0.
    for dest in [6, 9, 13] {
        cases.push(swap_input(5, dest, dest, A4_PEER, &[dest], 10, A4_PEER));
        cases.push(swap_input(5, dest, dest, A4_PEER, &[dest], 3, A4_PEER));
    }
    // Sector-3 routes AS10 gives us are not passed on to peers or providers.
    for dest in [13, 14, 15, 16] {
        for to in [1, 2, 3, 4, 6, 9] {
            cases.push(swap_input(5, dest, 10, A4_PEER, &[10, dest], to, A4_PEER));
            cases.push(swap_input(5, dest, 10, A4_PEER, &[10, dest], to, A4_PROVIDER));
        }
    }
    // The Tier-1 route to a sector-0 AS is never offered to AS10.
    cases.push(swap_input(5, 3, 100, A4_TIER1, &[100, 3], 10, A4_PEER));
    for input in &cases {
        assert!(!policy::announce(input), "{input:?}");
        assert_eq!(policy::announce(input), usual_announce(input), "{input:?}");
    }
    // A customer on either side is the usual rule's business, unchanged.
    for input in [
        swap_input(5, 3, 3, A4_CUSTOMER, &[3], 10, A4_PEER),
        swap_input(5, 10, 10, A4_PEER, &[10], 3, A4_CUSTOMER),
    ] {
        assert!(policy::announce(&input), "{input:?}");
        assert_eq!(policy::announce(&input), usual_announce(&input), "{input:?}");
    }
}

#[test]
fn w1_route_swap_keeps_usual_exports_and_local_only_precedence() {
    // Own, customer and to-customer exports are unchanged in our W1 seat.
    for input in [
        swap_input(5, 5, 5, A4_OWN, &[], 10, A4_PEER),
        swap_input(5, 7, 7, A4_CUSTOMER, &[7], 10, A4_PEER),
        swap_input(5, 13, 10, A4_PEER, &[10, 13], 7, A4_CUSTOMER),
    ] {
        assert!(policy::announce(&input), "{input:?}");
        assert_eq!(policy::announce(&input), usual_announce(&input));
    }
    // The W2 local-only rule (AS29 with AS19) is unaffected.
    assert!(!policy::announce(&swap_input(29, 19, 19, A4_PEER, &[19], 30, A4_CUSTOMER)));
    assert!(!policy::announce(&swap_input(29, 30, 30, A4_CUSTOMER, &[30], 19, A4_PEER)));
    // Ranking needs no change: a two-hop peer route through AS10 beats the
    // Tier-1, and a direct peer route beats a peer route through AS10.
    let mut rank = RankInputW {
        as_id: 5,
        dest: 13,
        routes: vec![
            PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 13] },
            PolicyRouteW { neighbour: 10, rel: A4_PEER, as_path: vec![10, 13] },
        ],
    };
    assert_eq!(policy::rank(&rank), 1);
    rank.dest = 3;
    rank.routes = vec![
        PolicyRouteW { neighbour: 10, rel: A4_PEER, as_path: vec![10, 3] },
        PolicyRouteW { neighbour: 3, rel: A4_PEER, as_path: vec![3] },
        PolicyRouteW { neighbour: 100, rel: A4_TIER1, as_path: vec![100, 3] },
    ];
    assert_eq!(policy::rank(&rank), 1);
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

#[test]
fn only_routes_through_the_tier1_carry_the_drop_flag() {
    let mut i = info();
    i.routes.push(route(0x0a000500, 11, 4, A4_PEER, 0));
    for me in [11, 12, 13, 14] {
        let s = switch_in(i.clone(), me);
        for &(id, addr, _, _) in &s.installed {
            let tier1 = addr == 0;
            assert_eq!(id & tier1::FLAG != 0, tier1, "switch {me} prefix {addr:#x}");
        }
    }
}

#[test]
fn a_lost_peer_link_moves_its_prefix_onto_the_flagged_default() {
    let mut i = info();
    i.routes.push(route(0x0a000500, 11, 4, A4_PEER, 0));
    let mut s = switch_in(i, 11);
    assert_eq!(port_for(&s, 0x0a000500), Some(4));
    let tier1 = s.tier1.clone();
    let routes = router::table(&s.info, 11, &BTreeSet::from([(11, 4)]), exit_rank);
    router::reinstall(&mut s.installed, &routes, &mut s.next_id, &tier1);
    assert_eq!(port_for(&s, 0x0a000500), None, "falls back to 0.0.0.0/0");
    let default = s.installed.iter().find(|r| r.1 == 0 && r.2 == 0).unwrap();
    assert_ne!(default.0 & tier1::FLAG, 0);
    assert_eq!(s.installed.iter().filter(|r| r.0 & tier1::FLAG != 0).count(), 1);
}

#[test]
fn the_drop_entries_sit_in_the_probe_table_and_the_pipeline_keeps_four_stages() {
    let s = switch_in(info(), 11);
    let setup = router::setup(&[], &s.tier1).into_wire();
    assert_eq!(setup.program.stages.len(), 4);
    let probe = setup.tables.iter().find(|t| t.id.0 == border::T_PROBE).unwrap();
    let drops: Vec<_> = probe
        .initial_entries
        .iter()
        .filter(|e| matches!(e.action, TableActionW::Drop))
        .map(|e| e.key)
        .collect();
    let want: Vec<u64> = (0..64).filter(|d| tier1::DROP & (1 << d) != 0).map(|d| tier1::KEY | d).collect();
    assert_eq!(drops, want);
}

const W4_REACH: [u32; 7] = [9, 10, 11, 12, 14, 15, 16];

#[test]
fn w4_rapid_otters_gets_our_direct_peer_routes_to_sectors_2_and_3() {
    // W4-EXPORT-001: AS18 is labelled a peer (#636) but buys transit (#876, Round 3 only).
    for dest in W4_REACH {
        let input = swap_input(13, dest, dest, A4_PEER, &[dest], 18, A4_PEER);
        assert!(!usual_announce(&input), "usual rule would withhold {input:?}");
        assert!(policy::announce(&input), "{input:?}");
    }
}

#[test]
fn w4_our_peers_get_our_direct_route_to_rapid_otters() {
    // W4-EXPORT-002: our direct route to AS18, to those peers.
    for to in W4_REACH {
        let input = swap_input(13, 18, 18, A4_PEER, &[18], to, A4_PEER);
        assert!(!usual_announce(&input), "usual rule would withhold {input:?}");
        assert!(policy::announce(&input), "{input:?}");
    }
}

#[test]
fn w4_rapid_otters_export_near_misses_follow_the_usual_rule() {
    let mut cases = Vec::new();
    for dest in W4_REACH {
        // Other seats, longer paths, routes learned via someone else.
        for as_id in [5, 29] {
            cases.push(swap_input(as_id, dest, dest, A4_PEER, &[dest], 18, A4_PEER));
        }
        cases.push(swap_input(13, dest, 17, A4_PEER, &[17, dest], 18, A4_PEER));
        // Provider and Tier-1 routes never leave.
        cases.push(swap_input(13, dest, dest, A4_PROVIDER, &[dest], 18, A4_PEER));
        cases.push(swap_input(13, dest, 100, A4_TIER1, &[100, dest], 18, A4_PEER));
        // Not towards a neighbour the rule names.
        cases.push(swap_input(13, dest, dest, A4_PEER, &[dest], 19, A4_PEER));
        cases.push(swap_input(13, dest, dest, A4_PEER, &[dest], 20, A4_PEER));
        // Routes AS18 gives us for third parties are not passed on.
        cases.push(swap_input(13, 21, 18, A4_PEER, &[18, 21], dest, A4_PEER));
    }
    // Destinations outside the rule, and AS18's route to other neighbours.
    for dest in [17, 19, 20, 21, 24] {
        cases.push(swap_input(13, dest, dest, A4_PEER, &[dest], 18, A4_PEER));
    }
    for to in [17, 19, 20] {
        cases.push(swap_input(13, 18, 18, A4_PEER, &[18], to, A4_PEER));
    }
    for input in &cases {
        assert!(!policy::announce(input), "{input:?}");
        assert_eq!(policy::announce(input), usual_announce(input), "{input:?}");
    }
    // If the platform labels AS18 our customer, the usual rule exports both ways.
    assert!(policy::announce(&swap_input(13, 9, 9, A4_PEER, &[9], 18, A4_CUSTOMER)));
    assert!(policy::announce(&swap_input(13, 21, 18, A4_CUSTOMER, &[18, 21], 9, A4_PEER)));
}
