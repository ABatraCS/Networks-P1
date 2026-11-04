//! # egg22_long_pause — practice egg 22, the long pause
//!
//! Spotify stops sending for ten seconds or more, then carries on. The near
//! misses are Spotify pausing 2 s, and another customer pausing 10 s.
//!
//! **Which customer is Spotify.** Ranges are dealt afresh every run, so it
//! is found by how it sends, from ingress `TRAFFIC` at the edge (what the
//! customer *sent*, not what got through):
//! - it is TCP (Fortnite and Jane Street are UDP);
//! - it is a ~2 Mbit/s stream, not a bulk transfer: Steam fills its
//!   10 Mbit/s link, and a median over `BULK_KBPS` is Steam;
//! - of the TCP streams left, it has the fewest breaks (silences of 3 s
//!   or more): Spotify one at most, its pause; Amazon, 8 s on and 8 s
//!   off, two in a 39 s log;
//! - on a tie, it sends in the largest share of its seconds: Amazon in
//!   about half, Spotify in all but its pause, ~70% even with a 12 s
//!   pause. This holds whatever phase Amazon starts in, and an Amazon that
//!   also pauses only sends less. The breaks come first because on the
//!   grid truth runs the scanner's probes, sent from Amazon's range in its
//!   off phase, raise Amazon's share to Spotify's (71%).
//!
//! Rate is not used beyond telling Steam apart: on the grid, the loop
//! after link 1-2 fails holds a starved Spotify at its AIMD floor, and its
//! median rate fell below Amazon's.
//!
//! **What a pause is.** A second in which Spotify sent *no* data packet,
//! counted only where its entry switch's `TRAFFIC` for that second reached
//! the log. A paused sender sends nothing at all, retransmissions
//! included. A sender starved by the network (the grid's forwarding loop
//! after link 1-2 fails) keeps sending at its AIMD floor, one packet per
//! round trip, so it never reads as paused. A second whose report was lost
//! (a full log, a dropped report) is unknown: it neither counts toward a
//! pause nor ends one. The egg is a run of at least `PAUSE_MIN_S` such
//! seconds after Spotify first sent: 10 s of pause leaves at least 9 whole
//! silent seconds, a 2 s pause at most 2. A pause still running when the
//! log ends counts too: the log's last second is 38, and a pause that began
//! late would otherwise never be seen to end.
//!
//! Real-network analogue: per-customer edge counters (sFlow/IPFIX at the
//! access port) and a flow-inactivity timeout, which fires on a flow that
//! sent nothing for N seconds, not on one that sent little.

use log_views::traffic::{self, Usage};
use log_views::{Record, customers};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// The egg pauses 10 s or more (at least 9 whole silent seconds) and the
/// near miss 2 s (at most 2): cut halfway.
const PAUSE_MIN_S: usize = 6;
/// A TCP customer whose median second is above this is a bulk transfer
/// (Steam fills its 10 Mbit/s link), not Spotify's ~2 Mbit/s stream. At
/// load 1.5 Spotify reaches ~3.7 Mbit/s.
const BULK_KBPS: u64 = 5_000;
/// A silence this long is a break in a stream. Spotify has at most one
/// (its pause); Amazon's 8 s off phases give it two in a 39 s log.
const BREAK_S: usize = 3;

/// Spotify's customer number: of the TCP streams that are not bulk, the
/// one with the fewest breaks, then the one that sends in the largest
/// share of the seconds from its first send to the end of the log.
fn spotify(records: &[Record], per_second: &BTreeMap<u8, BTreeMap<u16, Usage>>, last_sec: u16) -> Option<u8> {
    customers::profiles(records)
        .into_iter()
        .filter(|p| p.tcp_pkts > p.udp_pkts && p.median_kbps < BULK_KBPS)
        .filter_map(|p| {
            let series = per_second.get(&p.cust)?;
            let first = *series.iter().find(|(_, u)| u.data_pkts() > 0)?.0;
            let span = (last_sec.max(first) - first + 1) as u64;
            let breaks = silences(records, per_second, p.cust, last_sec).into_iter().filter(|&s| s >= BREAK_S).count();
            // Fewest silences first (Reverse), then share in thousandths.
            Some((Reverse(breaks), p.active_secs as u64 * 1000 / span, p.cust))
        })
        .max()
        .map(|(_, _, cust)| cust)
}

