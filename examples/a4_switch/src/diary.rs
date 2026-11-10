//! Diary: controller state the replay cannot show, written with `log_write`.
//! Design: a4-notes/log-design.md. The AS log is 64 KiB per world; each of
//! our switches gets an equal share, so the log works whether the website
//! keeps every switch's writes or only one logging switch's.
//!
//! Every record is one write, little-endian, starting with
//! `kind u8, switch u32, t_ms u32`, then by kind:
//!   0 header   version u8, build u32
//!   1 link     port u16, up u8, cause u8, origin switch u32 (0 if none)
//!   2 border   known u8 (0: no live internal helper, borders unmeasured)
//!   3 counts   n u8, then n x (counter u8, value u16), nonzero only
//!   4 full     nothing: this switch's share is spent, later records lost
use std::collections::BTreeMap;
use switch_program_sdk::*;

pub const VERSION: u8 = 1;
/// Set by `A4_BUILD=<n> make program` to tie a log to a build; 0 if unset.
pub const BUILD: u32 = match option_env!("A4_BUILD") {
    Some(s) => match u32::from_str_radix(s, 10) {
        Ok(n) => n,
        Err(_) => panic!("A4_BUILD must be a u32"),
    },
    None => 0,
};
/// The AS log size the game website states (not in rules.json).
pub const LOG_CAP_BYTES: usize = 64 * 1024;
const PREFIX_BYTES: usize = 9;
/// Counts period, aligned to the 5 s meter epochs.
pub const COUNTS_NS: u64 = 5_000_000_000;

const KIND_HEADER: u8 = 0;
const KIND_LINK: u8 = 1;
const KIND_BORDER: u8 = 2;
const KIND_COUNTS: u8 = 3;
const KIND_FULL: u8 = 4;

/// Why the controller changed its belief about a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    Hello = 0,
    ProbeSilence = 1,
    ProbeReply = 2,
    Status = 3,
}

/// Per-period counters; the ids are part of the log format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Counter {
    HelloRefused = 0,
    LsaRefused = 1,
    ProbeRefused = 2,
    StatusRefused = 3,
    ProbeReplyRejected = 4,
    StatusRejected = 5,
}

impl Counter {
    /// The refusal counter for one of our injected control protocols.
    pub fn refused(proto: u8) -> Option<Self> {
        match proto {
            crate::router::PROTO_HELLO => Some(Self::HelloRefused),
            crate::control::PROTO_LSA => Some(Self::LsaRefused),
            crate::border::PROTO_PROBE => Some(Self::ProbeRefused),
            crate::border::PROTO_STATUS => Some(Self::StatusRefused),
            _ => None,
        }
    }
}

pub struct Diary {
    me: u32,
    share: usize,
    used: usize,
    full: bool,
}

