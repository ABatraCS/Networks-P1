//! # egg21_broken_link — practice egg 21, the broken link
//!
//! Partway through, link 1-2 goes down and stays down. The near misses:
//! another link goes down, or 1-2 goes down and comes back.
//!
//! Every switch sends a keepalive out of every port every 100 ms, and
//! `our_logger` reports what each switch heard from each neighbour in two
//! ways:
//! - `SILENT` when a port has heard nothing for 10 periods (1 s), and
//!   `HEARD` when it speaks again: a hello protocol's dead interval;
//! - `LATENCY`, once a second, the count of keepalives heard on each port:
//!   the hello counter.
//!
//! A link that is down is silent from **both** ends, and stays silent. So
//! the egg is: each direction of 1-2 is quiet at the end of the log, and
//! neither has heard a keepalive since it went quiet. The two reports
//! cross-check each other:
//! - quiet: an open `SILENT`, or, should that report be lost, the
//!   direction's last [`QUIET_WINDOWS`] or more counts all 0;
//! - alive again (a veto): a `HEARD`, or a count above 0 in a window that
//!   starts after the silence began, should the `HEARD` be lost.
//!
//! What this rules out, measured on the practice runs and on the grid:
//! - a busy switch that misses every port's keepalives for ~1 s when
//!   another link fails: one end only, and `HEARD` follows;
//! - a link filled by a forwarding loop: it loses some keepalives, one
//!   direction at a time, with single seconds at count 0 and `HEARD` soon
//!   after;
//! - 1-2 down and back: `HEARD` from both ends, and counts back near 10.
//!
//! It never needs counts after the silence to say yes: a log that fills
//! up, or a failure near the end, leaves only the `SILENT`.

use log_views::{Record, latency, links};

/// Trailing windows at count 0 that stand in for a lost `SILENT`. A full
/// link loses keepalives too, but its zeros come one at a time.
const QUIET_WINDOWS: usize = 2;

/// When `switch` stopped hearing `neighbour`, if it is still not hearing it
/// at the end of the log: an open `SILENT`, or a run of quiet windows at
/// the end. `None` if it was heard again since, or never went quiet.
fn quiet_at_end(records: &[Record], switch: u8, neighbour: u8) -> Option<u32> {
    let outages: Vec<_> =
        links::outages(records).into_iter().filter(|o| (o.switch, o.neighbour) == (switch, neighbour)).collect();
    // In time order: the logger may write its LATENCY windows out of order
    // (all at the end, even seconds first), or only some of them. A window
    // that is missing is no evidence either way.
    let mut windows = latency::per_link(records).remove(&(switch, neighbour)).unwrap_or_default();
    windows.sort_by_key(|(end_s, _)| *end_s);
    let last_heard_ms = outages.iter().filter_map(|o| o.up_ms).max();

    let since_ms = match outages.iter().find(|o| o.up_ms.is_none()) {
        Some(open) => open.down_ms,
        None => {
            let trailing = windows.iter().rev().take_while(|(_, p)| p.count == 0).count();
            if trailing < QUIET_WINDOWS {
                return None;
            }
            // The first quiet window began a second before it ended.
            let (end_s, _) = windows[windows.len() - trailing];
            u32::from(end_s).saturating_sub(1) * 1000
        }
    };

    let heard_again = last_heard_ms.is_some_and(|up| up > since_ms)
        // A window that starts in a later second than the silence and
        // heard a keepalive. (The one the silence began in may hold the
        // last keepalives before it.)
        || windows.iter().any(|(end_s, p)| p.count > 0 && u32::from(*end_s).saturating_sub(1) > since_ms / 1000);
    (!heard_again).then_some(since_ms)
}

/// Link `a`-`b` is down at the end of the log: quiet from both ends.
fn down_at_end(records: &[Record], a: u8, b: u8) -> bool {
    quiet_at_end(records, a, b).is_some() && quiet_at_end(records, b, a).is_some()
}

