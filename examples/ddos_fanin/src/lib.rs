//! # ddos_fanin — many-to-one UDP flood, seen by the victim's switch
//!
//! Another team won the DDoS egg (Egg 11) with this rule, and we copy it
//! [user]: some destination-address bucket receives at least 600 UDP
//! packets a second from at least 8 distinct source slots, for a
//! six-second span that tolerates one missing sampled second.
//!
//! **Buckets and slots** [user]. A destination bucket is the low four bits
//! of the destination address and a source slot the low four bits of the
//! source address: 16 of each, not full IP identities. It is a coarse
//! fingerprint of distributed fan-in, not a per-IP detector: two victims
//! sharing low bits add up, and 100 attackers sharing 7 low-bit values
//! count as 7.
//!
//! **What is measured** (`switch.rs`). S7 counts every UDP packet it
//! sends out of one of its host ports, by (destination bucket, source
//! slot) [user: S7 host egress, the victim's view; truth runs 1-2 put the
//! flood's target on an S7 host]. Each second it logs, for each bucket
//! that received any UDP, the packets and a 16-bit map of the source slots
//! that sent them.
//!
//! **The rule.** A bucket's second qualifies with `MIN_PACKETS` packets
//! from `MIN_SLOTS` slots. The egg is `SPAN` consecutive seconds of one
//! bucket in which every logged second qualifies and at most `MAX_MISSING`
//! is absent from the log [user: "missing" means not logged, not "failed
//! the thresholds"]. A logged second in which the bucket got nothing is a
//! failing second. There is no baseline, size, reply or dominance test.
//!
//! Truth runs 1-2: the flood is 2,000 and 2,500 pkt/s of 64 B UDP from
//! ~155 Home users hosts (all 16 slots) for 15 s; no other UDP receiver
//! tops ~320 pkt/s.
//!
//! Real-network analogue: per-destination-prefix flow counters at the
//! victim's edge router (NetFlow/IPFIX aggregated by destination, with a
//! source-diversity sketch), polled every second, as FastNetMon-style
//! volumetric DDoS detectors do.

use std::collections::BTreeMap;

#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);

/// First byte of every record, so a foreign byte ends the parse.
pub const TAG: u8 = 0xdf;
/// Destination buckets, and source slots per bucket: the low four bits.
pub const BUCKETS: usize = 16;
pub const MIN_PACKETS: u32 = 600;
pub const MIN_SLOTS: u32 = 8;
pub const SPAN: usize = 6;
pub const MAX_MISSING: usize = 1;

const HEADER: usize = 4;
const ROW: usize = 7;

/// One bucket's second: UDP packets received, and bit `s` set when source
/// slot `s` sent any of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bucket {
    pub packets: u32,
    pub sources: u16,
}

/// A logged second: every bucket that received UDP. An absent bucket got none.
pub type Second = BTreeMap<u8, Bucket>;

/// `[TAG, second u16 LE, n]`, then n rows of `[bucket, packets u32 LE, sources u16 LE]`.
pub fn encode(second: u16, buckets: &Second) -> Vec<u8> {
    let mut out = vec![TAG];
    out.extend(second.to_le_bytes());
    out.push(buckets.len() as u8);
    for (&bucket, b) in buckets {
        out.push(bucket);
        out.extend(b.packets.to_le_bytes());
        out.extend(b.sources.to_le_bytes());
    }
    out
}

/// Every whole record up to the first one that is cut short or malformed.
pub fn decode(log: &[u8]) -> BTreeMap<u16, Second> {
    let mut seconds = BTreeMap::new();
    let mut at = 0;
    while let Some((second, buckets, len)) = record(&log[at..]) {
        seconds.entry(second).or_insert(buckets);
        at += len;
    }
    seconds
}

fn record(bytes: &[u8]) -> Option<(u16, Second, usize)> {
    let header = bytes.get(..HEADER)?;
    let n = header[3] as usize;
    if header[0] != TAG || n > BUCKETS {
        return None;
    }
    let len = HEADER + n * ROW;
    let rows = bytes.get(HEADER..len)?;
    let buckets: Second = rows
        .chunks_exact(ROW)
        .map(|r| {
            let packets = u32::from_le_bytes(r[1..5].try_into().unwrap());
            let sources = u16::from_le_bytes(r[5..7].try_into().unwrap());
            (r[0], Bucket { packets, sources })
        })
        .collect();
    let valid = buckets.len() == n && buckets.keys().all(|&b| (b as usize) < BUCKETS);
    valid.then(|| (u16::from_le_bytes([header[1], header[2]]), buckets, len))
}

pub fn qualifies(b: Bucket) -> bool {
    b.packets >= MIN_PACKETS && b.sources.count_ones() >= MIN_SLOTS
}

