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
