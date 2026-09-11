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

#[test]
fn every_family_generates_a_valid_two_edge_connected_world() {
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

                // No bridges: every single link can fail without splitting
                // the world, which is what the schedule validator demands.
                for l in &world.links {
                    let mut down = BTreeSet::new();
                    down.insert((l.a.min(l.b), l.a.max(l.b)));
                    assert!(
                        world.connected_without(&down),
                        "{family} seed {seed}: link {}-{} is a bridge",
                        l.a,
                        l.b
                    );
                }
            }
        }
    }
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