/// Whether `bucket` floods across this window of seconds (`None` = not logged).
fn floods(window: &[Option<&Second>], bucket: u8) -> bool {
    let missing = window.iter().filter(|s| s.is_none()).count();
    missing <= MAX_MISSING
        && window
            .iter()
            .flatten()
            .all(|s| qualifies(s.get(&bucket).copied().unwrap_or_default()))
}

pub fn detect(log: &[u8]) -> bool {
    let seconds = decode(log);
    let Some(&last) = seconds.keys().next_back() else {
        return false;
    };
    let timeline: Vec<Option<&Second>> = (0..=last).map(|s| seconds.get(&s)).collect();
    (0..BUCKETS as u8).any(|bucket| timeline.windows(SPAN).any(|w| floods(w, bucket)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VICTIM: u8 = 5;
    const ALL: u16 = 0xffff;
    const EIGHT: u16 = 0x00ff;
    const SEVEN: u16 = 0x007f;

    /// A 39-second log: `flood` (packets, sources) into VICTIM in the seconds
    /// listed, and a little ordinary UDP into bucket 2 every second.
    fn log(flood_seconds: impl Fn(u16) -> bool, packets: u32, sources: u16) -> Vec<u8> {
        (0..39u16)
            .flat_map(|s| {
                let mut second = Second::from([(2, Bucket { packets: 300, sources: ALL })]);
                if flood_seconds(s) {
                    second.insert(VICTIM, Bucket { packets, sources });
                }
                encode(s, &second)
            })
            .collect()
    }

    fn without_seconds(log: &[u8], drop: &[u16]) -> Vec<u8> {
        decode(log)
            .iter()
            .filter(|(s, _)| !drop.contains(s))
            .flat_map(|(&s, b)| encode(s, b))
            .collect()
    }

    #[test]
    fn a_fifteen_second_flood_from_every_slot_is_the_egg() {
        assert!(detect(&log(|s| (15..30).contains(&s), 2000, ALL)));
    }

    #[test]
    fn exactly_600_packets_from_exactly_8_slots_for_6_seconds_is_enough() {
        assert!(detect(&log(|s| (15..21).contains(&s), 600, EIGHT)));
    }

    #[test]
    fn only_599_packets_a_second_is_not() {
        assert!(!detect(&log(|s| (15..30).contains(&s), 599, ALL)));
    }

    #[test]
    fn seven_source_slots_are_not() {
        assert!(!detect(&log(|s| (15..30).contains(&s), 5000, SEVEN)));
    }

    #[test]
    fn five_qualifying_seconds_are_not() {
        assert!(!detect(&log(|s| (15..20).contains(&s), 2000, ALL)));
    }

    #[test]
    fn one_unlogged_second_inside_the_span_is_tolerated() {
        let flood = log(|s| (15..21).contains(&s), 2000, ALL);
        assert!(detect(&without_seconds(&flood, &[17])));
    }

    #[test]
    fn two_unlogged_seconds_inside_the_span_are_not() {
        let flood = log(|s| (15..21).contains(&s), 2000, ALL);
        assert!(!detect(&without_seconds(&flood, &[16, 18])));
    }

    #[test]
    fn a_logged_second_without_the_flood_breaks_the_span() {
        assert!(!detect(&log(|s| (15..30).contains(&s) && s % 5 != 0, 2000, ALL)));
    }

    #[test]
    fn floods_into_different_buckets_do_not_join() {
        let joined: Vec<u8> = (0..39u16)
            .flat_map(|s| {
                let bucket = if s < 18 { 3 } else { 4 };
                let busy = (15..21).contains(&s);
                encode(s, &if busy { Second::from([(bucket, Bucket { packets: 2000, sources: ALL })]) } else { Second::new() })
            })
            .collect();
        assert!(!detect(&joined));
    }

    #[test]
    fn a_steady_flood_all_run_counts_because_there_is_no_baseline() {
        assert!(detect(&log(|_| true, 700, ALL)));
    }

    #[test]
    fn empty_log_is_false() {
        assert!(!detect(&[]));
    }

    #[test]
    fn a_log_cut_mid_record_keeps_every_whole_record_before_the_cut() {
        let flood = log(|s| (15..30).contains(&s), 2000, ALL);
        let cut = &flood[..flood.len() - 3];
        assert_eq!(decode(cut).len(), 38);
        assert!(detect(cut));
    }

    #[test]
    fn a_foreign_byte_ends_the_parse() {
        let mut flood = log(|s| (15..30).contains(&s), 2000, ALL);
        let at = encode(0, &Second::from([(2, Bucket { packets: 300, sources: ALL })])).len() * 10;
        flood[at] = 0;
        assert_eq!(decode(&flood).len(), 10);
        assert!(!detect(&flood));
    }

    #[test]
    fn records_round_trip() {
        let second = Second::from([(0, Bucket { packets: 1, sources: 1 }), (15, Bucket { packets: u32::MAX, sources: ALL })]);
        assert_eq!(decode(&encode(300, &second)), BTreeMap::from([(300, second)]));
    }
}
