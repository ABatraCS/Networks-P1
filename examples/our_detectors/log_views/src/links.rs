//! Link silence: the `SILENT` and `HEARD` records, per (switch, neighbour).

use our_logger::Record;
use std::collections::BTreeMap;

/// A stretch in which `switch` heard nothing from `neighbour`. `down_ms` is
/// when it last heard it; `up_ms` when it heard it again, if it ever did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outage {
    pub switch: u8,
    pub neighbour: u8,
    pub down_ms: u32,
    pub up_ms: Option<u32>,
}

/// Every outage, in the order the ends went silent.
pub fn outages(records: &[Record]) -> Vec<Outage> {
    // (switch, neighbour) -> index of its open outage in the result.
    let (found, _open) = records.iter().fold(
        (Vec::new(), BTreeMap::new()),
        |(mut found, mut open): (Vec<Outage>, BTreeMap<(u8, u8), usize>), r| {
            if let Record::Link { silent, switch, neighbour, at_ms, .. } = *r {
                let end = (switch, neighbour);
                match (silent, open.get(&end).copied()) {
                    (true, None) => {
                        open.insert(end, found.len());
                        found.push(Outage { switch, neighbour, down_ms: at_ms, up_ms: None });
                    }
                    (false, Some(i)) => {
                        found[i].up_ms = Some(at_ms);
                        open.remove(&end);
                    }
                    _ => {}
                }
            }
            (found, open)
        },
    );
    found
}

/// Both ends of link `a`-`b` are silent at the end of the log.
pub fn down_at_end(records: &[Record], a: u8, b: u8) -> bool {
    let open: Vec<(u8, u8)> =
        outages(records).iter().filter(|o| o.up_ms.is_none()).map(|o| (o.switch, o.neighbour)).collect();
    open.contains(&(a, b)) && open.contains(&(b, a))
}

/// Each time link `a`-`b` went quiet at **both** ends: an `a` SILENT
/// toward `b` and a `b` SILENT toward `a` at most `within_ms` apart, each
/// paired once, in time order. The time is the earlier of the two (the
/// last keepalive either end heard). Read from the SILENT records alone,
/// not [`outages`]: a lost HEARD then cannot merge two outages into one,
/// and a record that reached the log twice counts once. A one-sided
/// silence (a busy controller missing its own keepalives) pairs with
/// nothing.
pub fn both_ends_silent(records: &[Record], a: u8, b: u8, within_ms: u32) -> Vec<u32> {
    let silent_at = |switch: u8, neighbour: u8| {
        let mut at: Vec<u32> = records
            .iter()
            .filter_map(|r| match *r {
                Record::Link { silent: true, switch: s, neighbour: n, at_ms, .. } if (s, n) == (switch, neighbour) => Some(at_ms),
                _ => None,
            })
            .collect();
        at.sort_unstable();
        at.dedup();
        at
    };
    let (from_a, from_b) = (silent_at(a, b), silent_at(b, a));
    let (mut i, mut j, mut found) = (0, 0, Vec::new());
    while i < from_a.len() && j < from_b.len() {
        let (x, y) = (from_a[i], from_b[j]);
        if x.abs_diff(y) <= within_ms {
            found.push(x.min(y));
            i += 1;
            j += 1;
        } else if x < y {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(silent: bool, switch: u8, neighbour: u8, at_ms: u32) -> Record {
        Record::Link { silent, switch, neighbour, port: 0, at_ms }
    }

    #[test]
    fn an_outage_that_ends_carries_the_time_it_was_heard_again() {
        let records = [link(true, 1, 2, 16_000), link(false, 1, 2, 21_000)];
        assert_eq!(outages(&records), vec![Outage { switch: 1, neighbour: 2, down_ms: 16_000, up_ms: Some(21_000) }]);
    }

    #[test]
    fn an_outage_never_heard_again_stays_open() {
        let records = [link(true, 3, 4, 9_000)];
        assert_eq!(outages(&records), vec![Outage { switch: 3, neighbour: 4, down_ms: 9_000, up_ms: None }]);
    }

    #[test]
    fn heard_without_silent_first_is_not_an_outage() {
        assert_eq!(outages(&[link(false, 1, 2, 5_000)]), vec![]);
    }

    #[test]
    fn a_second_silent_while_down_does_not_open_another_outage() {
        let records = [link(true, 1, 2, 16_000), link(true, 1, 2, 17_000)];
        assert_eq!(outages(&records).len(), 1);
    }

    #[test]
    fn down_at_end_needs_both_ends_silent() {
        let one_end = [link(true, 1, 2, 16_000)];
        assert!(!down_at_end(&one_end, 1, 2));
        let both = [link(true, 1, 2, 16_000), link(true, 2, 1, 16_000)];
        assert!(down_at_end(&both, 1, 2));
        assert!(down_at_end(&both, 2, 1), "either order names the same link");
    }

    #[test]
    fn down_at_end_is_false_once_an_end_is_heard_again() {
        let records = [link(true, 1, 2, 16_000), link(true, 2, 1, 16_000), link(false, 2, 1, 21_000)];
        assert!(!down_at_end(&records, 1, 2));
    }

    #[test]
    fn down_at_end_ignores_other_links() {
        let records = [link(true, 3, 4, 16_000), link(true, 4, 3, 16_000)];
        assert!(!down_at_end(&records, 1, 2));
    }

    #[test]
    fn both_ends_silent_pairs_each_end_once() {
        let records = [
            link(true, 1, 6, 5_900),
            link(true, 6, 1, 5_900),
            link(false, 1, 6, 7_602),
            link(false, 6, 1, 7_602),
            link(true, 1, 6, 9_900),
            link(true, 6, 1, 9_950),
        ];
        assert_eq!(both_ends_silent(&records, 1, 6, 500), vec![5_900, 9_900]);
        assert_eq!(both_ends_silent(&records, 6, 1, 500), vec![5_900, 9_900], "either order names the same link");
    }

    #[test]
    fn both_ends_silent_ignores_one_sided_and_far_apart_silences() {
        let records = [link(true, 1, 6, 5_900), link(true, 6, 1, 8_000), link(true, 1, 6, 12_000)];
        assert_eq!(both_ends_silent(&records, 1, 6, 500), vec![]);
    }

    #[test]
    fn both_ends_silent_counts_a_repeated_record_once_and_survives_a_lost_heard() {
        // S1's HEARD after the first outage was lost: `outages` would merge
        // its two; the SILENTs still pair one to one. The 9.9 s SILENT
        // reached the log twice, and out of order.
        let records = [
            link(true, 1, 6, 9_900),
            link(true, 1, 6, 5_900),
            link(true, 6, 1, 5_900),
            link(false, 6, 1, 7_602),
            link(true, 6, 1, 9_900),
            link(true, 1, 6, 9_900),
        ];
        assert_eq!(both_ends_silent(&records, 1, 6, 500), vec![5_900, 9_900]);
    }
}
