//! Border ledger: bytes per neighbour AS, direction, meter epoch and class.
//! Same keys as the website's meter readings, so the two can be compared.
use crate::crossings::{Crossing, Direction};
use crate::view::WorldView;
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub packets: u64,
    pub bytes: u64,
}

#[derive(Default)]
pub struct Ledger {
    pub rows: BTreeMap<(u32, Direction, u64, String), Tally>,
}

impl Ledger {
    pub fn add(&mut self, crossing: &Crossing, view: &WorldView) {
        let epoch = crossing.at_ns / view.epoch_ns;
        let key = (
            crossing.neighbour_as,
            crossing.direction,
            epoch,
            crossing.class.clone(),
        );
        let tally = self.rows.entry(key).or_default();
        tally.packets += 1;
        tally.bytes += crossing.bytes;
    }

    pub fn to_csv(&self, view: &WorldView) -> String {
        let header = "neighbour_as,direction,epoch,class,packets,sim_bytes,real_mb\n".to_string();
        self.rows
            .iter()
            .fold(header, |csv, ((neighbour, direction, epoch, class), t)| {
                csv + &format!(
                    "{neighbour},{},{epoch},{class},{},{},{:.6}\n",
                    direction.label(),
                    t.packets,
                    t.bytes,
                    view.real_mb(t.bytes)
                )
            })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::view::tests::practice_world;

    pub fn crossing(
        neighbour_as: u32,
        direction: Direction,
        at_ns: u64,
        class: &str,
        src: Option<u32>,
        dst: Option<u32>,
    ) -> Crossing {
        Crossing {
            neighbour_as,
            direction,
            at_ns,
            class: class.into(),
            bytes: 1_000,
            src,
            dst,
        }
    }

    fn ledger_of(crossings: &[Crossing]) -> (Ledger, WorldView) {
        let view = WorldView::new(&practice_world(), 1).unwrap();
        let mut ledger = Ledger::default();
        crossings.iter().for_each(|c| ledger.add(c, &view));
        (ledger, view)
    }

    #[test]
    fn crossings_add_up_by_neighbour_direction_epoch_and_class() {
        let (ledger, _) = ledger_of(&[
            crossing(4, Direction::In, 10, "Web", None, None),
            crossing(4, Direction::In, 20, "Web", None, None),
            crossing(4, Direction::Out, 30, "Web", None, None),
            crossing(4, Direction::In, 40, "Calls", None, None),
        ]);
        let web_in = ledger.rows[&(4, Direction::In, 0, "Web".to_string())];
        assert_eq!(
            web_in,
            Tally {
                packets: 2,
                bytes: 2_000
            }
        );
        assert_eq!(ledger.rows.len(), 3);
    }

    #[test]
    fn a_crossing_is_filed_under_the_epoch_it_arrived_in() {
        let (ledger, _) = ledger_of(&[
            crossing(100, Direction::Out, 4_999_999_999, "Web", None, None),
            crossing(100, Direction::Out, 5_000_000_000, "Web", None, None),
        ]);
        let epochs: Vec<u64> = ledger.rows.keys().map(|k| k.2).collect();
        assert_eq!(epochs, vec![0, 1]);
    }

    #[test]
    fn csv_has_a_header_and_real_megabits_per_row() {
        let (ledger, view) = ledger_of(&[crossing(4, Direction::In, 10, "Web", None, None)]);
        assert_eq!(
            ledger.to_csv(&view),
            "neighbour_as,direction,epoch,class,packets,sim_bytes,real_mb\n4,in,0,Web,1,1000,0.080000\n"
        );
    }
}
