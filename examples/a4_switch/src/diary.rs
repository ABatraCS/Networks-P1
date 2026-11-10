//! Diary: controller state the replay cannot show, written with `log_write`.
//! Design: a4-notes/log-design.md. The AS log is 64 KiB per world; each of
//! our switches gets an equal share, so the log works whether the website
//! keeps every switch's writes or only one logging switch's.
//!
//! The website stores each write as one line, `<t_ms> <switch> <bytes>\n`,
//! after replacing non-UTF-8 bytes with U+FFFD and escaping CR and LF as
//! `\r` and `\n`. So records carry no time or switch, every byte stays below
//! 0x80, every backslash is doubled, and numbers are varints of 6 data bits
//! (0x40 = more follows). The cap counts raw bytes, shared by the AS. A write holds
//! one or more records, by kind:
//!   0 header   version byte, build v, sample window ms v, 4 x packets per sample v
//!   1 link     port v, state byte (cause << 1 | up), origin switch v (0: local)
//!   2 border   known byte (0: no live internal helper, borders unmeasured)
//!   3 counts   n v, then n x (counter byte, value v), nonzero only
//!   4 full     scope byte (0: periodic records stopped, 1: everything)
//!   5 drops    n v, then n x (port v, dropped v, policy v, q v, q x count v)
//!   6 inject   lowest credit bytes v, n v, then n x (proto byte, bytes sent v);
//!              protos 0 hello, 1 LSA, 2 probe, 3 status
//!   7 routes   added v, removed v, default exit port + 1 v (0: none)
//!   8 escape probe: bytes 0x00..=0x7f (A4_PROBE builds only)
//!  11 fill     seq in decimal digits, '.' padding to 64 bytes (A4_PROBE only)
//!  12 selfcheck counters seen byte, first trace reply ms v (0: none),
//!              rejected replies v, inject refusals v; all cumulative
//!  16 delivery, 17 drop_causes: see sample_log.rs
//!  18 link_delay n v, then n x (port v, hellos v, sum us v, max us v);
//!              hellos and sum cumulative, max since the last snapshot
//!  19 border_rtt n v, then n x (switch v, port v, sent v, replied v,
//!              sum us v, max us v); same cumulative and max rules
//!  20 coverage n v, then n x (kind byte, records omitted v); cumulative
//! Kinds 9, 10, 13 and 92 are unused: tab, LF, CR and backslash.
//! Records 3, 5 and 6 are periodic and share one write per 5 s, after the
//! selfcheck and before the coverage when those have changed.
use crate::offered;
use std::collections::BTreeMap;
use switch_program_sdk::*;

pub const VERSION: u8 = 3;
/// Set by `A4_BUILD=<n> make program` to tie a log to a build; 0 if unset.
pub const BUILD: u32 = match option_env!("A4_BUILD") {
    Some(s) => match u32::from_str_radix(s, 10) {
        Ok(n) => n,
        Err(_) => panic!("A4_BUILD must be a u32"),
    },
    None => 0,
};
/// `A4_PROBE=1 make program`: the highest switch also writes the escape
/// probe and fills the log, for a website dry run only.
pub const PROBE: bool = option_env!("A4_PROBE").is_some();
/// The AS log size the game website states (not in rules.json).
pub const LOG_CAP_BYTES: usize = 64 * 1024;
/// Periodic records, aligned to the 5 s meter epochs.
pub const COUNTS_NS: u64 = 5_000_000_000;
/// Fill writes: enough to pass twice the stated cap.
pub const FILL_WRITES: u64 = 2048;
const FILL_BYTES: usize = 64;

const KIND_HEADER: u8 = 0;
const KIND_LINK: u8 = 1;
const KIND_BORDER: u8 = 2;
const KIND_COUNTS: u8 = 3;
const KIND_FULL: u8 = 4;
const KIND_DROPS: u8 = 5;
const KIND_INJECT: u8 = 6;
const KIND_ROUTES: u8 = 7;
const KIND_ESCAPE_PROBE: u8 = 8;
const KIND_FILL: u8 = 11;
const KIND_SELFCHECK: u8 = 12;
const KIND_COVERAGE: u8 = 20;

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

/// Our injected protocols' ids in inject records: hello, LSA, probe, status.
fn proto_id(proto: u8) -> Option<u8> {
    Counter::refused(proto).map(|c| c as u8)
}

