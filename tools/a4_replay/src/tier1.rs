//! Tier-1 cost map: what we pay Tier-1 for, by the AS at the other end.
//! An AS high on this list is a peering or transit candidate.
use crate::crossings::{Crossing, Direction};
use crate::view::WorldView;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Tier1Map {
    /// (remote AS, direction, class) -> simulated bytes; `None` is an
    /// address outside every AS block (control traffic).
    pub bytes: BTreeMap<(Option<u32>, Direction, String), u64>,
}

impl Tier1Map {
    pub fn add(&mut self, crossing: &Crossing, view: &WorldView) {
        if crossing.neighbour_as != view.tier1_as {
            return;
        }
        let remote_ip = match crossing.direction {
            Direction::Out => crossing.dst,
            Direction::In => crossing.src,
        };
        let remote_as = remote_ip.and_then(|ip| view.as_of_ip(ip));
        *self
            .bytes
            .entry((remote_as, crossing.direction, crossing.class.clone()))
            .or_default() += crossing.bytes;
    }

    pub fn total_mb(&self, view: &WorldView) -> f64 {
        view.real_mb(self.bytes.values().sum())
    }

    /// Rows grouped by remote AS, the AS costing the most first.
    pub fn to_csv(&self, view: &WorldView) -> String {
        let mut per_as: BTreeMap<Option<u32>, u64> = BTreeMap::new();
        self.bytes
            .iter()
            .for_each(|((remote, _, _), b)| *per_as.entry(*remote).or_default() += b);
        let mut rows: Vec<_> = self.bytes.iter().collect();
        rows.sort_by_key(|((remote, direction, class), _)| {
            (
                std::cmp::Reverse(per_as[remote]),
                *remote,
                direction.label(),
                class.clone(),
            )
        });
        let header = "remote_as,direction,class,real_mb,fee\n".to_string();
        rows.into_iter()
            .fold(header, |csv, ((remote, direction, class), bytes)| {
                let mb = view.real_mb(*bytes);
                let remote = remote.map_or("unknown".to_string(), |a| a.to_string());
                csv + &format!(
                    "{remote},{},{class},{mb:.6},{:.2}\n",
                    direction.label(),
                    mb * view.tier1_price
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::tests::crossing;
    use crate::view::tests::practice_world;

    const AS1: u32 = 0x0a01_0101;
    const AS4: u32 = 0x0a04_0101;
    const AS7: u32 = 0x0a07_0101;

    fn map_of(crossings: &[Crossing]) -> (Tier1Map, WorldView) {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        let mut map = Tier1Map::default();
        crossings.iter().for_each(|c| map.add(c, &view));
        (map, view)
    }

    #[test]
    fn outbound_tier1_traffic_is_charged_to_the_destination_as() {
        let (map, _) = map_of(&[crossing(
            100,
            Direction::Out,
            0,
            "Web",
            Some(AS1),
            Some(AS7),
        )]);
        assert_eq!(
            map.bytes.keys().collect::<Vec<_>>(),
            vec![&(Some(7), Direction::Out, "Web".to_string())]
        );
    }

    #[test]
    fn inbound_tier1_traffic_is_charged_to_the_source_as() {
        let (map, _) = map_of(&[crossing(
            100,
            Direction::In,
            0,
            "Calls",
            Some(AS7),
            Some(AS1),
        )]);
        assert_eq!(
            map.bytes.keys().collect::<Vec<_>>(),
            vec![&(Some(7), Direction::In, "Calls".to_string())]
        );
    }

    #[test]
    fn crossings_with_other_neighbours_are_not_tier1() {
        let (map, _) = map_of(&[crossing(4, Direction::Out, 0, "Web", Some(AS1), Some(AS4))]);
        assert!(map.bytes.is_empty());
    }

    #[test]
    fn control_traffic_has_no_remote_as() {
        let (map, _) = map_of(&[crossing(100, Direction::Out, 0, "control", None, None)]);
        assert_eq!(map.bytes.keys().next().unwrap().0, None);
    }

    #[test]
    fn csv_ranks_remote_ases_by_fee_with_totals_both_ways() {
        let (map, view) = map_of(&[
            crossing(100, Direction::Out, 0, "Web", Some(AS1), Some(AS4)),
            crossing(100, Direction::Out, 0, "Web", Some(AS1), Some(AS7)),
            crossing(100, Direction::In, 0, "Video", Some(AS7), Some(AS1)),
        ]);
        // 1,000 simulated bytes = 0.08 real Mb; Tier-1 charges $1.5/Mb.
        assert!((map.total_mb(&view) - 0.24).abs() < 1e-9);
        assert_eq!(
            map.to_csv(&view),
            "remote_as,direction,class,real_mb,fee\n\
             7,in,Video,0.080000,0.12\n\
             7,out,Web,0.080000,0.12\n\
             4,out,Web,0.080000,0.12\n"
        );
    }
}
