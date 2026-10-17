//! What the grader's own placement is for a world: each customer's menu and
//! the path `assign_paths` hands it, at a given load. The switch's copy of
//! the algorithm (examples/our_switch, PLAN_TE.md step 3) must reproduce
//! this output.
//!
//!     cargo run --bin te_oracle -- worlds/practice/a2p2-dumb-003.toml [load_scale] [--min-ask-mbps X] [--widest]
//!
//! `--min-ask-mbps X` (default 0) leaves customers asking less than X
//! Mbit/s (at this load) out of the greedy, as the switch does (PLAN_TE.md
//! T11); they print as "(shortest, tiny)". Steam is never tiny.
//!
//! `--widest` prints the switch's own rule instead of the grader's greedy:
//! each customer, on its own, takes the path in its menu whose thinnest
//! link is widest; ties to fewer hops, then to the first in menu order
//! (switch-id sequence). Other customers play no part in it.

use competitive_net_sim::floors::{assign_paths, path_menu};
use competitive_net_sim::world::{Preset, World};
use std::collections::BTreeMap;
use std::env;

fn main() {
    let usage = "usage: te_oracle <world.toml> [load_scale] [--min-ask-mbps X] [--widest]";
    let mut args: Vec<String> = env::args().skip(1).collect();
    let widest = args.iter().any(|a| a == "--widest");
    args.retain(|a| a != "--widest");
    let mut min_ask_mbps = 0.0f64;
    if let Some(k) = args.iter().position(|a| a == "--min-ask-mbps") {
        min_ask_mbps = args.get(k + 1).and_then(|s| s.parse().ok()).expect(usage);
        args.drain(k..k + 2);
    }
    let path = args.first().expect(usage);
    let load: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let world = World::load(path).expect("load world");

    let mut adj: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let default_cap = (world.params.link_capacity_mbps * 1_000_000) as f64;
    let mut cap_of: BTreeMap<(u32, u32), f64> = BTreeMap::new();
    for l in &world.links {
        adj.entry(l.a).or_default().push(l.b);
        adj.entry(l.b).or_default().push(l.a);
        let c = l.capacity_mbps.map(|m| (m * 1_000_000) as f64).unwrap_or(default_cap);
        cap_of.insert((l.a, l.b), c);
        cap_of.insert((l.b, l.a), c);
    }
    let slack = world.floors.as_ref().and_then(|f| f.detour_hops).unwrap_or(2) as usize;
    let switch_of: BTreeMap<u32, u32> = world.apps.iter().map(|a| (a.id, a.switch)).collect();

    // Same customer set and order as floors.rs: apps with a preset, world order.
    let customers: Vec<_> = world.apps.iter().filter(|a| a.preset.is_some()).collect();
    let mut dirs: BTreeMap<(u32, u32), usize> = BTreeMap::new();
    let mut menus: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut raw_menus: Vec<Vec<Vec<(u32, u32)>>> = Vec::new();
    let mut demands: Vec<Option<f64>> = Vec::new();
    for c in &customers {
        let dst = c.peer.and_then(|p| switch_of.get(&p).copied());
        let menu = match dst {
            Some(d) => path_menu(&adj, c.switch, d, slack),
            None => Vec::new(),
        };
        let idx_menu = menu
            .iter()
            .map(|p| {
                p.iter()
                    .map(|d| {
                        let n = dirs.len();
                        *dirs.entry(*d).or_insert(n)
                    })
                    .collect()
            })
            .collect();
        menus.push(idx_menu);
        raw_menus.push(menu);
        demands.push(match c.preset {
            Some(Preset::Steam) => None,
            _ => Some(c.rate_mbps.unwrap_or(0.0) * 1_000_000.0 * load),
        });
    }
    let mut caps = vec![0.0; dirs.len()];
    for (d, i) in &dirs {
        caps[*i] = cap_of.get(d).copied().unwrap_or(default_cap);
    }
    // Tiny customers are left out of the greedy entirely; the rest keep
    // their relative order, which is what the index tie-break sees.
    let tiny: Vec<bool> = demands.iter().map(|d| d.is_some_and(|d| d < min_ask_mbps * 1e6)).collect();
    let kept: Vec<usize> = (0..customers.len()).filter(|&i| !tiny[i]).collect();
    let kept_demands: Vec<Option<f64>> = kept.iter().map(|&i| demands[i]).collect();
    let kept_menus: Vec<Vec<Vec<usize>>> = kept.iter().map(|&i| menus[i].clone()).collect();
    let kept_chosen = if widest {
        // The menu is shortest first, then by node order, so the first path
        // with the widest bottleneck is also the tie-break's choice.
        let thinnest = |p: &Vec<usize>| p.iter().map(|&l| caps[l]).fold(f64::INFINITY, f64::min);
        kept_menus
            .iter()
            .map(|menu| {
                let mut best: Option<&Vec<usize>> = None;
                for p in menu {
                    if best.is_none_or(|b| thinnest(p) > thinnest(b)) {
                        best = Some(p);
                    }
                }
                best.cloned().unwrap_or_default()
            })
            .collect()
    } else {
        assign_paths(&kept_demands, &kept_menus, &caps)
    };
    let mut chosen: Vec<Vec<usize>> = vec![Vec::new(); customers.len()];
    for (k, &i) in kept.iter().enumerate() {
        chosen[i] = kept_chosen[k].clone();
    }

    println!(
        "# {} load x{} slack {} min_ask {} Mbit/s rule {}",
        world.world.name,
        load,
        slack,
        min_ask_mbps,
        if widest { "widest" } else { "greedy" }
    );
    println!("# app  sw->sw  preset       ask_mbps  menu  chosen path (thinnest link Mbit/s)   [shortest hops]");
    for (i, c) in customers.iter().enumerate() {
        let dst = c.peer.and_then(|p| switch_of.get(&p).copied());
        let ask = demands[i].map(|d| format!("{:.2}", d / 1e6)).unwrap_or("inf".into());
        let path: Vec<(u32, u32)> = chosen[i].iter().map(|&l| *dirs.iter().find(|(_, j)| **j == l).unwrap().0).collect();
        let thin = path.iter().map(|d| cap_of[d]).fold(f64::INFINITY, f64::min);
        let mut nodes: Vec<String> = path.first().map(|d| vec![d.0.to_string()]).unwrap_or_default();
        nodes.extend(path.iter().map(|d| d.1.to_string()));
        let shortest = raw_menus[i].first().map(|p| p.len()).unwrap_or(0);
        if tiny[i] {
            println!(
                "  {:>3}  {:>2}->{:<3} {:<12} {:>8}  {:>4}  (shortest, tiny)  [{}]",
                c.id,
                c.switch,
                dst.map(|d| d.to_string()).unwrap_or("?".into()),
                format!("{:?}", c.preset.unwrap()).to_lowercase(),
                ask,
                raw_menus[i].len(),
                shortest,
            );
            continue;
        }
        println!(
            "  {:>3}  {:>2}->{:<3} {:<12} {:>8}  {:>4}  {} ({:.0})  [{}{}]",
            c.id,
            c.switch,
            dst.map(|d| d.to_string()).unwrap_or("?".into()),
            format!("{:?}", c.preset.unwrap()).to_lowercase(),
            ask,
            raw_menus[i].len(),
            nodes.join("-"),
            thin / 1e6,
            shortest,
            if path.len() > shortest { format!(" +{}", path.len() - shortest) } else { String::new() }
        );
    }
}
