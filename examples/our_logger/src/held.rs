//! Expand CUSTOMER_DELTA and legacy PORT_TRAFFIC in chronological order.
//!
//! A truth switch sends a slot's cell only when it moves (see
//! `HOLD_PCT`), a zero cell when it stops, and every cell that moved again
//! each TRAFFIC_REFRESH_S seconds. `filled` carries each cell forward to the
//! seconds between, per switch, and drops the zero cells. A second's cells
//! may span records (MAX_CELLS); the held ones go in its first. A move is
//! sent in its second and the next, so a lost record costs only its own.

use crate::{Cell, Record, CLASS_NEW, TRAFFIC_REFRESH_S};
use std::collections::{BTreeMap, HashMap, HashSet};

/// `records` with every delta record holding each cell sent before it, back
/// to its switch's last refresh, that its second did not send again.
/// Customer deltas become ordinary Traffic; legacy port deltas remain
/// PortTraffic for resolve::by_customer. The original record order is retained.
pub fn filled(mut records: Vec<Record>) -> Vec<Record> {
    let sent: HashMap<(u8, u16), HashSet<(u8, u8)>> = records
        .iter()
        .filter_map(|r| if let Record::PortTraffic { switch, sec, cells } | Record::CustomerDelta { switch, sec, cells } = r { Some(((*switch, *sec), cells)) } else { None })
        .fold(HashMap::new(), |mut sent, (key, cells)| {
            sent.entry(key).or_insert_with(HashSet::new).extend(cells.iter().map(|c| (c.cust, c.class)));
            sent
        });
    let mut held: HashMap<u8, BTreeMap<(u8, u8), Cell>> = HashMap::new();
    let mut begun: HashSet<(u8, u16)> = HashSet::new();
    // Reports can be delayed independently. Process each switch's seconds
    // chronologically, preserving chunk order within a second and the log's
    // original record positions in the returned vector.
    let mut order: Vec<usize> = records.iter().enumerate()
        .filter_map(|(i, r)| matches!(r, Record::PortTraffic { .. } | Record::CustomerDelta { .. }).then_some(i))
        .collect();
    order.sort_by_key(|&i| match &records[i] {
        Record::PortTraffic { switch, sec, .. } | Record::CustomerDelta { switch, sec, .. } => (*switch, *sec),
        _ => unreachable!(),
    });
    for i in order {
        let (Record::PortTraffic { switch, sec, cells } | Record::CustomerDelta { switch, sec, cells }) = &mut records[i] else { unreachable!() };
        let at_switch = held.entry(*switch).or_default();
        let first = begun.insert((*switch, *sec));
        if first && *sec % TRAFFIC_REFRESH_S == 0 {
            at_switch.clear();
        }
        let carried: Vec<Cell> = if first {
            at_switch.values().filter(|c| !sent[&(*switch, *sec)].contains(&(c.cust, c.class))).copied().collect()
        } else { Vec::new() };
        for c in cells.iter().filter(|c| c.class != CLASS_NEW) {
            match c.pkts {
                0 => at_switch.remove(&(c.cust, c.class)),
                _ => at_switch.insert((c.cust, c.class), *c),
            };
        }
        cells.retain(|c| c.pkts > 0);
        cells.extend(carried);
    }
    records.into_iter().map(|r| match r {
        Record::CustomerDelta { switch, sec, cells } => Record::Traffic { switch, sec, cells },
        r => r,
    }).collect()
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
    fn late_active_report_does_not_resurrect_stopped_traffic() {
        for customer_delta in [false, true] {
            let record = |switch, sec, cells| if customer_delta {
                Record::CustomerDelta { switch, sec, cells }
            } else { port_traffic(switch, sec, cells) };
            let log = vec![
                record(1, 3, vec![cell(100, 1, 0)]),
                record(2, 2, vec![cell(101, 1, 7)]),
                record(1, 2, vec![cell(100, 1, 50)]),
                record(1, 4, vec![]),
                record(2, 4, vec![]),
            ];
            let result = filled(log);
            let expected = |switch, sec, cells| if customer_delta {
                Record::Traffic { switch, sec, cells }
            } else { port_traffic(switch, sec, cells) };
            assert_eq!(result[0], expected(1, 3, vec![]));
            assert_eq!(result[2], expected(1, 2, vec![cell(100, 1, 50)]));
            assert_eq!(result[3], expected(1, 4, vec![]));
            assert_eq!(result[4], expected(2, 4, vec![cell(101, 1, 7)]));
        }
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
    #[test]
    fn delayed_reports_never_resurrect_stopped_traffic() {
        for customer in [false, true] {
            let record = |sec, cells| if customer {
                Record::CustomerDelta { switch: 1, sec, cells }
            } else { port_traffic(1, sec, cells) };
            let log = vec![record(1, vec![cell(1, 1, 100)]), record(3, vec![cell(1, 1, 0)]),
                record(2, vec![cell(1, 1, 100)]), record(4, vec![])];
            let result = filled(log);
            assert!(matches!(&result[3], Record::Traffic { sec: 4, cells, .. } | Record::PortTraffic { sec: 4, cells, .. } if cells.is_empty()));
        }
    }

    #[test]
    fn reordered_refresh_chunks_clear_old_cells_and_hold_new_ones_once() {
        let log = vec![
            port_traffic(1, 11, vec![]),
            port_traffic(1, 10, vec![cell(1, 1, 50)]),
            port_traffic(2, 9, vec![cell(3, 1, 7)]),
            port_traffic(1, 9, vec![cell(4, 1, 99)]),
            port_traffic(1, 10, vec![cell(2, 1, 20)]),
            port_traffic(2, 11, vec![]),
        ];
        let result = filled(log);
        assert_eq!(result[0], port_traffic(1, 11, vec![cell(1, 1, 50), cell(2, 1, 20)]));
        assert_eq!(result[5], port_traffic(2, 11, vec![cell(3, 1, 7)]));
    }

}
