//! Written deltas: the logging switch writes a LATENCY record as the rows
//! that differ from the last LATENCY it wrote for the same switch, when
//! both list the same ports in the same order. The reference is what the
//! log already holds, so a reader rebuilds every record exactly; and it
//! moves only when a write succeeds, so a record the cap refuses is never
//! built on. Run3 IP records also share a commit-on-write exact-IP dictionary.

use super::{Reader, Record, TAG_LATENCY_DELTA, TAG_LATENCY_SHORT};
use std::collections::HashMap;

/// A LATENCY delta row's flags: which fields follow `[row u8][flags u8]`.
const NEIGHBOUR: u8 = 1;
const COUNT: u8 = 2;
/// One delay, for p1 = p50 = p99.
const FLAT: u8 = 4;
const DELAYS: u8 = 8;

/// LATENCY_SHORT row width: port, neighbour, count, p1/p50/p99 as u16.
const WIDTH: usize = 9;

/// The last LATENCY written for each switch, as LATENCY_SHORT bytes.
#[derive(Default)]
pub struct Written {
    last: HashMap<u8, Vec<u8>>,
    ips: super::log_ips::Dictionary,
    legacy_ips: super::legacy_log_ips::Dictionary,
}

impl Written {
    /// `r` as the log carries it now: for a LATENCY, a delta against the
    /// last one written for its switch when that is shorter; else plain.
    pub fn encode(&self, r: &Record) -> Vec<u8> {
        let plain = r.encode();
        match self.ips.encode(r, &plain) {
            Ok(Some(packed)) => return packed,
            Err(()) => return Vec::new(), // Explicitly rejected; caller records exhaustion.
            Ok(None) => {}
        }
        if plain[0] != TAG_LATENCY_SHORT {
            return plain;
        }
        let Some(was) = self.last.get(&plain[1]).filter(|was| same_ports(was, &plain)) else { return plain };
        let delta = rows(was).zip(rows(&plain)).enumerate().filter(|(_, (was, now))| was != now).fold(
            vec![TAG_LATENCY_DELTA, plain[1], plain[2], plain[3], 0],
            |mut delta, (k, (was, now))| {
                delta[4] += 1;
                delta.push(k as u8);
                push_change(&mut delta, was, now);
                delta
            },
        );
        if delta.len() < plain.len() { delta } else { plain }
    }

    /// Make `r`, if a LATENCY just written, what later LATENCY for its
    /// switch is written against.
    pub fn wrote(&mut self, r: &Record) {
        self.legacy_ips.wrote(r);
        self.wrote_output(r);
    }

    /// Active writer has no historical mode dictionary to maintain.
    pub fn wrote_output(&mut self, r: &Record) {
        self.ips.wrote(r);
        if let Record::Latency { switch, .. } = r {
            self.last.insert(*switch, r.encode());
        }
    }

    pub(crate) fn read_ips(&self, tag: u8, r: &mut Reader) -> Option<Record> {
        if tag == 52 || tag == 53 {self.legacy_ips.read(tag,r)} else {self.ips.read(tag,r)}
    }

    /// The LATENCY_SHORT bytes the delta at `r` stands for, `r` moved past
    /// it. None if it is cut short, or names a switch or row nothing
    /// written before holds.
    pub(crate) fn read_delta(&self, r: &mut Reader) -> Option<Vec<u8>> {
        let (head, n) = (r.take::<3>()?, r.u8()?);
        let mut plain = self.last.get(&head[0])?.clone();
        plain[2..4].copy_from_slice(&head[1..]);
        for _ in 0..n {
            let at = 5 + WIDTH * r.u8()? as usize;
            let row = plain.get_mut(at..at + WIDTH)?;
            let flags = r.u8()?;
            if flags & !(NEIGHBOUR | COUNT | FLAT | DELAYS) != 0 {
                return None;
            }
            if flags & NEIGHBOUR != 0 {
                row[1] = r.u8()?;
            }
            if flags & COUNT != 0 {
                row[2] = r.u8()?;
            }
            if flags & FLAT != 0 {
                row[3..].copy_from_slice(&r.take::<2>()?.repeat(3));
            }
            if flags & DELAYS != 0 {
                row[3..].copy_from_slice(&r.take::<6>()?);
            }
        }
        Some(plain)
    }
}