/// Every run of seconds `cust` was seen to send no data, after its first
/// send, as its length. Only seconds every one of its entry switches
/// reported count; a second some entry switch never reported is skipped,
/// neither counting nor ending a run.
fn silences(records: &[Record], per_second: &BTreeMap<u8, BTreeMap<u16, Usage>>, cust: u8, last_sec: u16) -> Vec<usize> {
    let Some(series) = per_second.get(&cust) else { return Vec::new() };
    let Some(first) = series.iter().find(|(_, u)| u.data_pkts() > 0).map(|(&s, _)| s) else { return Vec::new() };
    let entries = traffic::entry_switches(records).remove(&cust).unwrap_or_default();
    let reported = traffic::reported(records);
    let seen = |sec: u16| entries.iter().all(|sw| reported.get(sw).is_some_and(|secs: &BTreeSet<u16>| secs.contains(&sec)));
    let sent = |sec: u16| series.get(&sec).is_some_and(|u| u.data_pkts() > 0);
    let (mut runs, mut run) = (Vec::new(), 0);
    for sec in first..=last_sec {
        if sent(sec) {
            if run > 0 {
                runs.push(run);
            }
            run = 0;
        } else if seen(sec) {
            run += 1;
        }
    }
    if run > 0 {
        runs.push(run);
    }
    runs
}

/// The longest of `silences`, 0 without one.
fn longest_silence(records: &[Record], per_second: &BTreeMap<u8, BTreeMap<u16, Usage>>, cust: u8, last_sec: u16) -> usize {
    silences(records, per_second, cust, last_sec).into_iter().max().unwrap_or(0)
}

