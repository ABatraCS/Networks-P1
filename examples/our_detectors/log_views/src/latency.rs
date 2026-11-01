//! Keepalive delay: the `LATENCY` record, per link direction, per window.

use our_logger::{PortLatency, Record};
use std::collections::BTreeMap;

/// One window's row: when it ended, and what the port heard.
pub type Window = (u16, PortLatency);

/// (switch that measured, neighbour that sent) -> every window, in log order.
pub fn per_link(records: &[Record]) -> BTreeMap<(u8, u8), Vec<Window>> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Latency { switch, end_s, ports } => Some(ports.iter().map(move |p| (*switch, *end_s, *p))),
            _ => None,
        })
        .flatten()
        .fold(BTreeMap::new(), |mut links: BTreeMap<(u8, u8), Vec<Window>>, (switch, end_s, p)| {
            links.entry((switch, p.neighbour)).or_default().push((end_s, p));
            links
        })
}

/// The median p50 over the windows that heard a keepalive.
pub fn baseline_p50(rows: &[Window]) -> Option<u32> {
    let mut heard: Vec<u32> = rows.iter().filter(|(_, p)| p.count > 0).map(|(_, p)| p.p50).collect();
    heard.sort_unstable();
    heard.get(heard.len() / 2).copied()
}

/// The end of every window that heard a keepalive and whose p50 is more
/// than `factor` times the baseline.
pub fn windows_over(rows: &[Window], factor: u32) -> Vec<u16> {
    let Some(base) = baseline_p50(rows) else { return Vec::new() };
    // u64: factor times a large baseline can pass u32::MAX.
    let limit = u64::from(base) * u64::from(factor);
    rows.iter().filter(|(_, p)| p.count > 0 && u64::from(p.p50) > limit).map(|(end, _)| *end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(end_s: u16, count: u16, p50: u32) -> Window {
        (end_s, PortLatency { port: 1, neighbour: 2, count, p1: p50, p50, p99: p50 })
    }

    #[test]
    fn per_link_groups_windows_by_measuring_switch_and_sender() {
        let port = |port, neighbour| PortLatency { port, neighbour, count: 10, p1: 800, p50: 820, p99: 900 };
        let records = [
            Record::Latency { switch: 1, end_s: 1, ports: vec![port(1, 2), port(2, 0)] },
            Record::Latency { switch: 1, end_s: 2, ports: vec![port(1, 2)] },
        ];
        let links = per_link(&records);
        assert_eq!(links.keys().copied().collect::<Vec<_>>(), vec![(1, 0), (1, 2)]);
        assert_eq!(links[&(1, 2)].iter().map(|(end, _)| *end).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn baseline_p50_is_the_median_over_windows_that_heard_something() {
        let rows = [row(1, 10, 800), row(2, 0, 0), row(3, 10, 900), row(4, 9, 5_000)];
        assert_eq!(baseline_p50(&rows), Some(900));
    }

    #[test]
    fn baseline_p50_is_none_when_nothing_was_heard() {
        assert_eq!(baseline_p50(&[row(1, 0, 0)]), None);
    }

    #[test]
    fn windows_over_lists_windows_slower_than_factor_times_baseline() {
        // Baseline 800: 2400 is over twice it, 1600 is exactly twice and not over.
        let rows = [row(1, 10, 800), row(2, 10, 800), row(3, 10, 800), row(4, 10, 2_400), row(5, 10, 1_600), row(6, 0, 0)];
        assert_eq!(windows_over(&rows, 2), vec![4]);
    }

    #[test]
    fn windows_over_does_not_overflow_on_a_huge_baseline() {
        assert_eq!(windows_over(&[row(1, 10, u32::MAX)], 2), vec![]);
    }

    #[test]
    fn windows_over_is_empty_without_a_baseline() {
        assert_eq!(windows_over(&[row(1, 0, 0)], 2), vec![]);
    }
}
