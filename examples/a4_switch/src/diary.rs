//! Diary: controller state the replay cannot show, written with `log_write`.
//! Design: a4-notes/log-design.md. The AS log is 64 KiB per world; the
//! selected-route snapshot reserves space first; the remainder is split
//! equally among switches for telemetry and events.
//!
//! The website stores each write as one line, `<t_ms> <switch> <payload>\n`,
//! escaping every byte like Python repr (printable ASCII as is, `\\`, `\t`,
//! `\n`, `\r`, else `\xNN`), and all 256 byte values survive (measured). So
//! records carry no time or switch, and numbers are varints of 7 data bits
//! (0x80 = more follows, format 5). The 64 KiB cap counts our raw bytes (measured 2026-11-10), which
//! `stored` charges. A write holds one or more records, by kind:
//!   0 header   version byte, build v, sample window ms v, 4 x packets per sample v
//!   1 link     port v, state byte (cause << 1 | up), origin switch v (0: local)
//!   2 border   known byte (0: no live internal helper, borders unmeasured)
//!   3 counts   n v, then n x (counter byte, value v), nonzero only
//!   4 full     scope byte (0: periodic records stopped, 1: everything)
//!   5 drops    n v, then n x (port v, dropped v, policy v, q v, q x count v)
//!   6 inject   n v, then n x (proto byte, refused v), nonzero only, per period;
//!              protos 0 hello, 1 LSA, 2 probe, 3 status
//!   7 routes   added v, removed v, default exit port + 1 v (0: none)
//!   8 escape probe: bytes 0x00..=0xff (A4_PROBE builds only)
//!  11 fill     seq in decimal digits, '.' padding to 64 bytes (A4_PROBE only)
//!  12 selfcheck counters seen byte, first trace reply ms v (0: none),
//!              rejected replies v, inject refusals v; all cumulative; then
//!              program memory in 64 KiB wasm pages v (format 6)
//!  16 delivery, 17 drop_causes: see sample_log.rs
//!  18 link_delay n v, then n x (port v, hellos v, sum us v, max us v);
//!              hellos and sum cumulative, max since the last snapshot
//!  19 border_rtt n v, then n x (switch v, port v, sent v, replied v,
//!              sum us v, max us v); same cumulative and max rules
//!  20 coverage n v, then n x (kind byte, omitted v); cumulative
//!              kinds 14/15 count entries, other kinds count records
//!  21 tier1_drop DSCP mask v (bit d: DSCP d is dropped at a Tier-1 exit,
//!              tier1.rs); written once, after the header
//!  22 route_snapshot total routes v, written routes v, total ports v, written ports v
//! Kinds 9, 10, 13 and 92 are unused: tab, LF, CR and backslash.
//! Records 3, 5 and 6 are periodic and share one write per period (`next_period_after`), after
//! the selfcheck and before the coverage when those have changed. Records
//! 16 to 19 hold only the keys whose cumulative values changed (snapshot.rs).
use crate::offered;
use crate::snapshot::{Entry, Pending, Snapshots};
use std::collections::BTreeMap;
use switch_program_sdk::*;

pub const VERSION: u8 = 7;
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
/// Period of the periodic records.
pub const PERIOD_NS: u64 = 500_000_000;

/// When the periodic records are next due, after those due at or before `now_ns`.
pub fn next_period_after(now_ns: u64) -> u64 {
    (now_ns / PERIOD_NS + 1) * PERIOD_NS
}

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
const KIND_TIER1_DROP: u8 = 21;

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
        let low = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            b.push(low);
            return;
        }
        b.push(low | 0x80);
    }
}

/// What `stored` charges against the share: the website's cap counts our
/// raw payload bytes, one each, never the escaped text or the line prefix.
pub fn stored(bytes: &[u8]) -> usize {
    bytes.len()
}