/// A LATENCY_SHORT record's rows, after its 5 B head.
fn rows(plain: &[u8]) -> std::slice::Chunks<'_, u8> {
    plain[5..].chunks(WIDTH)
}

/// Whether two LATENCY_SHORT records list the same ports, in the same order.
fn same_ports(was: &[u8], now: &[u8]) -> bool {
    was.len() == now.len() && rows(was).zip(rows(now)).all(|(w, n)| w[0] == n[0])
}

/// A changed LATENCY row's `[flags]` and the fields they name, onto `delta`.
fn push_change(delta: &mut Vec<u8>, was: &[u8], now: &[u8]) {
    let flat = now[3..5] == now[5..7] && now[5..7] == now[7..9];
    let (neighbour, count, delays) = (now[1] != was[1], now[2] != was[2], now[3..] != was[3..]);
    let fields = [(neighbour, NEIGHBOUR, &now[1..2]), (count, COUNT, &now[2..3]), (delays && flat, FLAT, &now[3..5]), (delays && !flat, DELAYS, &now[3..])];
    delta.push(fields.iter().filter(|(on, ..)| *on).fold(0, |flags, (_, bit, _)| flags | bit));
    delta.extend(fields.iter().filter(|(on, ..)| *on).flat_map(|(.., field)| field.iter()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PortLatency;

    fn latency(switch: u8, end_s: u16, rows: &[(u16, u8, u16, [u32; 3])]) -> Record {
        let ports = rows.iter().map(|&(port, neighbour, count, [p1, p50, p99])| PortLatency { port, neighbour, count, p1, p50, p99 }).collect();
        Record::Latency { switch, end_s, ports }
    }

    /// `records` as the logging switch writes them, one after another.
    fn log_of(records: &[Record]) -> Vec<u8> {
        let mut written = Written::default();
        records
            .iter()
            .flat_map(|r| {
                let bytes = written.encode(r);
                written.wrote(r);
                bytes
            })
            .collect()
    }

    #[test]
    fn a_window_like_the_last_one_written_is_its_header_alone() {
        let first = latency(3, 6, &[(0, 4, 10, [500, 550, 900]), (2, 5, 10, [300, 300, 300])]);
        // 557 us is 55 in the log's 10 us units, as 550 is.
        let same = latency(3, 8, &[(0, 4, 10, [500, 557, 900]), (2, 5, 10, [300, 300, 300])]);
        let mut written = Written::default();
        assert_eq!(written.encode(&first), first.encode(), "nothing written before it: plain");
        written.wrote(&first);
        assert_eq!(written.encode(&same), [TAG_LATENCY_DELTA, 3, 8, 0, 0]);
    }

    #[test]
    fn a_latency_delta_carries_only_the_fields_that_changed_and_reads_back() {
        let first = latency(3, 6, &[(0, 4, 10, [500, 550, 900]), (2, 5, 10, [300, 300, 300]), (3, 6, 10, [100, 200, 300])]);
        let next = latency(3, 7, &[(0, 4, 12, [500, 550, 900]), (2, 5, 10, [400, 400, 400]), (3, 9, 10, [110, 210, 310])]);
        let log = log_of(&[first.clone(), next.clone()]);
        #[rustfmt::skip]
        let delta = [TAG_LATENCY_DELTA, 3, 7, 0, 3,
            0, COUNT, 12,
            1, FLAT, 40, 0,
            2, NEIGHBOUR | DELAYS, 9, 11, 0, 21, 0, 31, 0];
        assert_eq!(&log[first.encode().len()..], delta);
        assert_eq!(Record::decode(&log), [first, next]);
    }

    #[test]
    fn a_links_record_is_written_plain_however_little_moved() {
        let first = Record::Links { switch: 3, sec: 6, ports: vec![(0, 1_000), (1, 2_000)] };
        let same = Record::Links { switch: 3, sec: 7, ports: vec![(0, 1_000), (1, 2_000)] };
        assert_eq!(log_of(&[first.clone(), same.clone()]), [first.encode(), same.encode()].concat());
    }

    #[test]
    fn a_latency_whose_ports_differ_from_the_last_is_written_plain_and_is_the_next_reference() {
        let row = |port: u16| (port, 4, 10, [500, 550, 900]);
        let two = latency(3, 6, &[row(0), row(1)]);
        let three = latency(3, 7, &[row(0), row(1), row(2)]);
        let reordered = latency(3, 8, &[row(1), row(0), row(2)]);
        let again = latency(3, 9, &[row(1), row(0), row(2)]);
        let log = log_of(&[two.clone(), three.clone(), reordered.clone(), again.clone()]);
        let plain = [&two, &three, &reordered].map(Record::encode).concat();
        assert_eq!(log, [plain, vec![TAG_LATENCY_DELTA, 3, 9, 0, 0]].concat());
        assert_eq!(Record::decode(&log), [two, three, reordered, again]);
    }

    #[test]
    fn a_delta_no_shorter_than_plain_is_written_plain() {
        let first = latency(3, 6, &[(0, 4, 10, [500, 550, 900])]);
        // Every field moved: [row][flags][neighbour][count][3 delays], 11 B against a 9 B row.
        let next = latency(3, 7, &[(0, 5, 11, [510, 560, 910])]);
        let log = log_of(&[first.clone(), next.clone()]);
        assert_eq!(log, [first.encode(), next.encode()].concat());
        assert_eq!(Record::decode(&log), [first, next]);
    }

    #[test]
    fn each_switch_is_held_to_the_last_latency_written_for_it() {
        let rows = [(0, 4, 10, [500, 550, 900])];
        let s3 = latency(3, 6, &rows);
        let s4 = latency(4, 6, &[(0, 4, 10, [800, 800, 800])]);
        let s3_links = Record::Links { switch: 3, sec: 6, ports: vec![(0, 1_000)] };
        let s3_again = latency(3, 7, &rows);
        let log = log_of(&[s3.clone(), s4.clone(), s3_links.clone(), s3_again.clone()]);
        assert!(log.ends_with(&[TAG_LATENCY_DELTA, 3, 7, 0, 0]), "{log:?}");
        assert_eq!(Record::decode(&log), [s3, s4, s3_links, s3_again]);
    }

    #[test]
    fn a_delta_with_nothing_before_it_a_row_past_its_end_or_cut_short_ends_the_log() {
        let first = latency(3, 6, &[(0, 4, 10, [500, 550, 900])]);
        let n = first.encode().len();
        assert_eq!(Record::decode_with_bytes_read(&[TAG_LATENCY_DELTA, 3, 7, 0, 0]), (vec![], 0));
        let other_switch = [first.encode(), vec![TAG_LATENCY_DELTA, 4, 7, 0, 0]].concat();
        assert_eq!(Record::decode_with_bytes_read(&other_switch), (vec![first.clone()], n));
        let past_end = [first.encode(), vec![TAG_LATENCY_DELTA, 3, 7, 0, 1, 1, COUNT, 12]].concat();
        assert_eq!(Record::decode_with_bytes_read(&past_end), (vec![first.clone()], n));
        let whole = [first.encode(), vec![TAG_LATENCY_DELTA, 3, 7, 0, 1, 0, FLAT, 40, 0]].concat();
        for cut in n..whole.len() {
            assert_eq!(Record::decode_with_bytes_read(&whole[..cut]), (vec![first.clone()], n), "cut at {cut}");
        }
    }
}
