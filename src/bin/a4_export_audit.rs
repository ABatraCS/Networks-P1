//! Evaluate export decisions from the actual repository policy, without running a world.
//! Inputs are hypothetical or recorded selected routes, never a claim of deployment.
extern crate self as switch_program_sdk;
pub use switch_program_types as wire;

#[path = "../../examples/a4_switch/src/policy_rules.rs"]
mod policy_rules;
#[allow(dead_code)]
#[path = "../../examples/a4_switch/src/policy.rs"]
mod policy;

use std::io::{self, Read};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let queries: Vec<wire::AnnounceInputW> = serde_json::from_str(&input)?;
    let results: Vec<_> = queries.iter().map(|q| {
        // The platform filters these before calling announce (src/a4/mod.rs).
        let blocked = q.dest == q.to || q.route.as_path.contains(&q.to)
            || q.route.rel == wire::A4_TIER1
            || !matches!(q.to_rel, wire::A4_PEER | wire::A4_CUSTOMER | wire::A4_PROVIDER)
            || q.route.rel == wire::A4_BACKUP;
        serde_json::json!({
            "usual": !blocked && wire::usual_announce(q),
            "current": !blocked && policy::announce(q),
            "platform_blocked": blocked,
        })
    }).collect();
    println!("{}", serde_json::json!({
        "results": results,
        "policy_source": include_str!("../../examples/a4_switch/src/policy.rs"),
        "rules_source": include_str!("../../examples/a4_switch/src/policy_rules.rs"),
    }));
    Ok(())
}
