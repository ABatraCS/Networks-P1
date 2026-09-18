//! The generators, checked against the worlds the course shipped.
//!
//! The point of the blast-radius test is that `blast_radius` is a
//! *definition*, not an implementation detail: if ours counts something
//! different from the one that wrote the shipped schedules, every
//! difficulty knob built on it means something different too.

use std::collections::BTreeSet;

use competitive_net_sim::failures::{self, Schedule};
use competitive_net_sim::world::World;
use competitive_net_sim::worldgen::{self, Family};

fn shipped(name: &str) -> World {
    World::load(format!("worlds/practice/{name}.toml")).expect("shipped world loads")
}

#[test]
fn blast_radius_matches_the_shipped_schedules() {
    let mut checked = 0;
    for world_name in [
        "part2-ring-002",
        "part2-ring-010",
        "part2-grid-003",
        "part2-hub-009",
        "part2-dumb-006",
    ] {
        let world = shipped(world_name);
        for n in 1..=3 {
            let path = format!("worlds/practice/failures/{world_name}-f00{n}.toml");
            let sched = Schedule::load(&path).expect("shipped schedule loads");
            for f in &sched.failures {
                let ours = failures::blast_radius(&world, (f.link[0], f.link[1]));
                assert_eq!(
                    ours, f.blast_radius,
                    "{path}: link {}-{}",
                    f.link[0], f.link[1]
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "found no shipped failures to check against");
}

#[test]
fn shipped_diameters_match_ours() {
    for name in [
        "part2-ring-002",
        "part2-ring-010",
        "part2-grid-003",
        "part2-hub-009",
        "part2-dumb-006",
    ] {
        let world = shipped(name);
        let n = world.switches.len() as u32;
        let edges: BTreeSet<(u32, u32)> = world
            .links
            .iter()
            .map(|l| (l.a.min(l.b), l.a.max(l.b)))
            .collect();
        assert_eq!(worldgen::diameter(n, &edges), world.world.diameter, "{name}");
    }
}

fn cuttable(world: &competitive_net_sim::world::World) -> Vec<(u32, u32)> {
    world
        .links
        .iter()
        .map(|l| (l.a.min(l.b), l.a.max(l.b)))
        .filter(|&e| {
            let mut down = BTreeSet::new();
            down.insert(e);
            world.connected_without(&down)
        })
        .collect()
}

#[test]
fn every_family_generates_a_valid_world_with_something_to_cut() {
    for family in Family::ALL {
        for switches in [family.min_switches(), 7, 12, 25] {
            if switches < family.min_switches() {
                continue;
            }
            for seed in 0..8u64 {
                let req = worldgen::Request::new("t", family, seed, switches);
                let world = worldgen::generate(&req).expect("generates");
                world.validate().expect("validates");
                assert_eq!(world.switches.len(), switches as usize);
                assert_eq!(world.apps.len(), switches as usize);

                // Every world needs at least one link a schedule can fail,
                // or no failure schedule could ever be cut against it.
                assert!(
                    !cuttable(&world).is_empty(),
                    "{family} seed {seed}: nothing can be cut"
                );

                // The bridgeless families promise more than that: every
                // single link can fail without splitting the world.
                if family.bridgeless() {
                    assert_eq!(
                        cuttable(&world).len(),
                        world.links.len(),
                        "{family} seed {seed}: has a bridge"
                    );
                }
            }
        }
    }
}

/// The shape the `dual_hub` family exists to produce: two hubs, each with
/// its own spokes, joined by routes that share no link. Each hub must end
/// up with more than one port leading to the other hub, because that is
/// the thing being tested.
#[test]
fn dual_hub_gives_each_hub_two_ports_toward_the_other() {
    for switches in [5u32, 9, 24] {
        for seed in 0..6u64 {
            let req = worldgen::Request::new("dh", Family::DualHub, seed, switches);
            let world = worldgen::generate(&req).expect("generates");

            let mut degree: std::collections::BTreeMap<u32, usize> = Default::default();
            for l in &world.links {
                *degree.entry(l.a).or_default() += 1;
                *degree.entry(l.b).or_default() += 1;
            }

            // Exactly the links between the hubs and the relays are
            // cuttable; every spoke is a bridge by construction.
            let cut = cuttable(&world);
            assert_eq!(cut.len(), 3, "seed {seed}: expected one direct link and one relay route");

            // Every node on a cuttable link is either a hub or a relay,
            // and all of them sit on exactly two of those links. What
            // separates them is the spokes: a relay carries none, so its
            // whole degree is its two route legs.
            let on_routes: BTreeSet<u32> = cut.iter().flat_map(|&(a, b)| [a, b]).collect();
            let hubs: Vec<u32> = on_routes
                .iter()
                .copied()
                .filter(|id| degree[id] > 2)
                .collect();
            let relays: Vec<u32> = on_routes
                .iter()
                .copied()
                .filter(|id| degree[id] == 2)
                .collect();
            assert_eq!(hubs.len(), 2, "seed {seed}: expected exactly two hubs");
            assert_eq!(relays.len(), 1, "seed {seed}: expected exactly one relay");

            // The direct hub-to-hub link is one of the cuttable three.
            let direct = (hubs[0].min(hubs[1]), hubs[0].max(hubs[1]));
            assert!(cut.contains(&direct), "seed {seed}: hubs are not joined directly");

            // Each hub reaches the other two ways, so losing either route
            // leaves them connected.
            for &e in &cut {
                let mut down = BTreeSet::new();
                down.insert(e);
                assert!(world.connected_without(&down), "seed {seed}: {e:?}");
            }

            // No spoke is attached to both hubs; that would be hub_spoke.
            for s in &world.switches {
                if hubs.contains(&s.id) {
                    continue;
                }
                let on_hubs = world
                    .links
                    .iter()
                    .filter(|l| {
                        (l.a == s.id && hubs.contains(&l.b)) || (l.b == s.id && hubs.contains(&l.a))
                    })
                    .count();
                assert!(on_hubs <= 2, "seed {seed}: switch {} bridges the hubs", s.id);
            }

            assert!(degree.len() == switches as usize);
        }
    }
}

#[test]
fn dual_hub_schedules_never_cut_a_spoke() {
    let req = worldgen::Request::new("dh", Family::DualHub, 1, 20);
    let world = worldgen::generate(&req).expect("generates");
    let cut = cuttable(&world);

    for seed in 0..6u64 {
        let sched = failures::generate(&world, &failures::Request::new(seed, 6)).expect("cuts");
        sched.validate(&world).expect("validates");
        for f in &sched.failures {
            let e = (f.link[0].min(f.link[1]), f.link[0].max(f.link[1]));
            assert!(cut.contains(&e), "seed {seed}: cut a spoke at {e:?}");
        }
    }
}

#[test]
fn extra_routes_widen_the_dual_hub_waist() {
    let mut wide = worldgen::Request::new("dh", Family::DualHub, 1, 20);
    wide.extra_links = Some(2);
    let world = worldgen::generate(&wide).expect("generates");
    // One direct link plus three relay routes, so seven cuttable links.
    assert_eq!(cuttable(&world).len(), 7);

    // And the family refuses a size that leaves no room for spokes.
    let mut cramped = worldgen::Request::new("dh", Family::DualHub, 1, 5);
    cramped.extra_links = Some(2);
    assert!(worldgen::generate(&cramped).is_err());
}

#[test]
fn extra_links_zero_is_harder_than_the_default() {
    // The difficulty knob has to actually move something. Longer paths
    // are the whole reason to turn it down.
    let mut sparse = worldgen::Request::new("sparse", Family::RingChords, 4, 20);
    sparse.extra_links = Some(0);
    let mut dense = worldgen::Request::new("dense", Family::RingChords, 4, 20);
    dense.extra_links = Some(10);

    let a = worldgen::generate(&sparse).expect("generates");
    let b = worldgen::generate(&dense).expect("generates");
    assert!(
        a.world.diameter > b.world.diameter,
        "sparse diameter {} should exceed dense {}",
        a.world.diameter,
        b.world.diameter
    );
}

#[test]
fn generation_is_deterministic_and_seed_sensitive() {
    let req = worldgen::Request::new("w", Family::Dumbbell, 11, 14);
    assert_eq!(
        worldgen::generate(&req).unwrap().to_toml(),
        worldgen::generate(&req).unwrap().to_toml(),
    );

    let other = worldgen::Request::new("w", Family::Dumbbell, 12, 14);
    assert_ne!(
        worldgen::generate(&req).unwrap().to_toml(),
        worldgen::generate(&other).unwrap().to_toml(),
    );

    // Same seed, different family, must not draw the same stream. Compare
    // the prefix list: it has the same length either way, so a difference
    // is the RNG diverging rather than the world simply being a different
    // size.
    let same_size_other_family = worldgen::Request::new("w", Family::Grid, 11, 14);
    let prefixes = |r: &worldgen::Request| -> Vec<String> {
        worldgen::generate(r)
            .unwrap()
            .apps
            .iter()
            .map(|a| a.prefix.clone())
            .collect()
    };
    assert_ne!(prefixes(&req), prefixes(&same_size_other_family));
}

#[test]
fn schedules_generate_and_validate_for_every_family() {
    for family in Family::ALL {
        let req = worldgen::Request::new("w", family, 3, 12);
        let world = worldgen::generate(&req).expect("generates");
        for seed in 0..5u64 {
            let freq = failures::Request::new(seed, 4);
            let sched = failures::generate(&world, &freq).expect("cuts a schedule");
            sched.validate(&world).expect("its own validator accepts it");
            assert_eq!(sched.failures.len(), 4);
        }
    }
}

#[test]
fn a_tight_budget_produces_a_tight_schedule() {
    let req = worldgen::Request::new("w", Family::Grid, 5, 16);
    let world = worldgen::generate(&req).expect("generates");

    let mut tight = failures::Request::new(1, 5);
    tight.recovery_budget_ms = 200;
    tight.first_event_ms = 400;
    let sched = failures::generate(&world, &tight).expect("cuts");
    sched.validate(&world).expect("validates");
    assert_eq!(sched.schedule.recovery_budget_ms, 200);

    let loose = failures::Request::new(1, 5);
    let slow = failures::generate(&world, &loose).expect("cuts");
    assert!(
        sched.schedule.duration_ms < slow.schedule.duration_ms,
        "a tighter budget should pack the events closer"
    );
}

#[test]
fn a_blast_floor_keeps_only_the_failures_that_hurt() {
    let mut req = worldgen::Request::new("w", Family::Dumbbell, 2, 14);
    req.extra_links = Some(0);
    let world = worldgen::generate(&req).expect("generates");

    let mut hard = failures::Request::new(7, 3);
    hard.min_blast_radius = 10;
    let sched = failures::generate(&world, &hard).expect("cuts");
    sched.validate(&world).expect("validates");
    for f in &sched.failures {
        assert!(f.blast_radius >= 10, "link {}-{}", f.link[0], f.link[1]);
    }
}

#[test]
fn an_impossible_blast_floor_is_refused_rather_than_silently_relaxed() {
    let req = worldgen::Request::new("w", Family::HubSpoke, 1, 8);
    let world = worldgen::generate(&req).expect("generates");
    let mut absurd = failures::Request::new(1, 2);
    absurd.min_blast_radius = 100_000;
    assert!(failures::generate(&world, &absurd).is_err());
}

#[test]
fn a_gap_under_the_recovery_budget_is_refused() {
    let req = worldgen::Request::new("w", Family::RingChords, 1, 9);
    let world = worldgen::generate(&req).expect("generates");
    let mut bad = failures::Request::new(1, 2);
    bad.gap_min_pct = 50;
    assert!(failures::generate(&world, &bad).is_err());
}

#[test]
fn a_failure_inside_the_warmup_window_is_refused() {
    // A tight budget pulls the default first event forward, and the
    // default is stated in budgets — so this is reachable by accident
    // rather than only by someone asking for it.
    let req = worldgen::Request::new("w", Family::RingChords, 1, 9);
    let world = worldgen::generate(&req).expect("generates");
    assert!(world.params.warmup_ms > 0);

    let mut early = failures::Request::new(1, 2);
    early.recovery_budget_ms = 50;
    early.first_event_ms = 100;
    assert!(failures::generate(&world, &early).is_err());

    // The same request clear of the warmup is fine.
    early.first_event_ms = world.params.warmup_ms + 50;
    let sched = failures::generate(&world, &early).expect("cuts");
    sched.validate(&world).expect("validates");
}

// ---------------------------------------------------------------------------
// The families that keep their bridges
// ---------------------------------------------------------------------------

/// Degree of every switch, from the link list.
fn degrees(world: &World) -> std::collections::BTreeMap<u32, usize> {
    let mut d: std::collections::BTreeMap<u32, usize> =
        world.switches.iter().map(|s| (s.id, 0)).collect();
    for l in &world.links {
        *d.entry(l.a).or_default() += 1;
        *d.entry(l.b).or_default() += 1;
    }
    d
}

fn bridges_of(world: &World) -> Vec<(u32, u32)> {
    let cut = cuttable(world);
    world
        .links
        .iter()
        .map(|l| (l.a.min(l.b), l.a.max(l.b)))
        .filter(|e| !cut.contains(e))
        .collect()
}

/// The shape `core_edge` exists for: a 2-edge-connected core, and every
/// other switch reachable only through the one link that attaches it. If an
/// edge switch ever got a second uplink the family would just be a worse
/// `hub_spoke`, and a partitioning schedule would have nothing to cut.
#[test]
fn core_edge_hangs_every_switch_off_exactly_one_core_router() {
    for switches in [4u32, 7, 12, 25] {
        for seed in 0..6u64 {
            let mut req = worldgen::Request::new("w", Family::CoreEdge, seed, switches);
            req.extra_links = Some(0);
            let world = worldgen::generate(&req).expect("generates");
            world.validate().expect("validates");

            let deg = degrees(&world);
            let cut = cuttable(&world);
            let bridges = bridges_of(&world);

            // The core is exactly the switches a core link touches.
            let core: BTreeSet<u32> = cut.iter().flat_map(|&(a, b)| [a, b]).collect();
            assert_eq!(
                core.len(),
                worldgen::core_size(switches) as usize,
                "{switches} switches seed {seed}: core is {core:?}"
            );

            // Everything outside the core has exactly one link, and it is a
            // bridge. Nothing outside the core is ever cuttable.
            for (&s, &d) in deg.iter() {
                if !core.contains(&s) {
                    assert_eq!(d, 1, "{switches} switches seed {seed}: switch {s} has {d} links");
                }
            }
            assert_eq!(
                bridges.len(),
                switches as usize - core.len(),
                "{switches} switches seed {seed}: one bridge per edge switch"
            );
            for &(a, b) in &bridges {
                assert!(
                    deg[&a] == 1 || deg[&b] == 1,
                    "{switches} switches seed {seed}: bridge {a}-{b} is not an uplink"
                );
            }
            // And the core really is 2-edge-connected: every core-internal
            // link survives being cut.
            for &(a, b) in &cut {
                assert!(
                    core.contains(&a) && core.contains(&b),
                    "{switches} switches seed {seed}: {a}-{b} is cuttable but not in the core"
                );
            }
        }
    }
}

/// One bridge, and it separates the world into halves. A second crossing
/// link would make this `dumbbell`.
#[test]
fn thin_waist_has_exactly_one_bridge() {
    for switches in [6u32, 7, 12, 25] {
        for seed in 0..6u64 {
            let mut req = worldgen::Request::new("w", Family::ThinWaist, seed, switches);
            req.extra_links = Some(0);
            let world = worldgen::generate(&req).expect("generates");
            world.validate().expect("validates");

            let bridges = bridges_of(&world);
            assert_eq!(
                bridges.len(),
                1,
                "{switches} switches seed {seed}: bridges are {bridges:?}"
            );

            let waist = bridges[0];
            let mut down = BTreeSet::new();
            down.insert(waist);
            assert!(
                !world.connected_without(&down),
                "{switches} switches seed {seed}: cutting the waist must split the world"
            );

            // Two pieces, and neither is a sliver: each side is a whole ring.
            let comps = world.components_without(&down);
            let mut sizes: Vec<usize> = {
                let mut by: std::collections::BTreeMap<u32, usize> =
                    std::collections::BTreeMap::new();
                for label in comps.values() {
                    *by.entry(*label).or_default() += 1;
                }
                by.into_values().collect()
            };
            sizes.sort();
            assert_eq!(
                sizes,
                vec![switches as usize / 2, switches as usize - switches as usize / 2],
                "{switches} switches seed {seed}"
            );

            // Every switch is on a ring, so only the waist's two endpoints
            // have a third link. A chord that crossed the waist would show
            // up here as an extra degree-3 pair.
            let deg = degrees(&world);
            let threes: Vec<u32> = deg
                .iter()
                .filter(|&(_, d)| *d != 2)
                .map(|(&s, _)| s)
                .collect();
            assert_eq!(
                threes,
                {
                    let mut v = vec![waist.0, waist.1];
                    v.sort();
                    v
                },
                "{switches} switches seed {seed}: only the waist endpoints leave their ring"
            );
        }
    }
}

/// `--extra-links` must stay inside a side. `scatter_among` exists for this:
/// the global `scatter` would happily drop a chord across the waist, which
/// would leave the world with no bridge at all and quietly turn the family
/// into a `dumbbell`.
///
/// Asserted within one world rather than by comparing a chorded world to a
/// bare one — `derive_seed` folds `extra_links` in, so those two are
/// different random streams and their sides are legitimately different
/// switches.
#[test]
fn extra_links_never_cross_the_thin_waist() {
    for seed in 0..6u64 {
        for extra in [1u32, 3, 8] {
            let mut req = worldgen::Request::new("w", Family::ThinWaist, seed, 24);
            req.extra_links = Some(extra);
            let world = worldgen::generate(&req).expect("generates");

            let bridges = bridges_of(&world);
            assert_eq!(
                bridges.len(),
                1,
                "seed {seed} extra {extra}: a chord across the waist would leave none"
            );
            assert!(
                world.links.len() > 24,
                "seed {seed} extra {extra}: chords should actually land, got {} links",
                world.links.len()
            );

            // Split the world at the waist, then check every other link has
            // both ends on one side of it.
            let waist = bridges[0];
            let mut down = BTreeSet::new();
            down.insert(waist);
            let side = world.components_without(&down);
            for l in &world.links {
                let e = (l.a.min(l.b), l.a.max(l.b));
                if e == waist {
                    continue;
                }
                assert_eq!(
                    side[&l.a], side[&l.b],
                    "seed {seed} extra {extra}: link {}-{} crosses the waist",
                    l.a, l.b
                );
            }
        }
    }
}

/// The repair pass still does its job for the families that want it. This
/// asks the question through `World::bridges`, which is Tarjan, while
/// `cuttable` asks it with one BFS per edge — two implementations agreeing
/// is worth more than either alone.
#[test]
fn the_bridgeless_families_still_have_no_bridges() {
    let mut checked = 0;
    for family in Family::ALL {
        if !family.bridgeless() {
            continue;
        }
        for switches in [family.min_switches(), 12, 25] {
            if switches < family.min_switches() {
                continue;
            }
            for seed in 0..8u64 {
                let mut req = worldgen::Request::new("w", family, seed, switches);
                req.extra_links = Some(0);
                let world = worldgen::generate(&req).expect("generates");
                assert!(
                    world.bridges().is_empty(),
                    "{family} {switches} switches seed {seed}: bridges {:?}",
                    world.bridges()
                );
                assert!(world.is_two_edge_connected(), "{family} seed {seed}");
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no bridgeless families were checked");
}

// ---------------------------------------------------------------------------
// Partitioning schedules
// ---------------------------------------------------------------------------

/// The gate is the flag and nothing else. Same world, same cut, one bit
/// different.
#[test]
fn a_partitioning_cut_is_refused_unless_the_schedule_asks_for_it() {
    let mut req = worldgen::Request::new("tw", Family::ThinWaist, 3, 12);
    req.extra_links = Some(0);
    let world = worldgen::generate(&req).expect("generates");
    let waist = bridges_of(&world)[0];

    // The default request will not go near it.
    let sched = failures::generate(&world, &failures::Request::new(1, 4)).expect("cuts");
    for f in &sched.failures {
        assert_ne!(
            (f.link[0].min(f.link[1]), f.link[0].max(f.link[1])),
            waist,
            "a forbidding schedule must not cut the waist"
        );
    }
    assert!(!sched.schedule.allow_partition);

    // Hand-built, so the only thing under test is the flag.
    let mut hand = Schedule {
        schedule: competitive_net_sim::failures::ScheduleMeta {
            world: world.world.name.clone(),
            seed: 7,
            recovery_budget_ms: 300,
            duration_ms: 5000,
            generator: 0,
            allow_partition: false,
        },
        failures: vec![competitive_net_sim::failures::Failure {
            link: [waist.0, waist.1],
            down_ms: 1000,
            up_ms: 2000,
            blast_radius: 0,
        }],
    };
    assert!(
        hand.validate(&world).is_err(),
        "without the flag this must be refused"
    );
    hand.schedule.allow_partition = true;
    hand.validate(&world).expect("with the flag it is allowed");
}

/// `Only` exists because `Allow` is not enough on a world with one bridge
/// among twenty-five links: uniform picking would miss it most of the time.
#[test]
fn partition_only_schedules_cut_the_bridge_every_time() {
    let mut req = worldgen::Request::new("tw", Family::ThinWaist, 1, 24);
    req.extra_links = Some(0);
    let world = worldgen::generate(&req).expect("generates");
    let waist = bridges_of(&world)[0];

    for seed in 0..5u64 {
        let mut r = failures::Request::new(seed, 4);
        r.recovery_budget_ms = 300;
        r.first_event_ms = 600;
        r.partitions = failures::Partitions::Only;
        let sched = failures::generate(&world, &r).expect("cuts a schedule");
        sched.validate(&world).expect("its own validator accepts it");
        assert!(
            sched.schedule.allow_partition,
            "seed {seed}: the file must say it partitions"
        );
        for f in &sched.failures {
            assert_eq!(
                (f.link[0].min(f.link[1]), f.link[0].max(f.link[1])),
                waist,
                "seed {seed}: there is only one bridge to cut"
            );
        }
    }
}

/// On `core_edge` the bridges outnumber the core links, so `Allow` alone
/// produces a genuine mix — which is the case for having three states
/// rather than a boolean.
#[test]
fn core_edge_under_allow_cuts_both_kinds_of_link() {
    let mut req = worldgen::Request::new("ce", Family::CoreEdge, 1, 24);
    req.extra_links = Some(0);
    let world = worldgen::generate(&req).expect("generates");
    let cut = cuttable(&world);

    let mut saw_bridge = 0;
    let mut saw_core = 0;
    for seed in 0..8u64 {
        let mut r = failures::Request::new(seed, 8);
        r.recovery_budget_ms = 300;
        r.first_event_ms = 600;
        r.partitions = failures::Partitions::Allow;
        let sched = failures::generate(&world, &r).expect("cuts a schedule");
        sched.validate(&world).expect("its own validator accepts it");
        for f in &sched.failures {
            let e = (f.link[0].min(f.link[1]), f.link[0].max(f.link[1]));
            if cut.contains(&e) {
                saw_core += 1;
            } else {
                saw_bridge += 1;
            }
        }
    }
    assert!(saw_bridge > 0, "allow should reach the uplinks");
    assert!(saw_core > 0, "and should still use the core links");
}

/// Refused, not quietly downgraded: a schedule that silently came back
/// without the partition it was asked for would hide the misconfiguration.
#[test]
fn partitioning_a_two_edge_connected_world_is_refused_rather_than_silently_relaxed() {
    let req = worldgen::Request::new("rc", Family::RingChords, 3, 12);
    let world = worldgen::generate(&req).expect("generates");
    let mut r = failures::Request::new(1, 4);
    r.partitions = failures::Partitions::Only;
    assert!(failures::generate(&world, &r).is_err());
}

/// The compatibility promise, tested rather than asserted in a comment:
/// a schedule that partitions nothing writes the bytes it always did.
#[test]
fn a_schedule_that_partitions_nothing_says_nothing_about_partitions() {
    let req = worldgen::Request::new("g", Family::Grid, 3, 12);
    let world = worldgen::generate(&req).expect("generates");
    let sched = failures::generate(&world, &failures::Request::new(2, 4)).expect("cuts");
    assert!(
        !sched.to_toml().contains("allow_partition"),
        "the key should not appear at all:\n{}",
        sched.to_toml()
    );

    // And a file without the key loads as forbidding, through the same path
    // a schedule off disk takes.
    let dir = tempfile::tempdir().expect("temp dir");
    let p = dir.path().join("s.toml");
    std::fs::write(&p, sched.to_toml()).expect("writes");
    let back = Schedule::load(&p).expect("re-loads");
    assert!(!back.schedule.allow_partition);
}

#[test]
fn partitions_round_trips_through_its_own_name() {
    for p in failures::Partitions::ALL {
        assert_eq!(
            p.as_str().parse::<failures::Partitions>(),
            Ok(p),
            "{p} should round-trip"
        );
    }
    assert!("sometimes".parse::<failures::Partitions>().is_err());
}