/// Bytes kept for the full marker (2 per marker, both scopes) at any time.
const MARKER_RESERVE: usize = 4;
/// Bytes kept, beside the marker, for one final coverage record: room for
/// 14 kinds of up to 3 bytes each.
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
    /// The program's wasm memory now, in 64 KiB pages; it only grows, so
    /// the last record is the round's peak. 0 off wasm.
    pub memory_pages: u64,
}

/// The escape probe and fill writes; they bypass the share on purpose.
pub fn probes() -> Vec<Action> {
    let escape: Vec<u8> = std::iter::once(KIND_ESCAPE_PROBE).chain(0..=0xff).collect();
    let fills = (0..FILL_WRITES).map(|seq| {
        let mut b = vec![KIND_FILL];
        b.extend(seq.to_string().bytes());
        b.resize(FILL_BYTES, b'.');
        b
    });
    std::iter::once(escape)
        .chain(fills)
        .map(|bytes| Action::LogWrite { bytes })
        .collect()
}

pub struct Diary {
    share: usize,
    used: usize,
    periodic_limit: usize,
    route_snapshot: Option<offered::Snapshot>,
    periodic_stopped: bool,
    full: bool,
    /// Records not written, by kind; kinds 14/15 count omitted list entries.
    omitted: BTreeMap<u8, u64>,
    coverage_written: Option<BTreeMap<u8, u64>>,
    selfcheck_written: Option<SelfCheck>,
    snapshots: Snapshots,
}

