//! # s5_down — switch S5 fails
//!
//! Truth run 1 showed it: S0, S6 and S10, S5's three neighbours on the
//! grid, all stopped hearing S5 at 30.9 s and heard it again at 36.0 s.
//! A whole switch going down is every one of its neighbours losing it in
//! the same moment. In OSPF or BFD terms, every adjacency to one router
//! hits its dead interval together. A link failure takes one adjacency.
//!
//! This reads only link records, delay and load:
//! - delay: `SILENT`/`HEARD` (dead interval) and `LATENCY`'s keepalive
//!   count per window (the hello counter), as S0, S6 and S10 measured S5;
//! - load: `LINKS`, the bytes in from S5 each second, when the log has
//!   them (truth builds only), and whether S5's own once-a-second reports
//!   reached the log.
//!
//! The egg is:
//! - at least [`QUORUM`] of S5's neighbours go quiet toward it within
//!   [`TOGETHER_MS`] of each other and stay quiet together for at least
//!   [`MIN_DOWN_MS`] ([`MIN_OPEN_MS`] if S5 never comes back in the log).
//!   A `SILENT`'s time is when the port last heard a keepalive, so
//!   `HEARD - SILENT` is how long S5 was down;
//! - no neighbour heard S5 inside that time: no window counted a keepalive
//!   from it, and no second had bytes in from it;
//! - no report S5 made inside that time reached the log. A switch cut off
//!   from every neighbour cannot report; one with a link left still does.
//!
//! Two of three, not three: S0's reports leave over 0-1, which fills when
//! 0-5 fails, so S0's `SILENT` and its `LATENCY` for the outage are mostly
//! lost (seen in four of four test outages, and in truth run 1). The last
//! two checks stand in for the missing neighbour.
//!
//! What this rules out:
//! - a short blip: under ~0.8 s gives no `SILENT` at all, and 1-2 s is
//!   under [`MIN_DOWN_MS`];
//! - another switch down (S6, S9): its neighbours go quiet, not S5's. S5
//!   does lose S6 then, but that is S5's record, about S6;
//! - one or two of S5's links down: S5 still reports through the link left,
//!   and that neighbour still hears it;
//! - the logging switch S7 missing keepalives on many ports at once: one
//!   switch losing many neighbours, the reverse of this pattern.
//!
//! Each neighbour's quiet spell comes from its `SILENT`, ended by its
//! `HEARD` or by the first later window that counted a keepalive, should
//! the `HEARD` be lost. If its `SILENT` is lost instead, a run of windows
//! at count 0 stands in. A spell still open at the end of the log runs to
//! the last time the log mentions.

use log_views::{Record, latency, links, load};

/// The switch whose failure is the egg, and its neighbours on the grid
/// (`scripts/make-grid-world.py`: links 0-5, 5-6 and 5-10).
const DOWN: u8 = 5;
const NEIGHBOURS: [u8; 3] = [0, 6, 10];

/// How long the neighbours must be quiet together. A blip of 2 s is a
/// near miss; truth run 1's outage was 5.1 s.
const MIN_DOWN_MS: u32 = 2_500;

/// The same for a silence that never ends in the log: S5 never came back,
/// but the log stops a second or so before the run does (no timer fires
/// at its end), so a failure in the last seconds has little log after it.
const MIN_OPEN_MS: u32 = 2_000;

/// How far apart the three neighbours may go quiet. They all count from
/// the same last keepalive, so in practice they agree to the 100 ms.
const TOGETHER_MS: u32 = 1_000;

/// How many of the three must show the silence. S0's reports go out over
/// 0-1, which fills when 0-5 fails, so S0's SILENT and its LATENCY for the
/// outage are often lost. The third must still not have heard S5.
const QUORUM: usize = 2;

/// Windows at count 0 in a row that stand in for a lost `SILENT`.
const QUIET_WINDOWS: usize = 2;

/// A spell in which one neighbour heard nothing from S5. `slack_ms` is how
/// far off `from_ms` may be: 0 from a `SILENT`, a window from the counts.
/// An `open` spell never ends in the log: `until_ms` is the log's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Quiet {
    from_ms: u32,
    until_ms: u32,
    slack_ms: u32,
    open: bool,
}

