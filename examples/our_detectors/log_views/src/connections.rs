//! New connections: the exact count per customer, from `TRAFFIC` class 4,
//! and who opened them to whom, from `PAIRS`. The pairs come from punts,
//! so a busy second can lose some; the counts lose none.

use our_logger::{CLASS_NEW, Record};
use std::collections::{BTreeMap, BTreeSet};

/// One new (source, destination) pair, first seen in second `sec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub sec: u16,
    pub src: u32,
    pub dst: u32,
}

/// (customer, second) -> new connections it opened, over every switch.
pub fn new_per_second(records: &[Record]) -> BTreeMap<(u8, u16), u64> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Traffic { sec, cells, .. } => Some(cells.iter().map(move |c| (*sec, c))),
            _ => None,
        })
        .flatten()
        .filter(|(_, c)| c.class == CLASS_NEW)
        .fold(BTreeMap::new(), |mut n, (sec, c)| {
            *n.entry((c.cust, sec)).or_default() += c.pkts as u64;
            n
        })
}

/// Every pair, in log order.
pub fn pairs(records: &[Record]) -> Vec<Pair> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Pairs { sec, pairs, .. } => Some(pairs.iter().map(|&(src, dst)| Pair { sec: *sec, src, dst })),
            _ => None,
        })
        .flatten()
        .collect()
}

/// source -> the most distinct destinations it reached in any `window_s`
/// consecutive seconds.
pub fn busiest_window(pairs: &[Pair], window_s: u16) -> BTreeMap<u32, usize> {
    // source -> second -> destinations first reached in it.
    let by_src = pairs.iter().fold(BTreeMap::new(), |mut m: BTreeMap<u32, BTreeMap<u16, BTreeSet<u32>>>, p| {
        m.entry(p.src).or_default().entry(p.sec).or_default().insert(p.dst);
        m
    });
    by_src
        .into_iter()
        .map(|(src, secs)| {
            // The busiest window can always start at a second with a pair.
            let most = secs
                .keys()
                .map(|&start| {
                    let end = u32::from(start) + u32::from(window_s);
                    let dests: BTreeSet<&u32> =
                        secs.range(start..).take_while(|&(&s, _)| u32::from(s) < end).flat_map(|(_, d)| d).collect();
                    dests.len()
                })
                .max()
                .unwrap_or(0);
            (src, most)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::Cell;

    const SRC: u32 = 0x0a18_a807;
    const OTHER_SRC: u32 = 0x0a08_2301;
    const DST: u32 = 0x0a21_b200;

    fn pairs_at(sec: u16, pairs: Vec<(u32, u32)>) -> Record {
        Record::Pairs { switch: 4, sec, pairs }
    }

    /// `n` pairs from `src` to distinct destinations from `first_dst` on, at `sec`.
    fn fan(sec: u16, src: u32, first_dst: u32, n: u32) -> Vec<Pair> {
        (0..n).map(|k| Pair { sec, src, dst: first_dst + k }).collect()
    }

    #[test]
    fn new_per_second_sums_class_four_cells_by_customer_and_second() {
        let new = |switch, pkts| Record::Traffic { switch, sec: 7, cells: vec![Cell { cust: 2, class: CLASS_NEW, pkts, bytes: 0 }] };
        assert_eq!(new_per_second(&[new(0, 3), new(4, 5)]), BTreeMap::from([((2, 7), 8)]));
    }

    #[test]
    fn new_per_second_leaves_out_packet_cells() {
        let tcp = Record::Traffic { switch: 0, sec: 7, cells: vec![Cell { cust: 2, class: 1, pkts: 30, bytes: 30_000 }] };
        assert_eq!(new_per_second(&[tcp]), BTreeMap::new());
    }

    #[test]
    fn pairs_carry_their_second_in_log_order() {
        let records = [pairs_at(3, vec![(SRC, DST), (SRC, DST + 1)]), pairs_at(4, vec![(OTHER_SRC, DST)])];
        let want = vec![Pair { sec: 3, src: SRC, dst: DST }, Pair { sec: 3, src: SRC, dst: DST + 1 }, Pair { sec: 4, src: OTHER_SRC, dst: DST }];
        assert_eq!(pairs(&records), want);
    }

    #[test]
    fn busiest_window_is_the_best_run_of_window_seconds() {
        // 3 at second 0, 2 at 5, 4 at 11: [0, 6) holds 5, [5, 11) 2, [11, 17) 4.
        let p = [fan(0, SRC, DST, 3), fan(5, SRC, DST + 10, 2), fan(11, SRC, DST + 20, 4)].concat();
        assert_eq!(busiest_window(&p, 6)[&SRC], 5);
    }

    #[test]
    fn busiest_window_counts_a_destination_once() {
        let p = [fan(0, SRC, DST, 3), fan(1, SRC, DST, 3)].concat();
        assert_eq!(busiest_window(&p, 6)[&SRC], 3);
    }

    #[test]
    fn busiest_window_keeps_sources_apart() {
        let p = [fan(0, SRC, DST, 3), fan(0, OTHER_SRC, DST + 3, 2)].concat();
        assert_eq!(busiest_window(&p, 6), BTreeMap::from([(SRC, 3), (OTHER_SRC, 2)]));
    }

    #[test]
    fn busiest_window_takes_the_last_second_of_the_u16_range() {
        assert_eq!(busiest_window(&fan(u16::MAX, SRC, DST, 2), 6)[&SRC], 2);
    }

    #[test]
    fn busiest_window_is_empty_without_pairs() {
        assert_eq!(busiest_window(&[], 6), BTreeMap::new());
    }
}
