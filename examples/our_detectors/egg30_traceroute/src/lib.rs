//! # egg30_traceroute — Mapper walks a TTL ladder from S4
//!
//! Our own name for an egg seen in truth run 1: Mapper (at S4) sends 20
//! UDP packets a second of 64 B toward its target, with starting TTLs
//! 1, 2, 3 ... like `traceroute`. Only 10-14 of the 20 are delivered.
//! Packets arrive with TTL 0 at S4 from its host, then at S3 from S4, S2
//! from S3 and S7 from S2: one hop further for each step of the ladder.
//!
//! The near misses we test against: a forwarding loop after a link fails
//! (the harness never reconverges, so S1<->S6 and S2<->S7 bounce packets
//! until their TTL runs out, which also makes TTL-0 arrivals), Ping (the
//! same rate and size at a normal TTL), Mapper at a normal TTL, and a
//! ladder from another customer at another switch.
//!
//! **What is measured.** Every switch counts each customer packet by the
//! TTL it arrives with and the port it came in on, and each second
//! reports the lowest TTL seen per port (MINTTL; port 100 is every host
//! port together). The `traceroute` build of `our_logger` sends only rows
//! at TTL 8 or under, and S4 logs.
//!
//! **The rule.** What tells a traceroute from a loop is *where* the low
//! TTL first appears. A host sends at 64 (the first switch sees 63), so a
//! low TTL on a host port can only be a host choosing it: a probe. A loop
//! burns its TTL hop by hop, so its low TTLs appear only on the switch
//! ports of the looping pair, never on a host port. The egg is the host
//! ports of `TRACE_SWITCH` taking in a packet at `HOST_LOW_TTL` or under
//! in at least `MIN_WINDOWS` one-second windows.
//!
//! Real-network analogue: a router's per-interface "TTL expired in
//! transit" counters (ICMP Time Exceeded sent, `icmpOutTimeExcds`) and IP
//! TTL histograms on the edge interfaces, as sFlow/IPFIX collectors keep
//! them. A traceroute raises them first on the edge interface facing one
//! host, then one hop further each step; a forwarding loop raises them
//! only on the looping link pair.

use log_views::{Record, ttl};

/// Mapper's switch, where its ladder starts [claude: the place held still
/// in every egg won so far]. `None` would accept a ladder at any switch.
const TRACE_SWITCH: Option<u8> = Some(4);
/// A host-port packet at or under this TTL (as the switch sees it, one
/// taken) is a probe [claude]. A ladder's first rung reads 0; every
/// ordinary sender reads 63 at its own switch. 8 is the most the
/// `traceroute` build logs.
const HOST_LOW_TTL: u8 = 8;
/// Fewer windows than this is too little to say yes on [claude]. Measured
/// on worlds/traceroute (39 runs): every positive has all 39, and the
/// worst negative (run11, a 1 s burst of TTL-2 packets at S4) has 2,
/// because its burst straddles a window edge. 15 sits 13 above the burst
/// and 24 below every positive; a ladder must run 15 of the 39 s.
const MIN_WINDOWS: usize = 15;

fn detect(log: &[u8]) -> bool {
    let records = Record::decode(log);
    let windows: std::collections::BTreeSet<u16> = ttl::per_port(&records)
        .into_iter()
        .filter(|&((switch, port), _)| port == ttl::HOST_PORT && TRACE_SWITCH.is_none_or(|s| s == switch))
        .flat_map(|(_, rows)| rows.into_iter().filter(|&(_, t)| t <= HOST_LOW_TTL).map(|(end_s, _)| end_s))
        .collect();
    windows.len() >= MIN_WINDOWS
}

switch_program_sdk::detect_program!(detect);

#[cfg(test)]
mod tests {
    use super::*;
    use log_views::ttl::HOST_PORT;

    const LAST_S: u16 = 39;

    fn log(records: &[Record]) -> Vec<u8> {
        records.iter().flat_map(Record::encode).collect()
    }

    /// One MINTTL row per (switch, port, ttl) in every window `secs`.
    fn rows(secs: impl Iterator<Item = u16> + Clone, at: &[(u8, u16, u8)]) -> Vec<Record> {
        let mut out = Vec::new();
        for &(switch, port, ttl) in at {
            out.extend(secs.clone().map(|end_s| Record::MinTtl { switch, end_s, ports: vec![(port, ttl)] }));
        }
        out
    }