/// The latest time any record in the log speaks of.
fn log_end_ms(records: &[Record]) -> u32 {
    records
        .iter()
        .map(|r| match r {
            Record::Link { at_ms, .. } => *at_ms,
            Record::Latency { end_s, .. } | Record::MinTtl { end_s, .. } => u32::from(*end_s) * 1000,
            Record::Traffic { sec, .. }
            | Record::Pairs { sec, .. }
            | Record::Drops { sec, .. }
            | Record::Links { sec, .. }
            | Record::Routes { sec, .. } => (u32::from(*sec) + 1) * 1000,
            Record::Customers(_) | Record::Capacity { .. } => 0,
        })
        .max()
        .unwrap_or(0)
}

/// Every spell in which `switch` heard nothing from `neighbour`.
fn quiets(records: &[Record], switch: u8, neighbour: u8, end_ms: u32) -> Vec<Quiet> {
    // In time order: the logger writes LATENCY last, even windows first,
    // and may run out of room before the odd ones.
    let mut windows = latency::per_link(records).remove(&(switch, neighbour)).unwrap_or_default();
    windows.sort_by_key(|(end_s, _)| *end_s);
    // When the first window that starts in a later second than `ms`, and
    // counted a keepalive, ended: the keepalive may have come at its very
    // end, as timers run a few ms late. (The window `ms` falls in may hold
    // the last keepalives before it.)
    let heard_after = |ms: u32| {
        windows
            .iter()
            .find(|(end_s, p)| p.count > 0 && u32::from(*end_s).saturating_sub(1) > ms / 1000)
            .map(|(end_s, _)| u32::from(*end_s) * 1000)
    };

    let mut found: Vec<Quiet> = links::outages(records)
        .into_iter()
        .filter(|o| (o.switch, o.neighbour) == (switch, neighbour))
        .map(|o| {
            let until = o.up_ms.into_iter().chain(heard_after(o.down_ms)).min();
            Quiet { from_ms: o.down_ms, until_ms: until.unwrap_or(end_ms), slack_ms: 0, open: until.is_none() }
        })
        .collect();

    // Runs of quiet windows no SILENT accounts for. Windows two seconds
    // apart are still a run: the odd one between may not have been logged.
    let mut i = 0;
    while i < windows.len() {
        if windows[i].1.count > 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < windows.len() && windows[j + 1].1.count == 0 && windows[j + 1].0 - windows[j].0 <= 2 {
            j += 1;
        }
        if j + 1 - i >= QUIET_WINDOWS {
            let from_ms = u32::from(windows[i].0).saturating_sub(1) * 1000;
            let until = heard_after(from_ms);
            let until_ms = until.unwrap_or(end_ms);
            if !found.iter().any(|q| q.from_ms < until_ms && from_ms < q.until_ms) {
                found.push(Quiet { from_ms, until_ms, slack_ms: 1000, open: until.is_none() });
            }
        }
        i = j + 1;
    }
    found
}

/// `switch`'s port toward `neighbour`, as its link or latency records name it.
fn port_toward(records: &[Record], switch: u8, neighbour: u8) -> Option<u16> {
    records.iter().find_map(|r| match r {
        Record::Link { switch: s, neighbour: n, port, .. } if (*s, *n) == (switch, neighbour) => Some(*port),
        Record::Latency { switch: s, ports, .. } if *s == switch => {
            ports.iter().find(|p| p.neighbour == neighbour).map(|p| p.port)
        }
        _ => None,
    })
}

/// `switch` heard `neighbour` in some stretch wholly inside `q`: a
/// window that counted a keepalive, or a second with bytes in from it
/// (each a second clear of `q`'s ends).
fn heard_inside(records: &[Record], switch: u8, neighbour: u8, q: &Quiet) -> bool {
    let counted = latency::per_link(records).get(&(switch, neighbour)).is_some_and(|windows| {
        windows.iter().any(|(end_s, p)| {
            let end = u32::from(*end_s) * 1000;
            p.count > 0 && end >= q.from_ms + 2000 && end + 500 <= q.until_ms
        })
    });
    let Some(port) = port_toward(records, switch, neighbour) else { return counted };
    counted
        || load::per_port(records).get(&(switch, port)).is_some_and(|secs| {
            secs.iter().any(|(&sec, &bytes)| {
                let start = u32::from(sec) * 1000;
                bytes > 0 && start >= q.from_ms + 1000 && start + 2000 <= q.until_ms
            })
        })
}

