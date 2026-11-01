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
}
