//! # egg22_long_pause — practice egg 22, the long pause
//!
//! Spotify stops sending for ten seconds or more, then carries on. Ranges
//! are dealt afresh every run, so Spotify is found by how it behaves: of
//! the customers sending mostly TCP, the ones that pause at most once
//! (Amazon goes 8 s on, 8 s off), the one with the lowest median rate
//! (Steam fills the link). The egg is a long gap between two seconds
//! Spotify sent in. The near misses are Spotify pausing 2 s, and Steam
//! pausing 10 s.

use log_views::{Record, customers, traffic};

/// The egg pauses 10 s or more and the near miss 2 s; the slack absorbs
/// which second a packet's count lands in.
const PAUSE_MIN_S: u16 = 6;
/// Spotify pauses at most once; Amazon's off phases give it two gaps.
const MAX_GAPS: usize = 1;

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let per_second = traffic::per_second(&records);
    customers::profiles(&records)
        .into_iter()
        .filter(|profile| profile.tcp_pkts > profile.udp_pkts && profile.gaps_3s <= MAX_GAPS)
        .min_by_key(|profile| profile.median_kbps)
        .and_then(|spotify| per_second.get(&spotify.cust))
        .and_then(traffic::longest_gap)
        .is_some_and(|(_, len)| len >= PAUSE_MIN_S)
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

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One TRAFFIC record per second in `secs`, at `kbps`.
    fn sending(cust: u8, class: u8, kbps: u32, secs: impl Iterator<Item = u16>) -> Vec<Record> {
        secs.map(|sec| Record::Traffic { switch: 0, sec, cells: vec![Cell { cust, class, pkts: 100, bytes: kbps * 125 }] })
            .collect()
    }

    fn whole_run() -> impl Iterator<Item = u16> {
        0..=LAST_SEC
    }

    fn pausing(from: u16, len: u16) -> impl Iterator<Item = u16> {
        whole_run().filter(move |&sec| sec < from || sec >= from + len)
    }

    /// Steady Steam, Amazon on and off from second 0, and a slow UDP
    /// customer, all with rates either side of Spotify's.
    fn others(steam: Vec<Record>) -> Vec<Record> {
        let amazon_on = whole_run().filter(|sec| (sec / 8) % 2 == 0);
        [
            vec![Record::Customers(vec![(0x0a21_b200, 24), (0x0a06_7e00, 24), (0x0a40_0000, 24), (0x0a50_0000, 24)])],
            steam,
            sending(AMAZON, CLASS_TCP, 500, amazon_on),
            sending(JANE_STREET, CLASS_UDP, 100, whole_run()),
        ]
        .concat()
    }

    fn steady_steam() -> Vec<Record> {
        sending(STEAM, CLASS_TCP, 10_000, whole_run())
    }

    #[test]
    fn spotify_pausing_12_s_is_the_egg() {
        let link_down = Record::Link { silent: true, switch: 1, neighbour: 2, port: 1, at_ms: 9_000 };
        let records = [others(steady_steam()), vec![link_down], sending(SPOTIFY, CLASS_TCP, 1_500, pausing(14, 12))].concat();
        assert!(detect(&log(&records)));
    }

    #[test]
    fn spotify_pausing_2_s_is_not_the_egg() {
        let records = [others(steady_steam()), sending(SPOTIFY, CLASS_TCP, 1_500, pausing(14, 2))].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn steam_pausing_10_s_is_not_the_egg() {
        let steam = sending(STEAM, CLASS_TCP, 10_000, pausing(14, 10));
        let records = [others(steam), sending(SPOTIFY, CLASS_TCP, 1_500, whole_run())].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn amazon_off_phases_with_spotify_steady_are_not_the_egg() {
        let records = [others(steady_steam()), sending(SPOTIFY, CLASS_TCP, 1_500, whole_run())].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn scanner_probes_in_amazons_off_phase_are_not_the_egg() {
        // As in practice egg 23 run 05: a scanner in Amazon's range splits
        // its first off phase, leaving it one long gap like a paused Spotify.
        let probes = sending(AMAZON, CLASS_TCP, 5, 10..=15);
        let records = [others(steady_steam()), probes, sending(SPOTIFY, CLASS_TCP, 1_500, whole_run())].concat();
        assert!(!detect(&log(&records)));
    }

    #[test]
    fn an_empty_log_is_not_the_egg() {
        assert!(!detect(&[]));
    }
}
