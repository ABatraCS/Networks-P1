//! A truth build's PORT_TRAFFIC, every cell in every second.
//!
//! With BY_PORT a switch sends a slot's cell only when it moves (see
//! `HOLD_PCT`), a zero cell when it stops, and every cell that moved again
//! each TRAFFIC_REFRESH_S seconds. `filled` carries each cell forward to the
//! seconds between, per switch, and drops the zero cells. A second's cells
//! may span records (MAX_CELLS); the held ones go in its first. A move is
//! sent in its second and the next, so a lost record costs only its own.

use crate::{Cell, Record, CLASS_NEW, TRAFFIC_REFRESH_S};
use std::collections::{BTreeMap, HashMap, HashSet};

/// `records` with every PORT_TRAFFIC holding each cell sent before it, back
/// to its switch's last refresh, that its second did not send again.
pub fn filled(records: Vec<Record>) -> Vec<Record> {
    let sent: HashMap<(u8, u16), HashSet<(u8, u8)>> = records
        .iter()
        .filter_map(|r| if let Record::PortTraffic { switch, sec, cells } = r { Some(((*switch, *sec), cells)) } else { None })
        .fold(HashMap::new(), |mut sent, (key, cells)| {
            sent.entry(key).or_insert_with(HashSet::new).extend(cells.iter().map(|c| (c.cust, c.class)));
            sent
        });
    let mut held: HashMap<u8, BTreeMap<(u8, u8), Cell>> = HashMap::new();
    let mut begun: HashSet<(u8, u16)> = HashSet::new();
    records
        .into_iter()
        .map(|r| {
            let Record::PortTraffic { switch, sec, cells } = r else {
                return r;
            };
            let at_switch = held.entry(switch).or_default();
            let first = begun.insert((switch, sec));
            if first && sec % TRAFFIC_REFRESH_S == 0 {
                at_switch.clear();
            }
            let carried: Vec<Cell> = if first { at_switch.values().filter(|c| !sent[&(switch, sec)].contains(&(c.cust, c.class))).copied().collect() } else { Vec::new() };
            for c in cells.iter().filter(|c| c.class != CLASS_NEW) {
                match c.pkts {
                    0 => at_switch.remove(&(c.cust, c.class)),
                    _ => at_switch.insert((c.cust, c.class), *c),
                };
            }
            let cells = cells.into_iter().filter(|c| c.pkts > 0).chain(carried).collect();
            Record::PortTraffic { switch, sec, cells }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(cust: u8, class: u8, pkts: u16) -> Cell {
        Cell { cust, class, pkts, bytes: pkts as u32 * 1_000 }
    }

    fn port_traffic(switch: u8, sec: u16, cells: Vec<Cell>) -> Record {
        Record::PortTraffic { switch, sec, cells }
    }

    #[test]
    fn a_held_cell_repeats_until_it_changes() {
        let log = vec![port_traffic(1, 1, vec![cell(100, 1, 50)]), port_traffic(1, 2, vec![]), port_traffic(1, 3, vec![cell(100, 1, 80)])];
        assert_eq!(filled(log), vec![port_traffic(1, 1, vec![cell(100, 1, 50)]), port_traffic(1, 2, vec![cell(100, 1, 50)]), port_traffic(1, 3, vec![cell(100, 1, 80)])]);
    }

    #[test]
    fn a_zero_cell_ends_a_held_one_and_is_dropped() {
        let log = vec![port_traffic(1, 1, vec![cell(100, 1, 50)]), port_traffic(1, 2, vec![cell(100, 1, 0)]), port_traffic(1, 3, vec![])];
        assert_eq!(filled(log), vec![port_traffic(1, 1, vec![cell(100, 1, 50)]), port_traffic(1, 2, vec![]), port_traffic(1, 3, vec![])]);
    }

    #[test]
    fn a_refresh_second_drops_every_cell_it_does_not_send() {
        let refresh = TRAFFIC_REFRESH_S;
        let log = vec![port_traffic(1, refresh - 1, vec![cell(100, 1, 50), cell(101, 2, 9)]), port_traffic(1, refresh, vec![cell(101, 2, 9)])];
        assert_eq!(filled(log)[1], port_traffic(1, refresh, vec![cell(101, 2, 9)]));
    }

    #[test]
    fn new_connection_cells_are_never_held() {
        let log = vec![port_traffic(1, 1, vec![cell(100, CLASS_NEW, 5)]), port_traffic(1, 2, vec![])];
        assert_eq!(filled(log)[1], port_traffic(1, 2, vec![]));
    }

    #[test]
    fn cells_are_held_per_switch() {
        let log = vec![port_traffic(1, 1, vec![cell(100, 1, 50)]), port_traffic(2, 1, vec![]), port_traffic(2, 2, vec![])];
        assert_eq!(filled(log)[2], port_traffic(2, 2, vec![]));
    }

    #[test]
    fn a_second_over_two_records_holds_its_cells_once() {
        let log = vec![
            port_traffic(1, 1, vec![cell(100, 1, 50), cell(101, 1, 7)]),
            port_traffic(1, 2, vec![cell(101, 1, 0)]),
            port_traffic(1, 2, vec![cell(102, 1, 3)]),
        ];
        let filled = filled(log);
        assert_eq!(filled[1], port_traffic(1, 2, vec![cell(100, 1, 50)]));
        assert_eq!(filled[2], port_traffic(1, 2, vec![cell(102, 1, 3)]));
    }

    #[test]
    fn claim_build_traffic_is_left_as_it_is() {
        let log = vec![Record::Traffic { switch: 1, sec: 1, cells: vec![cell(1, 1, 50)] }, Record::Traffic { switch: 1, sec: 2, cells: vec![] }];
        assert_eq!(filled(log.clone()), log);
    }
}