fn detect(log: &[u8]) -> bool {
    let records = log_views::decode(log);
    let per_second = traffic::per_second(&records);
    let Some(last_sec) = traffic::reported(&records).values().filter_map(|s| s.last().copied()).max() else {
        return false;
    };
    spotify(&records, &per_second, last_sec)
        .is_some_and(|cust| longest_silence(&records, &per_second, cust, last_sec) >= PAUSE_MIN_S)
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::Cell;
    use log_views::traffic::{CLASS_TCP, CLASS_UDP};

    const SPOTIFY: u8 = 1;
    const STEAM: u8 = 2;
    const AMAZON: u8 = 3;
    const JANE_STREET: u8 = 4;
    const LAST_SEC: u16 = 38;
    /// Each customer enters at its own switch; switch 9 only reports.
    const QUIET_SWITCH: u8 = 9;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One TRAFFIC record per second in `secs`, at `kbps`, from the
    /// customer's own switch (its number).
    fn sending(cust: u8, class: u8, kbps: u32, secs: impl Iterator<Item = u16>) -> Vec<Record> {
        secs.map(|sec| Record::Traffic { switch: cust, sec, cells: vec![Cell { cust, class, pkts: kbps as u16 / 8, bytes: kbps * 125 }] })
            .collect()
    }

    /// The empty TRAFFIC record every switch sends in every second of `secs`.
    fn reports(switches: &[u8], secs: impl Iterator<Item = u16> + Clone) -> Vec<Record> {
        switches.iter().flat_map(|&switch| secs.clone().map(move |sec| Record::Traffic { switch, sec, cells: vec![] })).collect()
    }

    fn whole_run() -> impl Iterator<Item = u16> + Clone {
        0..=LAST_SEC
    }

    fn pausing(from: u16, len: u16) -> impl Iterator<Item = u16> + Clone {
        whole_run().filter(move |&sec| sec < from || sec >= from + len)
    }

    /// Amazon's on phases, starting `offset` seconds into its 16 s cycle.
    fn amazon_on(offset: u16) -> impl Iterator<Item = u16> + Clone {
        whole_run().filter(move |sec| ((sec + offset) / 8) % 2 == 0)
    }

    fn header() -> Vec<Record> {
        let ranges = vec![(0x0a21_b200, 24), (0x0a06_7e00, 24), (0x0a40_0000, 24), (0x0a50_0000, 24)];
        [vec![Record::Customers(ranges)], reports(&[SPOTIFY, STEAM, AMAZON, JANE_STREET, QUIET_SWITCH], whole_run())].concat()
    }

    /// Steady Steam, Amazon from `offset` into its cycle, and a slow UDP
    /// customer, at rates either side of Spotify's.
    fn others(steam: Vec<Record>, amazon_offset: u16) -> Vec<Record> {
        [
            header(),
            steam,
            sending(AMAZON, CLASS_TCP, 900, amazon_on(amazon_offset)),
            sending(JANE_STREET, CLASS_UDP, 100, whole_run()),
        ]
        .concat()
    }

    fn steady_steam() -> Vec<Record> {
        sending(STEAM, CLASS_TCP, 9_800, whole_run())
    }

    fn spotify_pausing(from: u16, len: u16) -> Vec<Record> {
        sending(SPOTIFY, CLASS_TCP, 1_900, pausing(from, len))
    }

    fn detects(records: &[Vec<Record>]) -> bool {
        detect(&log(&records.concat()))
    }

    #[test]
    fn spotify_pausing_12_s_is_the_egg() {
        assert!(detects(&[others(steady_steam(), 0), spotify_pausing(14, 12)]));
    }

    #[test]
    fn spotify_pausing_10_s_is_the_egg() {
        assert!(detects(&[others(steady_steam(), 0), spotify_pausing(20, 9)]));
    }

    #[test]
    fn spotify_pausing_2_s_is_not_the_egg() {
        assert!(!detects(&[others(steady_steam(), 0), spotify_pausing(14, 2)]));
    }

    #[test]
    fn steam_pausing_10_s_is_not_the_egg() {
        let steam = sending(STEAM, CLASS_TCP, 9_800, pausing(14, 10));
        assert!(!detects(&[others(steam, 0), spotify_pausing(0, 0)]));
    }

    #[test]
    fn amazon_pausing_10_s_is_not_the_egg() {
        // Its pause joins two off phases into one long silence.
        let amazon = sending(AMAZON, CLASS_TCP, 900, amazon_on(0).filter(|&s| !(14..24).contains(&s)));
        let records = [header(), steady_steam(), amazon, sending(JANE_STREET, CLASS_UDP, 100, whole_run()), spotify_pausing(0, 0)];
        assert!(!detects(&records));
    }

    #[test]
    fn amazon_in_any_phase_with_spotify_steady_is_not_the_egg() {
        // Starting off, Amazon has only one off phase strictly inside its
        // data, like a paused Spotify, and a lower rate.
        for offset in 0..16 {
            assert!(!detects(&[others(steady_steam(), offset), spotify_pausing(0, 0)]), "Amazon offset {offset}");
        }
    }

    #[test]
    fn spotify_pausing_is_found_whatever_amazons_phase() {
        for offset in 0..16 {
            assert!(detects(&[others(steady_steam(), offset), spotify_pausing(17, 12)]), "Amazon offset {offset}");
        }
    }

    #[test]
    fn a_scanner_in_amazons_off_phase_does_not_make_it_spotify() {
        // Grid truth runs: probes from Amazon's range at 12-15 s lift its
        // share to a paused Spotify's, but it still has two breaks.
        let probes = (12..=15).map(|sec| Record::Traffic { switch: AMAZON, sec, cells: vec![Cell { cust: AMAZON, class: CLASS_TCP, pkts: 12, bytes: 720 }] });
        let records = [others(steady_steam(), 0), probes.collect(), spotify_pausing(14, 12)];
        assert!(detects(&records));
    }

    #[test]
    fn a_starved_spotify_still_sending_a_trickle_is_not_paused() {
        // The grid's loop after link 1-2 fails: acks stop coming back and
        // AIMD falls to its floor, a few packets a second.
        let starved = whole_run()
            .map(|sec| {
                let (pkts, bytes) = if sec >= 25 { (3, 3_000) } else { (240, 240_000) };
                Record::Traffic { switch: SPOTIFY, sec, cells: vec![Cell { cust: SPOTIFY, class: CLASS_TCP, pkts, bytes }] }
            })
            .collect();
        assert!(!detects(&[others(steady_steam(), 0), starved]));
    }

    #[test]
    fn lost_reports_are_not_silence() {
        // Spotify's switch lost its reports for 20-29 while Spotify sent.
        let mut records = [others(steady_steam(), 0), spotify_pausing(0, 0)].concat();
        records.retain(|r| !matches!(r, Record::Traffic { switch: SPOTIFY, sec: 20..=29, .. }));
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn a_lost_report_inside_a_pause_does_not_end_it() {
        let mut records = [others(steady_steam(), 0), spotify_pausing(14, 12)].concat();
        records.retain(|r| !matches!(r, Record::Traffic { switch: SPOTIFY, sec: 19 | 20, .. }));
        assert!(detect(&log(&records)));
    }

    #[test]
    fn a_pause_running_to_the_end_of_the_log_counts() {
        assert!(detects(&[others(steady_steam(), 0), spotify_pausing(29, 20)]));
    }

    #[test]
    fn a_log_cut_short_is_not_a_pause() {
        // The log filled at 30 s: nothing from any switch after it.
        let mut records = [others(steady_steam(), 0), spotify_pausing(0, 0)].concat();
        records.retain(|r| !matches!(r, Record::Traffic { sec: 30.., .. }));
        // Spotify's switch alone lost 30-38 while others still reported.
        let mut tail_lost = [others(steady_steam(), 0), spotify_pausing(0, 0)].concat();
        tail_lost.retain(|r| !matches!(r, Record::Traffic { switch: SPOTIFY, sec: 30.., .. }));
        assert!(!detect(&log(&records)));
        assert!(!detect(&log(&tail_lost)));
    }

    #[test]
    fn a_late_start_is_not_a_pause() {
        assert!(!detects(&[others(steady_steam(), 0), sending(SPOTIFY, CLASS_TCP, 1_900, 12..=LAST_SEC)]));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
