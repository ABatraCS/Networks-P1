//! Link silence: the `SILENT` and `HEARD` records, per (switch, neighbour).

use our_logger::Record;
use std::collections::{BTreeMap, BTreeSet};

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

/// The times of [`both_ends_silent`] that look like a failed link, not a
/// full one: not both ends refused more than `max_drops` customer packets
/// (a `DROPS` record) at their ports toward each other in the seconds
/// `before_s` before to `after_s` after the second the silence began. A
/// failed link refuses nearly nothing, since the routes move off it. A
/// link too full to carry the keepalives both ways, which is what silences
/// both ends, refuses thousands at both. One way full (backup routes
/// through one end) silences only one end, so it does not hide a failure.
/// Each end's ports are the ones its SILENT and HEARD records toward the
/// other name.
pub fn failed_not_full(records: &[Record], a: u8, b: u8, within_ms: u32, before_s: u16, after_s: u16, max_drops: u64) -> Vec<u32> {
    let refused = crate::drops::per_port(records);
    let ports = |switch: u8, neighbour: u8| -> BTreeSet<u16> {
        records
            .iter()
            .filter_map(|r| match *r {
                Record::Link { switch: s, neighbour: n, port, .. } if (s, n) == (switch, neighbour) => Some(port),
                _ => None,
            })
            .collect()
    };
    let ends = [(a, ports(a, b)), (b, ports(b, a))];
    let refused_around = |switch: u8, ports: &BTreeSet<u16>, at_ms: u32| -> u64 {
        let sec = (at_ms / 1_000).min(u16::MAX as u32) as u16;
        let secs = sec.saturating_sub(before_s)..=sec.saturating_add(after_s);
        ports
            .iter()
            .filter_map(|&p| refused.get(&(switch, p)))
            .flat_map(|by_sec| by_sec.range(secs.clone()).map(|(_, d)| d.customer as u64))
            .sum()
    };
    both_ends_silent(records, a, b, within_ms)
        .into_iter()
        .filter(|&t| !ends.iter().all(|(s, p)| refused_around(*s, p, t) > max_drops))
        .collect()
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

    fn silent_at(switch: u8, neighbour: u8, port: u16, at_ms: u32) -> Record {
        Record::Link { silent: true, switch, neighbour, port, at_ms }
    }

    fn refused(switch: u8, sec: u16, port: u16, customer: u32) -> Record {
        Record::Drops { switch, sec, ports: vec![our_logger::Dropped { port, customer, report: 0 }] }
    }

    /// 1-6 quiet at both ends at 5.9 s: S1 port 2 toward S6, S6 port 0 toward S1.
    fn quiet_1_6() -> Vec<Record> {
        vec![silent_at(1, 6, 2, 5_900), silent_at(6, 1, 0, 5_900)]
    }

    #[test]
    fn failed_not_full_keeps_a_silence_without_drops() {
        let mut records = quiet_1_6();
        // Drops elsewhere: another port of S1, another switch.
        records.extend([refused(1, 6, 0, 5_000), refused(2, 6, 2, 5_000)]);
        assert_eq!(failed_not_full(&records, 1, 6, 500, 1, 2, 100), vec![5_900]);
    }

    #[test]
    fn failed_not_full_drops_a_silence_where_both_ends_refused_many() {
        let mut both = quiet_1_6();
        both.extend([refused(1, 5, 2, 60), refused(1, 6, 2, 3_000), refused(6, 7, 0, 101)]);
        assert_eq!(failed_not_full(&both, 1, 6, 500, 1, 2, 100), vec![]);
        assert_eq!(failed_not_full(&both, 6, 1, 500, 1, 2, 100), vec![], "either order names the same link");
    }

    #[test]
    fn failed_not_full_keeps_a_silence_where_one_end_refused_many() {
        // One way full (backup routes through S1 toward S6) does not make
        // both ends go SILENT; a failure at the same time still counts.
        let mut s1 = quiet_1_6();
        s1.push(refused(1, 6, 2, 3_000));
        assert_eq!(failed_not_full(&s1, 1, 6, 500, 1, 2, 100), vec![5_900]);
        let mut s6 = quiet_1_6();
        s6.push(refused(6, 7, 0, 3_000));
        assert_eq!(failed_not_full(&s6, 1, 6, 500, 1, 2, 100), vec![5_900]);
    }

    #[test]
    fn failed_not_full_reads_only_the_seconds_around_the_silence() {
        let mut records = quiet_1_6();
        // 4 s before and 3 s after: outside [4, 7].
        records.extend([refused(1, 1, 2, 9_000), refused(1, 8, 2, 9_000), refused(6, 3, 0, 101)]);
        assert_eq!(failed_not_full(&records, 1, 6, 500, 1, 2, 100), vec![5_900]);
        // A few inside, summed to the limit: kept.
        records.extend([refused(1, 4, 2, 50), refused(1, 7, 2, 50)]);
        assert_eq!(failed_not_full(&records, 1, 6, 500, 1, 2, 100), vec![5_900]);
    }
}