fn detect(log: &[u8]) -> bool {
    down_at_end(&Record::decode(log), 1, 2)
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::PortLatency;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    fn link(silent: bool, switch: u8, neighbour: u8, at_ms: u32) -> Record {
        Record::Link { silent, switch, neighbour, port: 1, at_ms }
    }

    /// One LATENCY record per second from `from` to `to`, giving the count
    /// `count(sec)` for each direction of 1-2.
    fn counts(from: u16, to: u16, count: impl Fn(u8, u16) -> u16) -> Vec<Record> {
        (from..=to)
            .flat_map(|s| {
                [(1, 2), (2, 1)].map(|(switch, neighbour)| Record::Latency {
                    switch,
                    end_s: s,
                    ports: vec![PortLatency { port: 1, neighbour, count: count(switch, s), p1: 800, p50: 820, p99: 900 }],
                })
            })
            .collect()
    }

    /// What every run's log holds around the link records.
    fn background() -> Vec<Record> {
        vec![
            Record::Customers(vec![(0x0a21_b200, 24)]),
            Record::Pairs { switch: 0, sec: 3, pairs: vec![(0x0a21_b201, 0x0a21_c201)] },
            Record::Capacity { switch: 1, ports: vec![(1, 10_000)] },
        ]
    }

    fn both_silent(at_ms: u32) -> Vec<Record> {
        vec![link(true, 1, 2, at_ms), link(true, 2, 1, at_ms)]
    }

    #[test]
    fn link_1_2_down_for_good_is_the_egg() {
        let records = [background(), both_silent(16_000), background()].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn link_1_2_down_with_counts_at_zero_after_is_the_egg() {
        let records =
            [counts(1, 16, |_, _| 10), both_silent(16_100), counts(17, 39, |_, _| 0)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn the_second_the_silence_began_in_may_still_count_keepalives() {
        // Silent from 16.1 s: the window ending at 17 s heard one before then.
        let records = [counts(1, 16, |_, _| 10), counts(17, 17, |_, _| 1), both_silent(16_100), counts(18, 39, |_, _| 0)]
            .concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn no_link_down_is_not_the_egg() {
        assert!(!detect(&log(&[background(), counts(1, 39, |_, _| 10)].concat())));
    }

    #[test]
    fn another_link_down_is_not_the_egg() {
        let records = [background(), vec![link(true, 3, 4, 16_000), link(true, 4, 3, 16_000)]].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn link_1_2_down_and_back_is_not_the_egg() {
        let down_and_back = vec![link(false, 1, 2, 21_000), link(false, 2, 1, 21_000)];
        assert!(!detect(&log(&[background(), both_silent(16_000), down_and_back].concat())));
    }

    #[test]
    fn a_lost_heard_is_caught_by_the_counts() {
        // Both ends went silent and came back, but the HEARD reports were lost.
        let records = [both_silent(16_000), counts(17, 20, |_, _| 0), counts(21, 39, |_, _| 10)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn one_end_heard_again_is_not_the_egg() {
        let records = [both_silent(16_000), counts(17, 39, |sw, _| if sw == 1 { 10 } else { 0 })].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_lost_silent_is_made_up_by_trailing_zero_counts() {
        // S2's SILENT never arrived, but its counts say the same.
        let records = [counts(1, 16, |_, _| 10), vec![link(true, 1, 2, 16_100)], counts(17, 39, |_, _| 0)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_busy_logger_missing_one_second_is_not_the_egg() {
        // The logging switch hears nothing on any port for ~1 s, the other
        // end hears fine.
        let records = [counts(1, 17, |_, _| 10), vec![link(true, 1, 2, 17_400)], counts(18, 18, |_, _| 4)].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_full_link_with_single_quiet_seconds_is_not_the_egg() {
        // A loop fills 1-2 both ways: counts 0-5, never two zeros in a row at the end.
        let records = counts(1, 39, |_, s| if s % 3 == 0 { 0 } else { (s % 5) + 1 });
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn two_quiet_windows_at_the_end_count_as_quiet() {
        let records = [counts(1, 37, |_, _| 10), counts(38, 39, |_, _| 0)].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn latency_written_last_and_in_part_is_read_in_time_order() {
        // The logger writes LATENCY at the end, even windows first, and may
        // run out of room before the odd ones: the SILENT pair still holds.
        let even = counts(1, 39, |_, s| if s <= 16 { 10 } else { 0 })
            .into_iter()
            .filter(|r| matches!(r, Record::Latency { end_s, .. } if end_s % 2 == 0));
        let records = [both_silent(16_100), even.collect()].concat();
        assert!(detect(&log(&records)));
        // Even then out of order, a live link's last zero is not trailing.
        let shuffled = [counts(1, 39, |_, s| if s % 2 == 0 { 10 } else { 0 }), counts(2, 2, |_, _| 10)].concat();
        assert!(!detect(&log(&shuffled)));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