impl Diary {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        let switches = info.switches.len().max(1);
        // Preserve basic diagnostics (headers, events, final coverage) on every
        // switch. Route growth consumes the rest before periodic telemetry.
        let telemetry_floor = 1024.min(LOG_CAP_BYTES / (switches + 1));
        let snapshot = offered::snapshot(info, LOG_CAP_BYTES - switches * telemetry_floor);
        let telemetry = (LOG_CAP_BYTES - snapshot.size()) / switches;
        let writer = info.switches.iter().min() == Some(&me);
        let reserved = if writer { snapshot.size() } else { 0 };
        let share = telemetry + reserved;
        Self {
            share,
            used: 0,
            periodic_limit: reserved + telemetry * 3 / 4,
            route_snapshot: writer.then_some(snapshot),
            periodic_stopped: false,
            full: false,
            omitted: BTreeMap::new(),
            coverage_written: None,
            selfcheck_written: None,
            snapshots: Snapshots::default(),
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

    pub fn tier1_drop(&mut self, mask: u64) -> Vec<Action> {
        let mut b = vec![KIND_TIER1_DROP];
        varint(&mut b, mask);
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

    /// One write: counts and drops if nonzero, the changed measurement
    /// entries (kind, entries), then refusals per injected protocol if any.
    /// A quiet period writes nothing.
    pub fn period(&mut self, counts: &BTreeMap<Counter, u32>, drops: &Drops, measurements: Vec<(u8, Vec<Entry>)>) -> Vec<Action> {
        let mut records = Vec::new();
        let nonzero: Vec<_> = counts.iter().filter(|(_, n)| **n > 0).collect();
        if !nonzero.is_empty() {
            let mut b = vec![KIND_COUNTS];
            varint(&mut b, nonzero.len() as u64);
            for &(counter, n) in &nonzero {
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
        let (snapshots, pending): (Vec<_>, Vec<_>) =
            measurements.into_iter().filter_map(|(kind, entries)| self.snapshots.record(kind, entries)).unzip();
        records.extend(snapshots);
        let refused: Vec<_> = nonzero.iter().filter(|(c, _)| **c as u8 <= Counter::StatusRefused as u8).copied().collect();
        if !refused.is_empty() {
            let mut b = vec![KIND_INJECT];
            varint(&mut b, refused.len() as u64);
            for (counter, n) in refused {
                b.push(*counter as u8);
                varint(&mut b, *n as u64);
            }
            records.push(b);
        }
        if records.is_empty() {
            return vec![];
        }
        self.write_snapshots(records, pending)
    }

    /// Write the reserved selected-route snapshot before any periodic records.
    /// Coverage is immediate, so a later timer is not needed to expose cuts.
    pub fn offered(&mut self, _info: &wire::A4InfoW) -> Vec<Action> {
        let Some(snapshot) = self.route_snapshot.take() else { return vec![] };
        for (kind, cut) in [(offered::KIND_ROUTES_OFFERED, snapshot.cut_routes),
                            (offered::KIND_PORTS, snapshot.cut_ports)] {
            if cut > 0 {
                self.omitted.insert(kind, cut);
            }
        }
        let mut out = Vec::new();
        for record in snapshot.records {
            out.extend(self.write(vec![record], false));
        }
        out.extend(self.coverage());
        out
    }

    /// Written when it differs from what was last written.
    pub fn selfcheck(&mut self, check: &SelfCheck) -> Vec<Action> {
        if self.selfcheck_written == Some(*check) {
            return vec![];
        }
        let mut b = vec![KIND_SELFCHECK, check.counters_seen as u8];
        [check.first_trace_ms, check.rejected_replies, check.inject_refusals, check.memory_pages]
            .into_iter()
            .for_each(|n| varint(&mut b, n));
        let out = self.write(vec![b], true);
        if !out.is_empty() {
            self.selfcheck_written = Some(*check);
        }
        out
    }

    /// Delivery then drop causes, each in its own write and only the
    /// entries that changed.
    pub fn sampled(&mut self, samples: &crate::sample::Samples) -> Vec<Action> {
        let series = [
            (crate::sample_log::KIND_DELIVERY, crate::sample_log::delivery(samples)),
            (crate::sample_log::KIND_DROP_CAUSES, crate::sample_log::drop_causes(samples)),
        ];
        let chosen: Vec<_> =
            series.into_iter().filter_map(|(kind, entries)| self.snapshots.record(kind, entries)).collect();
        chosen.into_iter().flat_map(|(record, pending)| self.write_snapshots(vec![record], vec![pending])).collect()
    }

    /// A periodic write whose snapshots count as written only if it is.
    fn write_snapshots(&mut self, records: Vec<Vec<u8>>, pending: Vec<Pending>) -> Vec<Action> {
        let (out, written) = self.write_checked(records, true);
        if written {
            pending.into_iter().for_each(|p| self.snapshots.commit(p));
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
        vec![Action::LogWrite { bytes: b }]
    }

    fn omit(&mut self, records: &[Vec<u8>]) {
        for record in records {
            *self.omitted.entry(record[0]).or_default() += 1;
        }
    }

    /// Periodic writes stop at 3/4 of the telemetry share (scope 0) so events
    /// keep the rest; any write that would leave no room for the final
    /// coverage and marker (scope 1) ends the diary. Each marker is
    /// preceded by the coverage that says what was left out.
    fn write(&mut self, records: Vec<Vec<u8>>, periodic: bool) -> Vec<Action> {
        self.write_checked(records, periodic).0
    }

    /// `write`, and whether the records themselves were written.
    fn write_checked(&mut self, records: Vec<Vec<u8>>, periodic: bool) -> (Vec<Action>, bool) {
        if self.full || (periodic && self.periodic_stopped) {
            self.omit(&records);
            return (vec![], false);
        }
        let bytes = records.concat();
        let cost = stored(&bytes);
        if periodic && self.used + cost > self.periodic_limit {
            self.periodic_stopped = true;
            self.omit(&records);
            return (self.marker(0), false);
        }
        if self.used + cost + MARKER_RESERVE + COVERAGE_RESERVE > self.share {
            self.full = true;
            self.omit(&records);
            return (self.marker(1), false);
        }
        self.used += cost;
        (vec![Action::LogWrite { bytes }], true)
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
    fn varints_carry_seven_bits_per_byte_and_set_the_high_bit_while_more_follows() {
        let enc = |n| {
            let mut b = vec![];
            varint(&mut b, n);
            b
        };
        assert_eq!(enc(0), vec![0]);
        assert_eq!(enc(127), vec![127]);
        assert_eq!(enc(128), vec![0x80, 1]);
        assert_eq!(enc(11_101_421), vec![0xed, 0xc9, 0xa5, 0x05]);
        assert_eq!(enc(u64::MAX).len(), 10);
        assert_eq!(*enc(u64::MAX).last().unwrap(), 1);
    }

    #[test]
    fn a_header_carries_version_and_build_without_time_or_switch() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(
            written(diary.header(11_101_421, 1000, &[8, 8, 8, 8])),
            vec![vec![0, VERSION, 0xed, 0xc9, 0xa5, 5, 0xe8, 7, 8, 8, 8, 8]]
        );
    }

    #[test]
    fn a_link_record_packs_cause_and_state_into_one_byte() {
        let mut diary = Diary::new(&info(4), 11);
        let down = (Cause::Status as u8) << 1;
        assert_eq!(written(diary.link(3, false, Cause::Status, 14)), vec![vec![1, 3, down, 14]]);
        let up = (Cause::Hello as u8) << 1 | 1;
        assert_eq!(written(diary.link(100, true, Cause::Hello, 0)), vec![vec![1, 0x64, up, 0]]);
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
    fn one_period_write_batches_nonzero_counts_drops_and_refusals_per_protocol() {
        let mut diary = Diary::new(&info(4), 11);
        let counts = BTreeMap::from([(Counter::HelloRefused, 3), (Counter::LsaRefused, 0), (Counter::StatusRejected, 70)]);
        let drops = Drops::from([(2, PortDrop { dropped: 5, policy: 1, queues: vec![0, 0, 0, 4, 1] })]);
        let mut want = vec![3, 2, 0, 3, 5, 70];
        want.extend([5, 1, 2, 5, 1, 5, 0, 0, 0, 4, 1]);
        want.extend([6, 1, 0, 3]);
        assert_eq!(written(diary.period(&counts, &drops, vec![])), vec![want]);
    }

    fn delivery_samples(packets: &[(u16, u64)]) -> crate::sample::Samples {
        let mut samples = crate::sample::Samples::default();
        for &(port, count) in packets {
            let delivery = crate::sample::Delivery { samples: count, on_time: count, late: 0, dropped: 0, bins: [0; 4] };
            samples.delivery.insert((0, crate::sample::DIR_IN, port, 31), delivery);
        }
        samples
    }

    #[test]
    fn sampled_writes_only_the_keys_that_changed_and_nothing_when_none_did() {
        let mut diary = Diary::new(&info(4), 11);
        let both = written(diary.sampled(&delivery_samples(&[(1, 5), (2, 7)])));
        assert_eq!(both, vec![vec![16, 2, 0, 1, 1, 31, 5, 5, 0, 0, 0, 0, 0, 0, 0, 1, 2, 31, 7, 7, 0, 0, 0, 0, 0, 0]]);
        let one = written(diary.sampled(&delivery_samples(&[(1, 5), (2, 9)])));
        assert_eq!(one, vec![vec![16, 1, 0, 1, 2, 31, 9, 9, 0, 0, 0, 0, 0, 0]]);
        assert!(written(diary.sampled(&delivery_samples(&[(1, 5), (2, 9)]))).is_empty());
    }

    #[test]
    fn a_snapshot_the_share_refused_is_still_changed_at_the_next_period() {
        let mut diary = Diary::new(&info(4), 11);
        diary.used = diary.share; // nothing fits any more
        assert!(!diary.sampled(&delivery_samples(&[(1, 5)])).is_empty(), "the stop marker");
        assert!(diary.snapshots.record(crate::sample_log::KIND_DELIVERY, crate::sample_log::delivery(&delivery_samples(&[(1, 5)]))).is_some());
    }

    #[test]
    fn a_quiet_period_writes_nothing() {
        let mut diary = Diary::new(&info(4), 11);
        assert!(written(diary.period(&BTreeMap::new(), &Drops::new(), vec![])).is_empty());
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
    fn stored_charges_one_raw_byte_per_payload_byte_however_the_website_writes_it() {
        assert_eq!(stored(b"aZ ~"), 4);
        assert_eq!(stored(b"\\\t\n\r"), 4, "escapes cost the cap nothing extra");
        assert_eq!(stored(&[0, 1, 0x1f, 0x7f, 0x80, 0xff]), 6);
    }

    #[test]
    fn a_backslash_in_a_varint_is_written_untouched_and_charged_one_byte() {
        let mut diary = Diary::new(&info(4), 11);
        assert_eq!(written(diary.link(92, true, Cause::Hello, 0)), vec![vec![1, 0x5c, 1, 0]]);
        assert_eq!(diary.used, 4);
    }

    #[test]
    fn a_selfcheck_record_carries_what_the_switch_could_observe_and_repeats_only_on_change() {
        let mut diary = Diary::new(&info(4), 11);
        let seen = SelfCheck { counters_seen: true, first_trace_ms: 5_001, rejected_replies: 2, inject_refusals: 70, memory_pages: 17 };
        assert_eq!(written(diary.selfcheck(&seen)), vec![vec![12, 1, 0x89, 0x27, 2, 70, 17]]);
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
        let counts = BTreeMap::from([(Counter::HelloRefused, 3)]);
        let mut writes = Vec::new();
        for _ in 0..2_000u64 {
            writes.extend(written(diary.period(&counts, &Drops::new(), vec![])));
        }
        let stop = writes.iter().position(|w| w == &vec![KIND_FULL, 0]).expect("stop marker");
        assert_eq!(writes[stop - 1], vec![20, 2, KIND_COUNTS, 1, KIND_INJECT, 1], "both records of the cut period write");
        assert!(diary.coverage().is_empty(), "the final coverage was written at the stop");
        assert_eq!(diary.omitted[&KIND_COUNTS], 2_000 - (stop as u64 - 1), "later periods are counted too");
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

    fn crowded_info(routes: u32) -> wire::A4InfoW {
        let mut info = info(7);
        info.routes = (0..routes).map(|i| wire::A4RouteW {
            addr: i << 8, len: 24, switch: 11, port: 3, rel: 2, as_path: vec![7, 8], med: 1,
        }).collect();
        info
    }

    #[test]
    fn routes_take_space_from_telemetry_and_fit_beyond_the_old_quarter_share() {
        let info = crowded_info(2000);
        let mut diary = Diary::new(&info, 11);
        let snapshot_size = diary.route_snapshot.as_ref().unwrap().size();
        assert!(snapshot_size > LOG_CAP_BYTES / 7 / 4);
        let telemetry = Diary::new(&info, 12).share;
        assert!(telemetry < LOG_CAP_BYTES / 7);
        assert_eq!(diary.share, telemetry + snapshot_size);
        assert!(diary.header(BUILD, 250, &[1; 4]).len() == 1);
        diary.tier1_drop(11);
        let writes = written(diary.offered(&info));
        let mut status = vec![22];
        for n in [2000, 2000, 0, 0] { varint(&mut status, n); }
        assert!(writes.contains(&status));
        assert!(diary.omitted.is_empty());
        assert!(diary.offered(&info).is_empty(), "snapshot is written once");
    }

    #[test]
    fn local_buffer_upgrades_do_not_change_the_shared_route_reservation() {
        for count in [0, 2000, 20_000] {
            let mut info = crowded_info(count);
            let baseline = Diary::new(&info, 12).share;
            for queue_bytes in [0, 12_500, 125_000, u64::MAX] {
                info.queue_bytes = queue_bytes;
                assert_eq!(Diary::new(&info, 12).share, baseline);
            }
        }
    }

    #[test]
    fn oversized_routes_report_exact_cuts_at_startup_and_all_switches_stay_in_as_cap() {
        let info = crowded_info(20_000);
        let mut total = 0;
        let mut shares = 0;
        for &me in &info.switches {
            let mut diary = Diary::new(&info, me);
            shares += diary.share;
            diary.header(BUILD, 250, &[1; 4]);
            diary.tier1_drop(11);
            let writes = written(diary.offered(&info));
            if me == 11 {
                let cut = diary.omitted[&14];
                assert!(cut > 0 && cut < 20_000);
                let mut status = vec![22];
                for n in [20_000, 20_000 - cut, 0, 0] { varint(&mut status, n); }
                assert!(writes.contains(&status));
                let mut coverage = vec![20, 1, 14];
                varint(&mut coverage, cut);
                assert!(writes.contains(&coverage), "cuts visible immediately");
            } else {
                assert!(writes.is_empty());
            }
            for _ in 0..20_000 {
                diary.period(&BTreeMap::from([(Counter::HelloRefused, 3)]), &Drops::new(), vec![]);
            }
            assert!(diary.periodic_stopped);
            assert!(!diary.link(1, false, Cause::Hello, 0).is_empty());
            for _ in 0..20_000 { diary.link(1, true, Cause::Hello, 0); }
            assert!(diary.used <= diary.share);
            total += diary.used;
        }
        assert!(shares <= LOG_CAP_BYTES);
        assert!(total <= LOG_CAP_BYTES);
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
    fn telemetry_shares_are_equal_after_the_snapshot_reservation() {
        for count in [4, 10] {
            let info = info(count);
            let first = Diary::new(&info, 11);
            let rest = Diary::new(&info, 12);
            assert_eq!(first.share - first.route_snapshot.as_ref().unwrap().size(), rest.share);
            assert!(first.share + (count - 1) * rest.share <= LOG_CAP_BYTES);
        }
    }

    #[test]
    fn periodic_writes_stop_at_three_quarters_leaving_room_for_events() {
        let mut diary = Diary::new(&info(4), 11);
        let counts = BTreeMap::from([(Counter::HelloRefused, 3)]);
        let mut writes = Vec::new();
        for _ in 0..2_000u64 {
            writes.extend(written(diary.period(&counts, &Drops::new(), vec![])));
        }
        assert_eq!(writes.last().unwrap(), &vec![KIND_FULL, 0], "periodic stop marker");
        assert_eq!(writes.iter().filter(|w| w[0] == KIND_FULL).count(), 1);
        let final_records = stored(&[20, 2, KIND_COUNTS, 1, KIND_INJECT, 1]) + stored(&[KIND_FULL, 0]);
        assert!(diary.used <= diary.periodic_limit + final_records);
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
    fn periods_fall_every_500_ms_and_a_late_timer_waits_for_the_next() {
        assert_eq!(next_period_after(0), 500_000_000);
        assert_eq!(next_period_after(500_000_000), 1_000_000_000);
        assert_eq!(next_period_after(530_000_000), 1_000_000_000);
    }

    #[test]
    fn the_probes_are_every_byte_then_numbered_64_byte_fills() {
        let w = written(probes());
        assert_eq!(w.len() as u64, 1 + FILL_WRITES);
        assert_eq!(w[0], [vec![KIND_ESCAPE_PROBE], (0..=0xff).collect()].concat());
        // Kind 11 (0x0b) and decimal digits passed the website unchanged.
        assert_eq!(w[1][..3], *b"\x0b0.");
        assert_eq!(w[2048][..6], *b"\x0b2047.");
        assert!(w[1..].iter().all(|f| f.len() == FILL_BYTES && f.ends_with(b"...")));
    }
}
