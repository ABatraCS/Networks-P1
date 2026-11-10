//! The world as one AS sees it: switch owners, which AS and class an
//! address belongs to, and the round's prices and units.
use competitive_net_sim::world::{Prefix, World};
use std::collections::BTreeMap;

/// Class name for packets no app sent (controller hellos, probes).
pub const CONTROL: &str = "control";

pub struct WorldView {
    pub our_as: u32,
    pub tier1_as: u32,
    pub tier1_price: f64,
    pub mb_scale: f64,
    pub epoch_ns: u64,
    owner: BTreeMap<u32, u32>,
    /// App prefixes (owner of the app's switch) first, then AS blocks.
    as_prefixes: Vec<(Prefix, u32)>,
    app_classes: Vec<(Prefix, String)>,
}

impl WorldView {
    pub fn new(world: &World, our_as: u32) -> Result<Self, String> {
        let spec = world.a4.as_ref().ok_or("the world has no [a4] section")?;
        if !spec.ases.iter().any(|a| a.id == our_as) {
            return Err(format!("AS {our_as} is not in this world"));
        }
        let parse = |s: &str| Prefix::parse(s).map_err(|e| format!("prefix {s}: {e}"));
        let owner: BTreeMap<u32, u32> = world.switches.iter().map(|s| (s.id, s.as_id)).collect();
        let app_owners = world
            .apps
            .iter()
            .filter_map(|a| owner.get(&a.switch).map(|o| (a.prefix.as_str(), *o)));
        let blocks = spec
            .ases
            .iter()
            .flat_map(|a| a.blocks.iter().map(move |b| (b.prefix.as_str(), a.id)));
        let as_prefixes = app_owners
            .chain(blocks)
            .map(|(prefix, id)| parse(prefix).map(|p| (p, id)))
            .collect::<Result<_, _>>()?;
        let class_name: BTreeMap<u8, &str> = spec
            .classes
            .iter()
            .map(|c| (c.id, c.name.as_str()))
            .collect();
        let app_classes = world
            .apps
            .iter()
            .filter_map(|app| {
                let row = spec.apps.iter().find(|r| r.id == app.id)?;
                Some((app, class_name.get(&row.class).copied().unwrap_or(CONTROL)))
            })
            .map(|(app, class)| parse(&app.prefix).map(|p| (p, class.to_string())))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            our_as,
            tier1_as: spec.tier1_as,
            tier1_price: spec.tier1_price,
            mb_scale: spec.mb_scale,
            epoch_ns: spec.epoch_ms * 1_000_000,
            owner,
            as_prefixes,
            app_classes,
        })
    }

    pub fn owner(&self, switch: u32) -> Option<u32> {
        self.owner.get(&switch).copied()
    }

    pub fn as_of_ip(&self, ip: u32) -> Option<u32> {
        self.as_prefixes
            .iter()
            .find(|(p, _)| holds(p, ip))
            .map(|(_, id)| *id)
    }

    pub fn class_of_source(&self, ip: u32) -> &str {
        self.app_classes
            .iter()
            .find(|(p, _)| holds(p, ip))
            .map_or(CONTROL, |(_, c)| c.as_str())
    }

    /// Simulated bytes as the real Mb that statements and fees use.
    pub fn real_mb(&self, sim_bytes: u64) -> f64 {
        sim_bytes as f64 * 8.0 / 1e6 / self.mb_scale
    }
}

fn holds(prefix: &Prefix, ip: u32) -> bool {
    let mask = if prefix.len == 0 {
        0
    } else {
        u32::MAX << (32 - prefix.len)
    };
    (ip ^ prefix.addr) & mask == 0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn practice_world() -> World {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../worlds/practice/practice.toml"
        );
        World::load(path).expect("practice world loads")
    }

    fn ip(a: u8, b: u8, c: u8, d: u8) -> u32 {
        u32::from_be_bytes([a, b, c, d])
    }

    #[test]
    fn switches_belong_to_the_as_named_in_the_world() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        assert_eq!(view.owner(13), Some(1));
        assert_eq!(view.owner(41), Some(4));
        assert_eq!(view.owner(1000), Some(100));
        assert_eq!(view.owner(9999), None);
    }

    #[test]
    fn an_address_belongs_to_the_as_whose_block_holds_it() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        assert_eq!(view.as_of_ip(ip(10, 1, 1, 1)), Some(1));
        assert_eq!(view.as_of_ip(ip(10, 4, 130, 1)), Some(4));
        assert_eq!(view.as_of_ip(ip(192, 168, 0, 1)), None);
    }

    #[test]
    fn an_app_outside_every_block_belongs_to_its_switchs_owner() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        // App 161 hangs off the Tier-1 switch with 10.250.1.0/24.
        assert_eq!(view.as_of_ip(ip(10, 250, 1, 1)), Some(100));
    }

    #[test]
    fn a_source_address_takes_its_apps_class_or_control() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        assert_eq!(view.class_of_source(ip(10, 1, 1, 1)), "Web");
        assert_eq!(view.class_of_source(ip(10, 1, 3, 1)), "Calls");
        assert_eq!(view.class_of_source(ip(10, 1, 0, 0)), CONTROL);
    }

    #[test]
    fn simulated_bytes_scale_to_real_megabits() {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        // mb_scale 0.1: 1,000 simulated bytes stand for 80,000 real bits.
        assert!((view.real_mb(1_000) - 0.08).abs() < 1e-12);
        assert_eq!(view.epoch_ns, 5_000_000_000);
        assert_eq!(view.tier1_as, 100);
    }

    #[test]
    fn an_as_missing_from_the_world_is_an_error() {
        assert!(WorldView::new(&practice_world(), 77).is_err());
    }
}