impl Diary {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        let share = LOG_CAP_BYTES / info.switches.len().max(1);
        Self { me, share, used: 0, full: false }
    }

    #[cfg(test)]
    pub fn share(&self) -> usize {
        self.share
    }

    pub fn header(&mut self, now_ns: u64, build: u32) -> Vec<Action> {
        let mut body = vec![VERSION];
        body.extend(build.to_le_bytes());
        self.write(KIND_HEADER, now_ns, &body)
    }

    pub fn link(&mut self, now_ns: u64, port: u16, up: bool, cause: Cause, origin: u32) -> Vec<Action> {
        let mut body = port.to_le_bytes().to_vec();
        body.extend([up as u8, cause as u8]);
        body.extend(origin.to_le_bytes());
        self.write(KIND_LINK, now_ns, &body)
    }

    pub fn border(&mut self, now_ns: u64, known: bool) -> Vec<Action> {
        self.write(KIND_BORDER, now_ns, &[known as u8])
    }

    pub fn counts(&mut self, now_ns: u64, counts: &BTreeMap<Counter, u32>) -> Vec<Action> {
        let nonzero: Vec<(u8, u16)> = counts
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(c, n)| (*c as u8, (*n).min(u16::MAX as u32) as u16))
            .collect();
        if nonzero.is_empty() {
            return vec![];
        }
        let body = nonzero.iter().fold(vec![nonzero.len() as u8], |mut b, (c, n)| {
            b.push(*c);
            b.extend(n.to_le_bytes());
            b
        });
        self.write(KIND_COUNTS, now_ns, &body)
    }

    /// One record, if it fits this switch's share with room left for the
    /// full marker; otherwise the marker once, then nothing.
    fn write(&mut self, kind: u8, now_ns: u64, body: &[u8]) -> Vec<Action> {
        if self.full {
            return vec![];
        }
        let fits = self.used + PREFIX_BYTES + body.len() + PREFIX_BYTES <= self.share;
        let (kind, body) = if fits { (kind, body) } else { (KIND_FULL, &[][..]) };
        self.full = !fits;
        let mut bytes = vec![kind];
        bytes.extend(self.me.to_le_bytes());
        bytes.extend(((now_ns / 1_000_000) as u32).to_le_bytes());
        bytes.extend(body);
        self.used += bytes.len();
        vec![actions::log_write(bytes)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(switches: usize) -> wire::A4InfoW {
        wire::A4InfoW {
            switches: (11..11 + switches as u32).collect(),
            ..Default::default()
        }
    }

    fn written(actions: Vec<Action>) -> Vec<Vec<u8>> {
        actions
            .into_iter()
            .map(|a| match a {
                Action::LogWrite { bytes } => bytes,
                other => panic!("diary emitted {other:?}"),
            })
            .collect()
    }

    /// kind, switch 11, t = 2,500 ms.
    fn prefix(kind: u8) -> Vec<u8> {
        let mut b = vec![kind, 11, 0, 0, 0];
        b.extend(2_500u32.to_le_bytes());
        b
    }

    #[test]
    fn a_header_carries_version_and_build() {
        let mut diary = Diary::new(&info(4), 11);
        let mut want = prefix(0);
        want.extend([VERSION, 0xef, 0xbe, 0xad, 0xde]);
        assert_eq!(written(diary.header(2_500_000_000, 0xdead_beef)), vec![want]);
    }

    #[test]
    fn a_link_record_carries_port_state_cause_and_origin() {
        let mut diary = Diary::new(&info(4), 11);
        let mut want = prefix(1);
        want.extend([3, 0, 0, Cause::Status as u8, 14, 0, 0, 0]);
        assert_eq!(written(diary.link(2_500_000_000, 3, false, Cause::Status, 14)), vec![want]);
    }

    #[test]
    fn a_border_record_says_whether_borders_are_measured() {
        let mut diary = Diary::new(&info(4), 11);
        let mut want = prefix(2);
        want.push(0);
        assert_eq!(written(diary.border(2_500_000_000, false)), vec![want]);
    }

    #[test]
    fn a_counts_record_lists_nonzero_counters_saturated_to_u16() {
        let mut diary = Diary::new(&info(4), 11);
        let counts = BTreeMap::from([
            (Counter::HelloRefused, 3),
            (Counter::LsaRefused, 0),
            (Counter::StatusRejected, 70_000),
        ]);
        let mut want = prefix(3);
        want.extend([2, 0, 3, 0, 5, 0xff, 0xff]);
        assert_eq!(written(diary.counts(2_500_000_000, &counts)), vec![want]);
    }

    #[test]
    fn all_zero_counts_write_nothing() {
        let mut diary = Diary::new(&info(4), 11);
        let counts = BTreeMap::from([(Counter::HelloRefused, 0)]);
        assert!(diary.counts(0, &counts).is_empty());
    }

    #[test]
    fn each_injected_protocol_has_a_refusal_counter() {
        assert_eq!(Counter::refused(crate::router::PROTO_HELLO), Some(Counter::HelloRefused));
        assert_eq!(Counter::refused(crate::control::PROTO_LSA), Some(Counter::LsaRefused));
        assert_eq!(Counter::refused(crate::border::PROTO_PROBE), Some(Counter::ProbeRefused));
        assert_eq!(Counter::refused(crate::border::PROTO_STATUS), Some(Counter::StatusRefused));
        assert_eq!(Counter::refused(17), None);
    }

    #[test]
    fn each_switch_gets_an_equal_share_of_the_as_log() {
        assert_eq!(Diary::new(&info(4), 11).share(), 16 * 1024);
        assert_eq!(Diary::new(&info(10), 11).share(), 6_553);
    }

    #[test]
    fn a_spent_share_ends_with_one_full_marker_then_silence() {
        let mut diary = Diary::new(&info(4), 11);
        let mut writes = Vec::new();
        for i in 0..2_000u64 {
            writes.extend(written(diary.link(i * 1_000_000, 1, i % 2 == 0, Cause::Hello, 0)));
        }
        let total: usize = writes.iter().map(Vec::len).sum();
        assert!(total <= diary.share(), "wrote {total} of {}", diary.share());
        let last = writes.last().unwrap();
        assert_eq!((last[0], last.len()), (4, 9), "last write is the full marker");
        assert_eq!(writes.iter().filter(|w| w[0] == 4).count(), 1);
        assert!(diary.header(0, 0).is_empty(), "nothing after the marker");
    }
}