/// When `switch` made `r`, if it says: the end of the second or window it
/// covers, a `HEARD`'s time, or a `SILENT`'s time plus the 1 s it waited.
fn made_by(r: &Record, switch: u8) -> Option<u32> {
    match r {
        Record::Link { switch: s, silent, at_ms, .. } if *s == switch => Some(at_ms + if *silent { 1000 } else { 0 }),
        Record::Latency { switch: s, end_s, .. } | Record::MinTtl { switch: s, end_s, .. } if *s == switch => {
            Some(u32::from(*end_s) * 1000)
        }
        Record::Traffic { switch: s, sec, .. }
        | Record::Pairs { switch: s, sec, .. }
        | Record::Drops { switch: s, sec, .. }
        | Record::Links { switch: s, sec, .. }
        | Record::Routes { switch: s, sec, .. }
            if *s == switch =>
        {
            Some((u32::from(*sec) + 1) * 1000)
        }
        _ => None,
    }
}

/// A report S5 made inside `q` reached the log: some path from S5 was up.
fn s5_spoke_inside(records: &[Record], q: &Quiet) -> bool {
    records.iter().filter_map(|r| made_by(r, DOWN)).any(|ms| ms > q.from_ms + 1000 && ms + 500 < q.until_ms)
}

fn s5_down(records: &[Record]) -> bool {
    let end_ms = log_end_ms(records);
    let spells: Vec<Vec<Quiet>> = NEIGHBOURS.iter().map(|&n| quiets(records, n, DOWN, end_ms)).collect();
    // Anchor on each spell: enough neighbours must have one that began
    // with it, and those must overlap long enough.
    spells.iter().flatten().any(|anchor| {
        let mut together = *anchor;
        let mut quiet = 0;
        for theirs in &spells {
            let joined = theirs
                .iter()
                .filter(|q| q.from_ms.abs_diff(anchor.from_ms) <= TOGETHER_MS + q.slack_ms + anchor.slack_ms)
                .max_by_key(|q| q.until_ms);
            if let Some(q) = joined {
                together.from_ms = together.from_ms.max(q.from_ms);
                together.until_ms = together.until_ms.min(q.until_ms);
                together.open &= q.open;
                quiet += 1;
            }
        }
        quiet >= QUORUM
            && together.until_ms.saturating_sub(together.from_ms) >= if together.open { MIN_OPEN_MS } else { MIN_DOWN_MS }
            && !NEIGHBOURS.iter().any(|&n| heard_inside(records, n, DOWN, &together))
            && !s5_spoke_inside(records, &together)
    })
}

