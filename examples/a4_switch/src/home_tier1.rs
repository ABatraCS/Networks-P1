//! Avoid paying Tier-1 for our homes' low-value outbound bulk traffic.
//!
//! A4InfoW has no home/company role. Recognize only the complete ten-prefix
//! layout of the supplied worlds; an unfamiliar layout disables the filter.
//! Namespaced exact entries share T_CLASS so no pipeline stage is added.
use std::collections::BTreeSet;
use switch_program_sdk::*;

const SOURCE: u64 = 1 << 32;
const ROUTE: u64 = 1 << 33;
const BORDER: u64 = 1 << 34;

pub struct HomeTier1 {
    tier1: BTreeSet<u16>,
    blocked: BTreeSet<u64>,
}

fn home_prefixes(info: &wire::A4InfoW) -> Vec<u32> {
    if !(1..=255).contains(&info.as_id) || info.own.len() != 10 {
        return vec![];
    }
    let base = 0x0a00_0000 | (info.as_id << 16);
    let expected: BTreeSet<_> = [
        (1, 1),
        (2, 2),
        (3, 3),
        (129, 1),
        (130, 2),
        (131, 3),
        (17, 1),
        (18, 2),
        (19, 3),
        (32, 4),
    ]
    .into_iter()
    .map(|(site, class)| (base | (site << 8), 24, class))
    .collect();
    let actual: BTreeSet<_> = info.own.iter().map(|p| (p.addr, p.len, p.class)).collect();
    if actual != expected {
        return vec![];
    }
    [1, 2, 129, 130]
        .into_iter()
        .map(|site| base | (site << 8))
        .collect()
}

fn entry(key: u64, drop: bool) -> TableEntry {
    TableEntry {
        id: wire::EntryIdW(key),
        key,
        prefix_len: 64,
        priority: 0,
        action: if drop {
            TableAction::Drop
        } else {
            TableAction::SetMeta {
                key: wire::MetaKeyW(14),
                value: 1,
            }
        },
    }
}

impl HomeTier1 {
    pub fn configure(
        setup: &mut ProgramSetup,
        info: &wire::A4InfoW,
        me: u32,
        installed: &[(u64, u32, u8, u16)],
    ) -> Self {
        let homes = home_prefixes(info);
        let tier1 = info
            .borders
            .iter()
            .filter(|b| b.switch == me && b.rel == wire::A4_TIER1)
            .map(|b| b.port)
            .collect();
        let mut filter = Self {
            tier1,
            blocked: BTreeSet::new(),
        };
        if homes.is_empty() {
            filter.tier1.clear();
        }
        for prefix in homes {
            setup.add_entry(
                crate::router::T_CLASS,
                entry(SOURCE | u64::from(prefix), false),
            );
        }
        // Never classify foreign ingress as a locally originated request.
        for b in info.borders.iter().filter(|b| b.switch == me) {
            setup.add_entry(
                crate::router::T_CLASS,
                entry(BORDER | u64::from(b.port), false),
            );
        }
        for &(id, _, _, port) in installed {
            if filter.tier1.contains(&port) && id < SOURCE {
                setup.add_entry(crate::router::T_CLASS, entry(ROUTE | id, true));
                filter.blocked.insert(id);
            }
        }
        filter
    }

    /// Install new guards before publishing routes; retire old guards after
    /// deleting old routes. Route IDs are never reused, so stale guards cannot
    /// accidentally attach to a peer/internal route during config-pipe delay.
    pub fn sync(&mut self, installed: &[(u64, u32, u8, u16)]) -> (Vec<Action>, Vec<Action>) {
        let next: BTreeSet<_> = installed
            .iter()
            .filter(|(id, _, _, p)| *id < SOURCE && self.tier1.contains(p))
            .map(|r| r.0)
            .collect();
        let before = next
            .difference(&self.blocked)
            .map(|id| actions::install_entry(crate::router::T_CLASS, entry(ROUTE | id, true)))
            .collect();
        let after = self
            .blocked
            .difference(&next)
            .map(|id| actions::delete_entry(crate::router::T_CLASS, ROUTE | id))
            .collect();
        self.blocked = next;
        (before, after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_or_mixed_identity_is_not_treated_as_home() {
        let mut info = wire::A4InfoW {
            as_id: 1,
            ..Default::default()
        };
        for (site, class) in [
            (1, 1),
            (2, 2),
            (3, 3),
            (129, 1),
            (130, 2),
            (131, 3),
            (17, 1),
            (18, 2),
            (19, 3),
            (32, 4),
        ] {
            info.own.push(wire::A4PrefixW {
                addr: 0x0a01_0000 | site << 8,
                len: 24,
                class,
                switch: 13,
                port: site as u16,
            });
        }
        assert_eq!(
            home_prefixes(&info),
            vec![0x0a01_0100, 0x0a01_0200, 0x0a01_8100, 0x0a01_8200]
        );
        info.own[0].class = wire::A4_VIDEO;
        assert!(home_prefixes(&info).is_empty());
        info.own[0].class = wire::A4_WEB;
        info.own.pop();
        assert!(home_prefixes(&info).is_empty());
    }

    #[test]
    fn replacing_an_exit_prepares_new_guards_and_retires_old_guards() {
        let mut f = HomeTier1 {
            tier1: BTreeSet::from([4]),
            blocked: BTreeSet::from([1000]),
        };
        let (before, after) = f.sync(&[(1001, 0, 0, 4), (1002, 0x0a02_0000, 16, 3)]);
        assert!(
            matches!(&before[..], [Action::InstallTableEntry { entry, .. }] if entry.id.0 == ROUTE | 1001)
        );
        assert!(
            matches!(&after[..], [Action::DeleteTableEntry { entry_id, .. }] if entry_id.0 == ROUTE | 1000)
        );
        assert_eq!(f.blocked, BTreeSet::from([1001]));
    }
}
