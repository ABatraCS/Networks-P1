//! Inspect the actual simulator's initial A4 inputs without running traffic.
//! Used by tools/a4_round1/sim.py to check reconstructed borders and routes.
use competitive_net_sim::{a4, sim::Simulator, world::World};
use std::{collections::BTreeMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args().nth(1).ok_or("expected world.toml")?);
    let seat: u32 = std::env::args()
        .nth(2)
        .ok_or("expected AS number")?
        .parse()?;
    let mut world = World::load(&path)?;
    let traffic_only = std::env::args().nth(3).as_deref() == Some("--traffic-only");
    if traffic_only {
        world.world.seed = std::env::args()
            .nth(4)
            .ok_or("expected traffic seed")?
            .parse()?;
    }
    let spec = world.a4.as_ref().ok_or("not an A4 world")?;
    let mut sim = Simulator::new();
    let handles = world.build(&mut sim)?;
    if traffic_only {
        // A4 sources are open-loop: count their exact generated packets
        // without simulating queues or inventing other teams' programs.
        let until = std::time::Duration::from_millis(world.params.duration_ms);
        for app in sim.apps.values_mut() {
            let mut now = std::time::Duration::ZERO;
            while now <= until {
                match app.tick(now).next {
                    Some(delay) => now += delay,
                    None => break,
                }
            }
        }
        let statements = a4::statement(&world, &sim, &[]);
        let offered: Vec<_> = statements
            .iter()
            .map(|s| {
                serde_json::json!({
                    "as_id": s.as_id, "offered_mb": s.offered_mb,
                })
            })
            .collect();
        println!("{}", serde_json::to_string(&offered)?);
        return Ok(());
    }
    let mut policies: BTreeMap<u32, Box<dyn a4::policy::Policy>> = BTreeMap::new();
    let mut cache = BTreeMap::new();
    for row in &spec.ases {
        let program = path.parent().unwrap().join(&row.program);
        if !cache.contains_key(&program) {
            let wasm = std::fs::read(&program)?;
            cache.insert(program.clone(), a4::policy::WasmPolicy::new(&wasm)?);
        }
        if let Some(policy) = &cache[&program] {
            policies.insert(row.id, Box::new(policy.clone()));
        }
    }
    let routing = a4::prepare(&world, &handles, &mut sim, &mut policies)?;
    let switch = world
        .switches
        .iter()
        .find(|s| s.as_id == seat)
        .ok_or("unknown AS")?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "info": sim.a4_info[&switch.id],
            "routes_settled": routing.settled,
            "policy_failures": routing.failed,
        }))?
    );
    Ok(())
}