fn detect(log: &[u8]) -> bool {
    s5_down(&Record::decode(log))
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

    /// `switch`'s neighbours on the grid, port 1 toward the first.
    fn neighbours_of(switch: u8) -> &'static [u8] {
        match switch {
            5 => &[0, 6, 10],
            6 => &[1, 5, 7, 11],
            9 => &[4, 8, 14],
            _ => &[],
        }
    }

    /// Every neighbour of `switch` goes quiet toward it at `from_ms`, and
    /// hears it again at `until_ms` if given.
    fn switch_down(switch: u8, from_ms: u32, until_ms: Option<u32>) -> Vec<Record> {
        neighbours_of(switch)
            .iter()
            .flat_map(|&n| {
                let mut r = vec![link(true, n, switch, from_ms)];
                r.extend(until_ms.map(|up| link(false, n, switch, up)));
                r
            })
            .collect()
    }

    /// One LATENCY record per second from `from` to `to` for each of S5's
    /// neighbours, counting `count(neighbour, sec)` keepalives from S5.
    fn counts(from: u16, to: u16, count: impl Fn(u8, u16) -> u16) -> Vec<Record> {
        (from..=to)
            .flat_map(|s| {
                NEIGHBOURS.map(|n| Record::Latency {
                    switch: n,
                    end_s: s,
                    ports: vec![PortLatency { port: 1, neighbour: DOWN, count: count(n, s), p1: 500, p50: 550, p99: 600 }],
                })
            })
            .collect()
    }

    /// Bytes in from S5 at each neighbour, `bytes(sec)`, each second.
    fn load(from: u16, to: u16, bytes: impl Fn(u16) -> u32) -> Vec<Record> {
        (from..=to).flat_map(|sec| NEIGHBOURS.map(|n| Record::Links { switch: n, sec, ports: vec![(1, bytes(sec))] })).collect()
    }

    /// A run that goes on to 40 s.
    fn to_40_s() -> Vec<Record> {
        vec![Record::Traffic { switch: 7, sec: 39, cells: vec![] }]
    }

    fn yes(records: &[Record]) -> bool {
        detect(&log(records))
    }

    #[test]
    fn truth_run_1_has_s5_down() {
        assert!(detect(include_bytes!("../../../../submissions/run1/team.log")));
    }

    #[test]
    fn s5_down_for_5_s_and_back_is_the_egg() {
        assert!(yes(&[switch_down(5, 30_900, Some(36_002)), to_40_s()].concat()));
    }

    #[test]
    fn s5_down_for_good_is_the_egg() {
        assert!(yes(&[switch_down(5, 25_000, None), to_40_s()].concat()));
    }

    #[test]
    fn s5_down_late_and_for_good_is_the_egg_if_the_log_runs_on_long_enough() {
        // The log's last second is 38, as no timer fires at the run's end.
        let to_39_s = vec![Record::Traffic { switch: 7, sec: 38, cells: vec![] }];
        assert!(yes(&[switch_down(5, 36_900, None), to_39_s.clone()].concat()));
        assert!(!yes(&[switch_down(5, 37_900, None), to_39_s].concat()), "1.1 s is too short to tell");
    }

    #[test]
    fn nothing_down_is_not_the_egg() {
        assert!(!yes(&[counts(1, 39, |_, _| 10), load(1, 39, |_| 900)].concat()));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }

    #[test]
    fn s5_down_for_2_s_is_not_the_egg() {
        assert!(!yes(&[switch_down(5, 20_000, Some(22_002)), to_40_s()].concat()));
        assert!(yes(&[switch_down(5, 20_000, Some(23_002)), to_40_s()].concat()), "3 s is");
    }

    #[test]
    fn s5_down_for_under_a_second_leaves_one_quiet_window_and_is_not_the_egg() {
        // No SILENT: only the counts dip, one window.
        assert!(!yes(&counts(1, 39, |_, s| if s == 20 { 0 } else { 10 })));
    }

    #[test]
    fn another_switch_down_is_not_the_egg() {
        for other in [6, 9] {
            assert!(!yes(&[switch_down(other, 20_000, Some(25_002)), to_40_s()].concat()), "S{other}");
            assert!(!yes(&[switch_down(other, 20_000, None), to_40_s()].concat()), "S{other} for good");
        }
    }

    #[test]
    fn s5_losing_its_neighbours_is_not_s5_down() {
        // The same silences, measured at S5 about its neighbours.
        let reverse: Vec<Record> = NEIGHBOURS.iter().map(|&n| link(true, DOWN, n, 20_000)).collect();
        assert!(!yes(&[reverse, to_40_s()].concat()));
    }

    /// S5's TRAFFIC record for each second from `from` to `to`.
    fn s5_reports(from: u16, to: u16) -> Vec<Record> {
        (from..=to).map(|sec| Record::Traffic { switch: DOWN, sec, cells: vec![] }).collect()
    }

    #[test]
    fn s0s_reports_lost_two_neighbours_are_enough() {
        // S0's SILENT and counts never arrive, as when 0-1 fills.
        let records = [vec![link(true, 6, 5, 30_900), link(true, 10, 5, 30_930)], s5_reports(1, 29), to_40_s()].concat();
        assert!(yes(&records));
        assert!(!yes(&[vec![link(true, 6, 5, 30_900)], to_40_s()].concat()), "one is not");
    }

    #[test]
    fn a_third_neighbour_that_heard_s5_vetoes() {
        let two = vec![link(true, 6, 5, 20_900), link(true, 10, 5, 20_900), link(false, 6, 5, 26_002), link(false, 10, 5, 26_002)];
        let quiet = s5_reports(1, 19);
        // S0 counts no keepalive either: 3 of 3.
        let s0_zero = counts(1, 39, |n, s| if (22..=26).contains(&s) || n != 0 { 0 } else { 10 })
            .into_iter()
            .filter(|r| matches!(r, Record::Latency { switch: 0, end_s: 23, .. }));
        assert!(yes(&[two.clone(), quiet.clone(), s0_zero.collect()].concat()));
        // S0 hears S5: 2 of 3 is not enough.
        let s0_hears = counts(23, 23, |_, _| 10).into_iter().filter(|r| matches!(r, Record::Latency { switch: 0, .. }));
        assert!(!yes(&[two.clone(), quiet.clone(), s0_hears.collect()].concat()));
        // No word from S0: 2 of 2.
        assert!(yes(&[two, quiet].concat()));
    }

    #[test]
    fn some_of_s5s_links_down_is_not_the_egg() {
        // 0-5 and 5-6 down: S5 still reports through S10 ...
        let two = vec![link(true, 0, 5, 20_000), link(true, 6, 5, 20_000), link(false, 0, 5, 25_002), link(false, 6, 5, 25_002)];
        assert!(!yes(&[two.clone(), s5_reports(1, 39)].concat()));
        // ... and S10 counts its keepalives, should those reports be lost.
        let s10_hears = counts(1, 39, |n, s| if n != 10 && (21..=25).contains(&s) { 0 } else { 10 });
        assert!(!yes(&[two.clone(), s10_hears].concat()));
        assert!(yes(&[two, s5_reports(1, 19), s5_reports(26, 39)].concat()), "without either, it reads as down");
    }

    #[test]
    fn a_window_ending_as_s5_returns_is_not_hearing_it_inside() {
        // Down 19.9 to 23.0 s: timers run late, so the window ending at 23 s
        // holds the first keepalive back.
        let records = [switch_down(5, 19_900, Some(23_002)), counts(1, 39, |_, s| if (21..=22).contains(&s) { 0 } else { 10 })].concat();
        assert!(yes(&records));
    }

    #[test]
    fn neighbours_quiet_at_different_times_is_not_the_egg() {
        let apart = [
            link(true, 0, 5, 10_000),
            link(true, 6, 5, 20_000),
            link(true, 10, 5, 30_000),
        ];
        assert!(!yes(&[apart.to_vec(), to_40_s()].concat()));
    }

    #[test]
    fn a_lost_heard_is_caught_by_the_counts() {
        // Down 20.0 to 21.5 s; the HEARDs never arrived, the counts did.
        let records = [switch_down(5, 20_000, None), counts(1, 39, |_, s| if s == 21 { 0 } else { 10 })].concat();
        assert!(!yes(&records));
    }

    #[test]
    fn a_lost_silent_is_made_up_by_quiet_windows() {
        // S10's SILENT and HEARD never arrived; its counts say the same.
        let records = [
            vec![link(true, 0, 5, 20_900), link(true, 6, 5, 20_900), link(false, 0, 5, 26_002), link(false, 6, 5, 26_002)],
            counts(1, 39, |_, s| if (22..=26).contains(&s) { 0 } else { 10 }),
        ]
        .concat();
        assert!(yes(&records));
    }

    #[test]
    fn counts_on_even_windows_only_still_cover_a_lost_silent() {
        let even: Vec<Record> = counts(1, 39, |_, s| if (22..=26).contains(&s) { 0 } else { 10 })
            .into_iter()
            .filter(|r| matches!(r, Record::Latency { end_s, .. } if end_s % 2 == 0))
            .collect();
        let records =
            [vec![link(true, 0, 5, 20_900), link(true, 6, 5, 20_900), link(false, 0, 5, 26_002), link(false, 6, 5, 26_002)], even]
                .concat();
        assert!(yes(&records));
    }

    #[test]
    fn bytes_from_s5_during_the_silence_mean_it_was_up() {
        // Keepalives lost, but S5 kept sending: congestion, not a failure.
        let records = [switch_down(5, 20_000, Some(26_002)), load(1, 39, |_| 900)].concat();
        assert!(!yes(&records));
        let silent_load = load(1, 39, |s| if (20..26).contains(&s) { 0 } else { 900 });
        assert!(yes(&[switch_down(5, 20_000, Some(26_002)), silent_load].concat()));
    }

    #[test]
    fn bytes_in_the_seconds_at_either_end_do_not_veto() {
        // 20 and 25 each hold some time when S5 was up.
        let edges = load(1, 39, |s| if (21..25).contains(&s) { 0 } else { 900 });
        assert!(yes(&[switch_down(5, 20_100, Some(25_502)), edges].concat()));
    }
}