    /// Mapper's ladder as run 1 showed it: TTL 0 at S4 from its host, S3
    /// from S4 (port 1), S2 from S3 (port 2), S7 from S2 (port 0).
    fn ladder(secs: impl Iterator<Item = u16> + Clone) -> Vec<Record> {
        rows(secs, &[(4, HOST_PORT, 0), (3, 1, 0), (2, 2, 0), (7, 0, 0)])
    }

    /// The loops after link 1-2 fails, from 17 s: S1<->S6 and S2<->S7 at
    /// TTL 0-1 on their switch ports.
    fn loops() -> Vec<Record> {
        rows(17..=LAST_S, &[(1, 2, 0), (6, 0, 1), (2, 3, 0), (7, 0, 1)])
    }

    /// The unfiltered truth build: every port at an ordinary TTL.
    fn ordinary() -> Vec<Record> {
        rows(1..=LAST_S, &[(4, HOST_PORT, 63), (4, 0, 61), (1, HOST_PORT, 63), (3, 1, 61), (7, 0, 62)])
    }

    #[test]
    fn mappers_ladder_all_run_is_the_egg() {
        assert!(detect(&log(&ladder(1..=LAST_S))));
    }

    #[test]
    fn the_ladder_among_ordinary_rows_is_the_egg() {
        // As the truth build logs it: low and ordinary rows side by side.
        assert!(detect(&log(&[ordinary(), ladder(1..=LAST_S)].concat())));
    }

    #[test]
    fn the_ladder_with_loops_running_is_the_egg() {
        assert!(detect(&log(&[loops(), ladder(1..=LAST_S)].concat())));
    }

    #[test]
    fn only_the_first_rung_is_needed() {
        // Further rungs' reports lost: S4's own row is enough.
        assert!(detect(&log(&rows(1..=LAST_S, &[(4, HOST_PORT, 0)]))));
    }

    #[test]
    fn a_ladder_starting_late_is_the_egg() {
        assert!(detect(&log(&ladder(25..=LAST_S))));
    }

    #[test]
    fn a_short_low_ttl_burst_at_s4_is_not_the_egg() {
        // worlds/traceroute run11: TTL-2 packets for 1 s at 12 s read 1 at
        // S4's host port in 2 windows, and 0 at S3 from S4.
        assert!(!detect(&log(&[ordinary(), rows(12..=13, &[(4, HOST_PORT, 1), (3, 1, 0)])].concat())));
    }

    #[test]
    fn a_few_windows_are_not_enough() {
        assert!(!detect(&log(&ladder(10..(10 + MIN_WINDOWS as u16 - 1)))));
        assert!(detect(&log(&ladder(10..(10 + MIN_WINDOWS as u16)))));
    }

    #[test]
    fn loops_alone_are_not_the_egg() {
        assert!(!detect(&log(&loops())));
        assert!(!detect(&log(&[ordinary(), loops()].concat())));
    }

    #[test]
    fn a_loop_through_s4_is_not_the_egg() {
        // TTL 0 on S4's switch ports, its host port ordinary.
        assert!(!detect(&log(&[ordinary(), rows(1..=LAST_S, &[(4, 0, 0), (4, 1, 0)])].concat())));
    }

    #[test]
    fn ordinary_ttls_are_not_the_egg() {
        // Ping and Mapper at a normal TTL: 63 at their own switch.
        assert!(!detect(&log(&ordinary())));
    }

    #[test]
    fn a_ladder_at_another_switch_is_not_the_egg() {
        assert!(!detect(&log(&rows(1..=LAST_S, &[(1, HOST_PORT, 0), (0, 1, 0), (5, 0, 0)]))));
    }

    #[test]
    fn the_host_threshold_is_inclusive() {
        assert!(detect(&log(&rows(1..=LAST_S, &[(4, HOST_PORT, HOST_LOW_TTL)]))));
        assert!(!detect(&log(&rows(1..=LAST_S, &[(4, HOST_PORT, HOST_LOW_TTL + 1)]))));
    }

    #[test]
    fn an_empty_or_cut_log_is_not_the_egg() {
        assert!(!detect(&[]));
        let mut cut = log(&ladder(1..=3));
        cut.truncate(cut.len() - 1);
        assert!(!detect(&cut));
    }

    #[test]
    fn a_log_cut_after_enough_windows_is_still_the_egg() {
        let mut cut = log(&ladder(1..=LAST_S));
        cut.truncate(cut.len() / 2 + 3);
        assert!(detect(&cut));
    }
}
