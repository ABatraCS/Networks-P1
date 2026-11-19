//! Evaluate export decisions from the actual repository policy, without running a world.
//! Inputs are hypothetical or recorded selected routes, never a claim of deployment.
extern crate self as switch_program_sdk;
pub use switch_program_types as wire;

#[path = "../../examples/a4_switch/src/policy_rules.rs"]
mod policy_rules;
#[path = "../../examples/a4_switch/src/policy_rule_meta.rs"]
mod policy_rule_meta;
#[allow(dead_code)]
#[path = "../../examples/a4_switch/src/policy.rs"]
mod policy;

use std::io::{self, Read};

fn rule_json(
    id: &str,
    kind: &str,
    our_as: u32,
    extra: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let meta = policy_rule_meta::RULE_META
        .iter()
        .find(|meta| meta.id == id)
        .ok_or_else(|| format!("rule {id} has no entry in RULE_META"))?;
    let mut rule = serde_json::json!({
        "id": id, "kind": kind, "our_as": our_as, "world": meta.world,
        "also_fires_in": meta.also_fires_in, "partner_as": meta.partner_as,
        "partner_team": meta.partner_team, "needs_label": meta.needs_label,
    });
    rule.as_object_mut().expect("object").extend(extra.as_object().expect("object").clone());
    Ok(rule)
}

fn all_rules_json() -> Result<Vec<serde_json::Value>, String> {
    let local_only = policy_rules::LOCAL_ONLY_NEIGHBOURS.iter().map(|rule| {
        rule_json(rule.id, "local_only", rule.our_as, serde_json::json!({ "neighbour": rule.neighbour }))
    });
    let peer_swap = policy_rules::PEER_SWAP_EXPORTS.iter().map(|rule| {
        rule_json(rule.id, "peer_swap", rule.our_as, serde_json::json!({ "to": rule.to, "dests": rule.dests }))
    });
    local_only.chain(peer_swap).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(unknown) = args.iter().find(|arg| arg.as_str() != "--rules") {
        eprintln!("a4_export_audit: unknown argument {unknown:?}; the only option is --rules");
        std::process::exit(2);
    }
    if !args.is_empty() {
        println!("{}", serde_json::to_string(&all_rules_json()?)?);
        return Ok(());
    }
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
