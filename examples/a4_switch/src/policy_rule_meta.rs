//! Which world and partner each export rule in policy_rules.rs belongs to.
//! Policy input has no world number, so a rule fires wherever our seat
//! matches; the tests pin that set of worlds to the one declared here.

/// Our AS number in W1..W4.
#[allow(dead_code)] // read by tests
pub const OUR_AS_BY_WORLD: [u32; 4] = [5, 29, 13, 13];

pub struct RuleMeta {
    pub id: &'static str,
    pub world: u8,
    pub also_fires_in: &'static [u8],
    #[allow(dead_code)] // read by a4_export_audit
    pub partner_as: u32,
    #[allow(dead_code)]
    pub partner_team: &'static str,
    #[allow(dead_code)]
    pub needs_label: &'static str,
}

pub const RULE_META: &[RuleMeta] = &[
    RuleMeta { id: "W2-EXPORT-001", world: 2, also_fires_in: &[], partner_as: 19, partner_team: "123455", needs_label: "transit" },
    RuleMeta { id: "W2-EXPORT-002", world: 2, also_fires_in: &[], partner_as: 14, partner_team: "RedBull", needs_label: "transit" },
    RuleMeta { id: "W1-EXPORT-001", world: 1, also_fires_in: &[], partner_as: 10, partner_team: "LAN Lords", needs_label: "peer" },
    RuleMeta { id: "W1-EXPORT-002", world: 1, also_fires_in: &[], partner_as: 10, partner_team: "LAN Lords", needs_label: "peer" },
    RuleMeta { id: "W4-EXPORT-001", world: 4, also_fires_in: &[3], partner_as: 18, partner_team: "Rapid Otters", needs_label: "transit" },
    RuleMeta { id: "W4-EXPORT-002", world: 4, also_fires_in: &[3], partner_as: 18, partner_team: "Rapid Otters", needs_label: "transit" },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy_rules::{LOCAL_ONLY_NEIGHBOURS, PEER_SWAP_EXPORTS};
    use std::collections::BTreeSet;

    fn rule_ids_and_seats() -> Vec<(&'static str, u32)> {
        let local_only = LOCAL_ONLY_NEIGHBOURS.iter().map(|rule| (rule.id, rule.our_as));
        let peer_swap = PEER_SWAP_EXPORTS.iter().map(|rule| (rule.id, rule.our_as));
        local_only.chain(peer_swap).collect()
    }

    #[test]
    fn every_rule_has_meta_and_every_meta_has_a_rule() {
        let rule_ids: BTreeSet<&str> = rule_ids_and_seats().iter().map(|(id, _)| *id).collect();
        let meta_ids: BTreeSet<&str> = RULE_META.iter().map(|meta| meta.id).collect();
        let without_meta: Vec<_> = rule_ids.difference(&meta_ids).collect();
        let without_rule: Vec<_> = meta_ids.difference(&rule_ids).collect();
        assert!(without_meta.is_empty(), "rules without meta: {without_meta:?}");
        assert!(without_rule.is_empty(), "meta without rules: {without_rule:?}");
    }

    #[test]
    fn every_rule_fires_only_where_declared() {
        for (id, our_as) in rule_ids_and_seats() {
            let meta = RULE_META
                .iter()
                .find(|meta| meta.id == id)
                .unwrap_or_else(|| panic!("rule {id} has no meta"));
            let fires_in: BTreeSet<u8> = (1..=4u8)
                .filter(|world| OUR_AS_BY_WORLD[usize::from(*world) - 1] == our_as)
                .collect();
            let declared: BTreeSet<u8> = std::iter::once(meta.world)
                .chain(meta.also_fires_in.iter().copied())
                .collect();
            let undeclared: Vec<_> = fires_in.difference(&declared).collect();
            let not_firing: Vec<_> = declared.difference(&fires_in).collect();
            assert!(
                undeclared.is_empty() && not_firing.is_empty(),
                "rule {id} (our_as {our_as}): fires in undeclared worlds {undeclared:?}, \
                 declared but not firing in {not_firing:?}"
            );
        }
    }

    #[test]
    fn every_partner_as_is_a_neighbour_the_rule_names() {
        let named_ases = |id: &str| -> Vec<u32> {
            if let Some(rule) = LOCAL_ONLY_NEIGHBOURS.iter().find(|rule| rule.id == id) {
                return vec![rule.neighbour];
            }
            let rule = PEER_SWAP_EXPORTS.iter().find(|rule| rule.id == id).expect("rule exists");
            rule.to.iter().chain(rule.dests).copied().collect()
        };
        for meta in RULE_META {
            assert!(
                named_ases(meta.id).contains(&meta.partner_as),
                "{}: partner_as {} is not in the rule's neighbour, to or dests",
                meta.id,
                meta.partner_as
            );
        }
    }

    #[test]
    fn ids_are_unique() {
        let ids: Vec<&str> = rule_ids_and_seats().iter().map(|(id, _)| *id).collect();
        let unique: BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(ids.len(), unique.len(), "duplicate rule ids in {ids:?}");
        let meta_unique: BTreeSet<&str> = RULE_META.iter().map(|meta| meta.id).collect();
        assert_eq!(RULE_META.len(), meta_unique.len(), "duplicate ids in RULE_META");
    }
}