/// Refusals at one port over a period; queues indexed like `set_queues`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortDrop {
    pub dropped: u32,
    pub policy: u32,
    pub queues: Vec<u32>,
}

pub type Drops = BTreeMap<u16, PortDrop>;

/// Adds one timer's per-port drop deltas; ports with none stay absent.
pub fn add_drops(acc: &mut Drops, deltas: &[PortDrops]) {
    for delta in deltas.iter().filter(|d| d.dropped > 0) {
        let port = acc.entry(delta.port).or_default();
        port.dropped = port.dropped.saturating_add(delta.dropped);
        port.policy = port.policy.saturating_add(delta.policy);
        if port.queues.len() < delta.queues.len() {
            port.queues.resize(delta.queues.len(), 0);
        }
        port.queues.iter_mut().zip(&delta.queues).for_each(|(q, d)| *q = q.saturating_add(*d));
    }
}

pub fn varint(b: &mut Vec<u8>, mut n: u64) {
    loop {
        let low = (n & 0x3f) as u8;
        n >>= 6;
        if n == 0 {
            b.push(low);
            return;
        }
        b.push(low | 0x40);
    }
}

/// The website writes a backslash raw, so a decoder could not tell a
/// stored `\r` from a backslash then `r`. Doubling makes `\\` the only
/// backslash on the page.
fn double_backslashes(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().flat_map(|&b| std::iter::repeat_n(b, if b == b'\\' { 2 } else { 1 })).collect()
}

/// Raw bytes the website's cap counts for one write: the bytes after
/// doubling. Its line prefix and its CR/LF escapes are not counted.
pub fn stored(bytes: &[u8]) -> usize {
    bytes.len() + bytes.iter().filter(|&&b| b == b'\\').count()
}

/// Raw bytes kept for the full marker at any time.
const MARKER_RESERVE: usize = 40;
/// Raw bytes kept, beside the marker, for one final coverage record.
const COVERAGE_RESERVE: usize = 48;

/// What the controller could observe about its own instruments; all
/// counts are cumulative since start-up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SelfCheck {
    pub counters_seen: bool,
    /// 0: no trace reply has arrived.
    pub first_trace_ms: u64,
    pub rejected_replies: u64,
    pub inject_refusals: u64,
}

/// The escape probe and fill writes; they bypass the share on purpose.
pub fn probes() -> Vec<Action> {
    let escape: Vec<u8> = std::iter::once(KIND_ESCAPE_PROBE).chain(0..0x80).collect();
    let fills = (0..FILL_WRITES).map(|seq| {
        let mut b = vec![KIND_FILL];
        b.extend(seq.to_string().bytes());
        b.resize(FILL_BYTES, b'.');
        b
    });
    std::iter::once(escape)
        .chain(fills)
        .map(|bytes| Action::LogWrite { bytes: double_backslashes(&bytes) })
        .collect()
}

pub struct Diary {
    me: u32,
    share: usize,
    used: usize,
    periodic_stopped: bool,
    full: bool,
    /// Records not written, by kind.
    omitted: BTreeMap<u8, u64>,
    coverage_written: Option<BTreeMap<u8, u64>>,
    selfcheck_written: Option<SelfCheck>,
    sampled_written: [Option<Vec<u8>>; 2],
}

impl Diary {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        let share = LOG_CAP_BYTES / info.switches.len().max(1);
        Self {
            me,
            share,
            used: 0,
            periodic_stopped: false,
            full: false,
            omitted: BTreeMap::new(),
            coverage_written: None,
            selfcheck_written: None,
            sampled_written: [None, None],
        }
    }

    #[cfg(test)]
    pub fn share(&self) -> usize {
        self.share
    }

    pub fn header(&mut self, build: u32, window_ms: u64, every: &[u64]) -> Vec<Action> {
        let mut b = vec![KIND_HEADER, VERSION];
        varint(&mut b, build as u64);
        varint(&mut b, window_ms);
        every.iter().for_each(|&n| varint(&mut b, n));
        self.write(vec![b], false)
    }

    pub fn link(&mut self, port: u16, up: bool, cause: Cause, origin: u32) -> Vec<Action> {
        let mut b = vec![KIND_LINK];
        varint(&mut b, port as u64);
        b.push((cause as u8) << 1 | up as u8);
        varint(&mut b, origin as u64);
        self.write(vec![b], false)
    }

    pub fn border(&mut self, known: bool) -> Vec<Action> {
        self.write(vec![vec![KIND_BORDER, known as u8]], false)
    }

    pub fn routes(&mut self, added: u32, removed: u32, default: Option<u16>) -> Vec<Action> {
        let mut b = vec![KIND_ROUTES];
        varint(&mut b, added as u64);
        varint(&mut b, removed as u64);
        varint(&mut b, default.map_or(0, |port| port as u64 + 1));
        self.write(vec![b], false)
    }

    /// One write: counts and drops if nonzero, the measurement records, then
    /// injection usage.
    pub fn period(
        &mut self,
        counts: &BTreeMap<Counter, u32>,
        drops: &Drops,
        measurements: Vec<Vec<u8>>,
        low_credit: u64,
        sent: &BTreeMap<u8, u64>,
    ) -> Vec<Action> {
        let mut records = Vec::new();
        let nonzero: Vec<_> = counts.iter().filter(|(_, n)| **n > 0).collect();
        if !nonzero.is_empty() {
            let mut b = vec![KIND_COUNTS];
            varint(&mut b, nonzero.len() as u64);
            for (counter, n) in nonzero {
                b.push(*counter as u8);
                varint(&mut b, *n as u64);
            }
            records.push(b);
        }
        if !drops.is_empty() {
            let mut b = vec![KIND_DROPS];
            varint(&mut b, drops.len() as u64);
            for (port, d) in drops {
                [*port as u64, d.dropped as u64, d.policy as u64, d.queues.len() as u64]
                    .into_iter()
                    .chain(d.queues.iter().map(|&q| q as u64))
                    .for_each(|n| varint(&mut b, n));
            }
            records.push(b);
        }
        records.extend(measurements);
        let mut b = vec![KIND_INJECT];
        varint(&mut b, low_credit);
        let ours: Vec<_> = sent.iter().filter_map(|(p, n)| proto_id(*p).map(|id| (id, *n))).collect();
        varint(&mut b, ours.len() as u64);
        for (id, n) in ours {
            b.push(id);
            varint(&mut b, n);
        }
        records.push(b);
        self.write(records, true)
    }

    /// The routes and border ports we are offered, from the lowest-numbered
    /// switch only, within a quarter of its share; entries cut are omissions.
    pub fn offered(&mut self, info: &wire::A4InfoW) -> Vec<Action> {
        if info.switches.iter().min() != Some(&self.me) {
            return vec![];
        }
        let [ports, routes] = offered::records(info, self.share / 4);
        [ports, routes]
            .into_iter()
            .flat_map(|(record, cut)| {
                if cut > 0 {
                    *self.omitted.entry(record[0]).or_default() += cut;
                }
                self.write(vec![record], false)
            })
            .collect()
    }

    /// Written when it differs from what was last written.
    pub fn selfcheck(&mut self, check: &SelfCheck) -> Vec<Action> {
        if self.selfcheck_written == Some(*check) {
            return vec![];
        }
        let mut b = vec![KIND_SELFCHECK, check.counters_seen as u8];
        [check.first_trace_ms, check.rejected_replies, check.inject_refusals]
            .into_iter()
            .for_each(|n| varint(&mut b, n));
        let out = self.write(vec![b], true);
        if !out.is_empty() {
            self.selfcheck_written = Some(*check);
        }
        out
    }

    /// Delivery then drop causes, each in its own write and only if it
    /// differs from what was last written.
    pub fn sampled(&mut self, samples: &crate::sample::Samples) -> Vec<Action> {
        let records = [crate::sample_log::delivery(samples), crate::sample_log::drop_causes(samples)];
        let mut out = Vec::new();
        for (written, record) in self.sampled_written.clone().iter().zip(records) {
            let Some(record) = record.filter(|r| written.as_ref() != Some(r)) else { continue };
            let slot = (record[0] - crate::sample_log::KIND_DELIVERY) as usize;
            let actions = self.write(vec![record.clone()], true);
            if !actions.is_empty() {
                self.sampled_written[slot] = Some(record);
            }
            out.extend(actions);
        }
        out
    }

    /// The omitted-record counts if they changed since last written. It may
    /// use the room that `write` keeps back for it, but not the marker's.
    pub fn coverage(&mut self) -> Vec<Action> {
        if self.full || self.periodic_stopped || self.coverage_written.as_ref() == Some(&self.omitted) {
            return vec![];
        }
        self.write_coverage()
    }

    fn write_coverage(&mut self) -> Vec<Action> {
        let mut b = vec![KIND_COVERAGE];
        varint(&mut b, self.omitted.len() as u64);
        for (kind, n) in &self.omitted {
            b.push(*kind);
            varint(&mut b, *n);
        }
        let cost = stored(&b);
        if self.used + cost + MARKER_RESERVE > self.share {
            return vec![];
        }
        self.used += cost;
        self.coverage_written = Some(self.omitted.clone());
        vec![Action::LogWrite { bytes: double_backslashes(&b) }]
    }

    fn omit(&mut self, records: &[Vec<u8>]) {
        for record in records {
            *self.omitted.entry(record[0]).or_default() += 1;
        }
    }

    /// Periodic writes stop at 3/4 of the share (marker scope 0) so events
    /// keep the rest; any write that would leave no room for the final
    /// coverage and marker (scope 1) ends the diary. Each marker is
    /// preceded by the coverage that says what was left out.
    fn write(&mut self, records: Vec<Vec<u8>>, periodic: bool) -> Vec<Action> {
        if self.full || (periodic && self.periodic_stopped) {
            self.omit(&records);
            return vec![];
        }
        let bytes = records.concat();
        let cost = stored(&bytes);
        if periodic && self.used + cost > self.share * 3 / 4 {
            self.periodic_stopped = true;
            self.omit(&records);
            return self.marker(0);
        }
        if self.used + cost + MARKER_RESERVE + COVERAGE_RESERVE > self.share {
            self.full = true;
            self.omit(&records);
            return self.marker(1);
        }
        self.used += cost;
        vec![Action::LogWrite { bytes: double_backslashes(&bytes) }]
    }

    fn marker(&mut self, scope: u8) -> Vec<Action> {
        let marker = vec![KIND_FULL, scope];
        self.used += stored(&marker);
        let mut out = self.write_coverage();
        out.push(Action::LogWrite { bytes: marker });
        out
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

    #[test]
    fn varints_carry_six_bits_per_byte_and_never_set_the_high_bit() {
        let enc = |n| {
            let mut b = vec![];
            varint(&mut b, n);
            b
        };
        assert_eq!(enc(0), vec![0]);
        assert_eq!(enc(63), vec![63]);
        assert_eq!(enc(64), vec![0x40, 1]);
        assert_eq!(enc(11_101_421), vec![0x6d, 0x53, 0x56, 0x2a]);
        assert!(enc(u64::MAX).iter().all(|b| *b < 0x80));
    }

    #[test]
    fn a_header_carries_version_and_build_without_time_or_switch() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(
            written(diary.header(11_101_421, 1000, &[8, 8, 8, 8])),
            vec![vec![0, VERSION, 0x6d, 0x53, 0x56, 0x2a, 0x68, 15, 8, 8, 8, 8]]
        );
    }

    #[test]
    fn a_link_record_packs_cause_and_state_into_one_byte() {
        let mut diary = Diary::new(&info(4), 11);
        let down = (Cause::Status as u8) << 1;
        assert_eq!(written(diary.link(3, false, Cause::Status, 14)), vec![vec![1, 3, down, 14]]);
        let up = (Cause::Hello as u8) << 1 | 1;
        assert_eq!(written(diary.link(100, true, Cause::Hello, 0)), vec![vec![1, 0x64, 1, up, 0]]);
    }

    #[test]
    fn a_border_record_says_whether_borders_are_measured() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(written(diary.border(false)), vec![vec![2, 0]]);
    }

    #[test]
    fn a_routes_record_counts_changes_and_names_the_default_exit() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(written(diary.routes(2, 1, Some(3))), vec![vec![7, 2, 1, 4]]);
        assert_eq!(written(diary.routes(0, 1, None)), vec![vec![7, 0, 1, 0]]);
    }

    #[test]
    fn one_period_write_batches_nonzero_counts_drops_and_injection_usage() {
        let mut diary = Diary::new(&info(4), 11);
        let counts = BTreeMap::from([(Counter::HelloRefused, 3), (Counter::LsaRefused, 0), (Counter::StatusRejected, 70)]);
        let drops = Drops::from([(2, PortDrop { dropped: 5, policy: 1, queues: vec![0, 0, 0, 4, 1] })]);
        let sent = BTreeMap::from([(crate::router::PROTO_HELLO, 900), (crate::border::PROTO_PROBE, 40), (17, 5)]);
        let mut want = vec![3, 2, 0, 3, 5, 0x46, 1];
        want.extend([5, 1, 2, 5, 1, 5, 0, 0, 0, 4, 1]);
        want.extend([6, 0x60, 0x3e, 2, 0, 0x44, 0x0e, 2, 0x28]);
        assert_eq!(written(diary.period(&counts, &drops, vec![], 4_000, &sent)), vec![want]);
    }

    #[test]
    fn a_quiet_period_still_writes_injection_usage() {
        let mut diary = Diary::new(&info(4), 11);
        let w = written(diary.period(&BTreeMap::new(), &Drops::new(), vec![], 8_000, &BTreeMap::new()));
        assert_eq!(w, vec![vec![6, 0x40, 0x7d, 1, 0]]);
    }

    #[test]
    fn drops_accumulate_across_timers_and_skip_ports_without_any() {
        let mut acc = Drops::new();
        let delta = |port, dropped, policy, queues: Vec<u32>| PortDrops { port, dropped, policy, queues };
        add_drops(&mut acc, &[delta(1, 0, 0, vec![0; 5]), delta(2, 2, 1, vec![0, 0, 0, 2, 0])]);
        add_drops(&mut acc, &[delta(2, 3, 0, vec![0, 0, 0, 1, 2])]);
        assert_eq!(acc, Drops::from([(2, PortDrop { dropped: 5, policy: 1, queues: vec![0, 0, 0, 3, 2] })]));
    }

    #[test]
    fn the_cap_counts_raw_bytes_so_only_backslash_doubling_costs_extra() {
        assert_eq!(stored(&[1, 13, 10, 2]), 4, "the website's CR and LF escapes are free");
        assert_eq!(stored(&[1, b'\\', 2, b'\\']), 6);
    }

    #[test]
    fn a_backslash_in_a_varint_is_doubled_in_the_write() {
        let mut diary = Diary::new(&info(4), 11);
        // Port 92 encodes as [0x5c, 1].
        assert_eq!(written(diary.link(92, true, Cause::Hello, 0)), vec![vec![1, 0x5c, 0x5c, 1, 1, 0]]);
        assert_eq!(diary.used, 6);
    }

    #[test]
    fn a_selfcheck_record_carries_what_the_switch_could_observe_and_repeats_only_on_change() {
        let mut diary = Diary::new(&info(4), 11);
        let seen = SelfCheck { counters_seen: true, first_trace_ms: 5_001, rejected_replies: 2, inject_refusals: 70 };
        assert_eq!(written(diary.selfcheck(&seen)), vec![vec![12, 1, 0x49, 0x4e, 1, 2, 0x46, 1]]);
        assert!(diary.selfcheck(&seen).is_empty(), "unchanged");
        assert_eq!(written(diary.selfcheck(&SelfCheck { inject_refusals: 71, ..seen })).len(), 1);
    }

    #[test]
    fn coverage_lists_omitted_record_kinds_once_and_again_only_when_they_change() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(written(diary.coverage()), vec![vec![20, 0]]);
        assert!(diary.coverage().is_empty(), "unchanged");
    }

    #[test]
    fn stopping_periodic_records_writes_final_coverage_naming_what_was_omitted() {
        let mut diary = Diary::new(&info(4), 11);
        let sent = BTreeMap::from([(crate::router::PROTO_HELLO, 900)]);
        let mut writes = Vec::new();
        for _ in 0..2_000u64 {
            writes.extend(written(diary.period(&BTreeMap::new(), &Drops::new(), vec![], 4_000, &sent)));
        }
        let stop = writes.iter().position(|w| w == &vec![KIND_FULL, 0]).expect("stop marker");
        assert_eq!(writes[stop - 1], vec![20, 1, KIND_INJECT, 1], "the refused inject record");
        assert!(diary.coverage().is_empty(), "the final coverage was written at the stop");
        assert_eq!(diary.omitted[&KIND_INJECT], 2_000 - (stop as u64 - 1), "later periods are counted too");
    }

    #[test]
    fn a_spent_share_writes_final_coverage_before_the_full_marker() {
        let mut diary = Diary::new(&info(4), 11);
        let mut writes = Vec::new();
        for i in 0..6_000u64 {
            writes.extend(written(diary.link(1, i % 2 == 0, Cause::Hello, 0)));
        }
        let n = writes.len();
        assert_eq!(writes[n - 2], vec![20, 1, KIND_LINK, 1], "the link record that did not fit");
        assert_eq!(writes[n - 1], vec![KIND_FULL, 1]);
        assert!(diary.used <= diary.share);
    }

    #[test]
    fn offered_routes_beyond_a_quarter_of_the_share_are_cut_and_counted_in_coverage() {
        let mut crowded = info(4);
        crowded.routes = (0..2000)
            .map(|i| wire::A4RouteW { addr: i << 8, len: 24, switch: 11, port: 3, rel: 2, as_path: vec![7, 8], med: 0 })
            .collect();
        let mut diary = Diary::new(&crowded, 11);
        let writes = written(diary.offered(&crowded));
        let routes = writes.iter().find(|w| w[0] == 14).expect("routes record");
        let total: usize = writes.iter().map(Vec::len).sum();
        assert!(total <= diary.share() / 4, "{total} bytes");
        let kept = routes[1] as u64 & 0x3f | (routes[2] as u64 & 0x3f) << 6;
        assert!(kept > 100 && kept < 2000, "kept {kept}");
        let coverage = written(diary.coverage());
        assert_eq!(coverage.len(), 1);
        let mut expected = vec![KIND_COVERAGE, 1, 14];
        varint(&mut expected, 2000 - kept);
        assert_eq!(coverage[0], expected);
    }

    #[test]
    fn another_switch_than_the_lowest_offers_nothing() {
        let mut diary = Diary::new(&info(4), 12);
        assert!(diary.offered(&info(4)).is_empty());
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
    fn periodic_writes_stop_at_three_quarters_leaving_room_for_events() {
        let mut diary = Diary::new(&info(4), 11);
        let sent = BTreeMap::from([(crate::router::PROTO_HELLO, 900)]);
        let mut writes = Vec::new();
        for _ in 0..2_000u64 {
            writes.extend(written(diary.period(&BTreeMap::new(), &Drops::new(), vec![], 4_000, &sent)));
        }
        assert_eq!(writes.last().unwrap(), &vec![KIND_FULL, 0], "periodic stop marker");
        assert_eq!(writes.iter().filter(|w| w[0] == KIND_FULL).count(), 1);
        assert!(diary.used <= diary.share * 3 / 4 + 16);
        assert!(!written(diary.link(1, false, Cause::Hello, 0)).is_empty(), "events still fit");
    }

    #[test]
    fn a_spent_share_ends_with_one_full_marker_then_silence() {
        let mut diary = Diary::new(&info(4), 11);
        let mut writes = Vec::new();
        for i in 0..6_000u64 {
            writes.extend(written(diary.link(1, i % 2 == 0, Cause::Hello, 0)));
        }
        assert!(diary.used <= diary.share, "stored {} of {}", diary.used, diary.share);
        assert_eq!(writes.last().unwrap(), &vec![KIND_FULL, 1]);
        assert_eq!(writes.iter().filter(|w| w[0] == KIND_FULL).count(), 1);
        assert!(diary.header(0, 1000, &[8, 8, 8, 8]).is_empty(), "nothing after the marker");
    }

    #[test]
    fn the_probes_are_every_seven_bit_byte_then_numbered_64_byte_fills() {
        let w = written(probes());
        assert_eq!(w.len() as u64, 1 + FILL_WRITES);
        let doubled = (0..0x80u8).flat_map(|b| if b == b'\\' { vec![b, b] } else { vec![b] });
        assert_eq!(w[0], [vec![KIND_ESCAPE_PROBE], doubled.collect()].concat());
        // Kind 11 (0x0b) and decimal digits passed the website unchanged.
        assert_eq!(w[1][..3], *b"\x0b0.");
        assert_eq!(w[2048][..6], *b"\x0b2047.");
        assert!(w[1..].iter().all(|f| f.len() == FILL_BYTES && f.ends_with(b"...")));
    }
}
