//! Latest received values, frozen at 38.5 s. Arrival never replaces a newer cutoff.
use crate::{
    Record,
    run3::{Report, Rows},
};
use std::collections::{BTreeMap, VecDeque};
pub const FREEZE_TICK: u16 = 385;
pub const RESERVE: usize = 16 * 1024;
pub const PREPARE_LIMIT: usize = 128;
#[derive(Default)]
pub struct Cache {
    latest: BTreeMap<(u8, u8, u32), Report>,
    resets: BTreeMap<(u8, u8, u32), u16>,
    pub frozen: bool,
    pub pending: VecDeque<Record>,
    /// Identity rows, not encoded records: each destination/port/reset is one;
    /// each status, manifest and timing report is one regardless of its width.
    pub written: u64,
    pub total: u64,
    pub freeze_tick: u16,
    pub ended: bool,
}
fn values(r: &Rows) -> Vec<u64> {
    match r {
        Rows::Destinations(v) => v.iter().flat_map(|(_, a, b)| [*a, *b]).collect(),
        Rows::Basic(v) | Rows::ArrivalInterfaces(v) => v.iter().flat_map(|(_, v)| *v).collect(),
        Rows::Acks(v) => v.iter().flat_map(|(_, v)| *v).collect(),
        _ => vec![],
    }
}
impl Cache {
    pub fn accept(&mut self, r: &Report) -> bool {
        if self.frozen {
            // Avoid allocating per-identity rows for snapshots we can no longer
            // retain. Timing bounds still pass through for post-freeze histories.
            return matches!(
                r.rows,
                Rows::Destinations(_)
                    | Rows::ArrivalInterfaces(_)
                    | Rows::Acks(_)
                    | Rows::Status(_)
                    | Rows::Manifest(_)
            );
        }
        let mut rows = vec![];
        let summary_only = match &r.rows {
            Rows::Destinations(v) => {
                for &(ip, a, b) in v {
                    rows.push((1, ip, Rows::Destinations(vec![(ip, a, b)])));
                }
                true
            }
            Rows::Basic(v) => {
                for &(p, v) in v {
                    rows.push((2, p as u32, Rows::Basic(vec![(p, v)])));
                }
                false
            }
            Rows::ArrivalInterfaces(v) => {
                for &(p, v) in v {
                    rows.push((13, p as u32, Rows::ArrivalInterfaces(vec![(p, v)])));
                }
                true
            }
            Rows::Acks(v) => {
                for &(p, v) in v {
                    rows.push((15, p as u32, Rows::Acks(vec![(p, v)])));
                }
                true
            }
            Rows::Status(v) => {
                rows.push((5, 0, Rows::Status(*v)));
                true
            }
            Rows::Manifest(v) => {
                rows.push((16, 0, Rows::Manifest(v.clone())));
                true
            }
            Rows::TimingBounds(v) => {
                rows.push((9, 0, Rows::TimingBounds(*v)));
                true
            }
            _ => return false,
        };
        for (kind, id, row) in rows {
            let key = (r.switch, kind, id);
            if let Some(old) = self.latest.get(&key) {
                if (r.tick, r.offset_ns) <= (old.tick, old.offset_ns) {
                    continue;
                }
                if values(&row)
                    .iter()
                    .zip(values(&old.rows))
                    .any(|(new, old)| *new < old)
                {
                    self.resets.insert(key, r.tick);
                }
            }
            // Cloning r here would clone its entire original 40-row snapshot
            // once per identity. Copy only the small immutable header.
            self.latest.insert(
                key,
                Report {
                    switch: r.switch,
                    tick: r.tick,
                    offset_ns: r.offset_ns,
                    rows: row,
                },
            );
        }
        summary_only
    }
    pub fn freeze(&mut self, tick: u16) {
        if self.frozen || tick < FREEZE_TICK {
            return;
        }
        self.frozen = true;
        self.freeze_tick = tick;
        // O(1): freeze must fit the same callback as ordinary controller work.
        // Walking/serializing the map is explicitly deferred to prepare().
        self.total = (self.latest.len() + self.resets.len()) as u64;
    }
    /// Move at most `limit` identities into bounded records. Only adjacent
    /// identities sharing switch, kind and exact source cutoff may be grouped.
    /// Unequal-cutoff rows stay separate even when a larger snapshot was partial.
    pub fn prepare(&mut self, limit: usize) {
        if !self.frozen {
            return;
        }
        let limit = limit.min(PREPARE_LIMIT);
        let mut moved = 0;
        while moved < limit {
            let Some(((sw, kind, _), mut report)) = self.latest.pop_first() else {
                break;
            };
            moved += 1;
            let mut n = 1;
            while moved < limit && n < 32 {
                let same =
                    self.latest
                        .first_key_value()
                        .is_some_and(|((next_sw, next_kind, _), next)| {
                            *next_sw == sw
                                && *next_kind == kind
                                && next.tick == report.tick
                                && next.offset_ns == report.offset_ns
                        });
                if !same {
                    break;
                }
                let (_, next) = self.latest.pop_first().unwrap();
                match (&mut report.rows, next.rows) {
                    (Rows::Destinations(a), Rows::Destinations(b)) => a.extend(b),
                    (Rows::Basic(a), Rows::Basic(b)) => a.extend(b),
                    (Rows::ArrivalInterfaces(a), Rows::ArrivalInterfaces(b)) => a.extend(b),
                    (Rows::Acks(a), Rows::Acks(b)) => a.extend(b),
                    _ => unreachable!("singleton summary kind"),
                }
                moved += 1;
                n += 1;
            }
            self.pending.push_back(Record::Run3(report));
        }
        while moved < limit {
            let Some(((sw, kind, id), at)) = self.resets.pop_first() else {
                break;
            };
            self.pending.push_back(Record::Run3(Report {
                switch: sw,
                tick: at,
                offset_ns: 0,
                rows: Rows::CounterResets(vec![(kind, id, at)]),
            }));
            moved += 1;
        }
    }
    /// Advance only after the caller successfully commits the front LogWrite.
    pub fn wrote_front(&mut self) {
        let Some(Record::Run3(report)) = self.pending.pop_front() else {
            return;
        };
        self.written += match report.rows {
            Rows::Destinations(v) => v.len(),
            Rows::Basic(v) | Rows::ArrivalInterfaces(v) => v.len(),
            Rows::Acks(v) => v.len(),
            Rows::CounterResets(v) => v.len(),
            _ => 1,
        } as u64;
    }
    /// Includes both prepared records' identities and unprepared map rows.
    pub fn pending_count(&self) -> u64 {
        self.total - self.written
    }
    pub fn is_drained(&self) -> bool {
        self.frozen && self.latest.is_empty() && self.resets.is_empty() && self.pending.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(tick: u16, rows: Rows) -> Report {
        Report {
            switch: 2,
            tick,
            offset_ns: 0,
            rows,
        }
    }
    #[test]
    fn partial_reordered_zero_reset_and_freeze_are_explicit() {
        let mut c = Cache::default();
        c.accept(&report(
            80,
            Rows::Destinations(vec![(1, 10, 100), (2, 0, 0)]),
        ));
        c.accept(&report(160, Rows::Destinations(vec![(1, 20, 200)])));
        c.accept(&report(80, Rows::Destinations(vec![(1, 99, 990)])));
        c.accept(&report(240, Rows::Destinations(vec![(1, 1, 10)])));
        c.freeze(384);
        assert!(!c.frozen);
        c.freeze(385);
        c.prepare(128);
        c.accept(&report(390, Rows::Destinations(vec![(1, 999, 999)])));
        assert!(c.pending.iter().any(|r|matches!(r,Record::Run3(Report{tick:80,rows:Rows::Destinations(v),..}) if v==&vec![(2,0,0)])));
        assert!(c.pending.iter().any(|r|matches!(r,Record::Run3(Report{tick:240,rows:Rows::Destinations(v),..}) if v==&vec![(1,1,10)])));
        assert!(c.pending.iter().any(|r|matches!(r,Record::Run3(Report{rows:Rows::CounterResets(v),..}) if v==&vec![(1,1,240)])));
    }
    #[test]
    fn unchanged_refresh_repairs_a_lost_change_and_keeps_cutoff() {
        let mut c = Cache::default();
        c.accept(&report(
            40,
            Rows::ArrivalInterfaces(vec![(100, [0, 0, 0, 0])]),
        ));
        // The changed 80 tick update never arrives; 120 repeats its constant values.
        c.accept(&report(
            120,
            Rows::ArrivalInterfaces(vec![(100, [2, 1, 3, 0])]),
        ));
        c.freeze(387);
        c.prepare(128);
        assert_eq!(c.freeze_tick, 387);
        assert!(
            matches!(&c.pending[0],Record::Run3(Report{tick:120,rows:Rows::ArrivalInterfaces(v),..}) if v[0].1==[2,1,3,0])
        );
    }

    #[test]
    fn freeze_does_no_materialization_and_prepare_bounds_identity_work() {
        let mut c = Cache::default();
        for start in (0..350).step_by(40) {
            c.accept(&report(
                320,
                Rows::Destinations(
                    (start..(start + 40).min(350))
                        .map(|ip| (ip, 7, 700))
                        .collect(),
                ),
            ));
        }
        c.freeze(385);
        assert_eq!(c.total, 350);
        assert!(c.pending.is_empty());
        assert_eq!(c.latest.len(), 350);
        assert_eq!(c.pending_count(), 350);
        c.prepare(usize::MAX); // Public helper itself enforces the callback cap.
        assert_eq!(c.latest.len(), 222);
        assert_eq!(c.pending.len(), 4);
        assert_eq!(c.pending_count(), 350); // Preparation is not log delivery.
        c.wrote_front();
        assert_eq!(c.written, 32);
        assert_eq!(c.pending_count(), 318);
        while !c.is_drained() {
            c.prepare(128);
            while !c.pending.is_empty() {
                c.wrote_front();
            }
        }
        assert_eq!(c.written, 350);
        assert_eq!(c.pending_count(), 0);
    }

    #[test]
    fn partial_offsets_metadata_and_resets_keep_exact_identity_accounting() {
        let mut c = Cache::default();
        c.accept(&report(
            80,
            Rows::Acks(vec![(101, [30, 40]), (102, [0, 0])]),
        ));
        c.accept(&report(160, Rows::Acks(vec![(101, [2, 3])])));
        c.accept(&report(160, Rows::Manifest(vec![0, 1, 100, 101, 102])));
        c.accept(&report(160, Rows::TimingBounds([0, 20])));
        c.freeze(385);
        assert_eq!(c.total, 5); // Two ports, manifest, timing, one reset marker.
        assert!(!c.accept(&report(390, Rows::TimingBounds([0, 1000]))));
        c.prepare(1);
        assert_eq!(c.pending.len(), 1);
        assert_eq!(c.pending_count(), 5);
        let snapshot = c.pending.front().unwrap().clone();
        c.freeze(399);
        assert_eq!(c.freeze_tick, 385);
        assert_eq!(c.pending.front(), Some(&snapshot));
        let mut records = vec![];
        while !c.is_drained() {
            c.prepare(128);
            while let Some(r) = c.pending.front() {
                records.push(r.clone());
                c.wrote_front();
            }
        }
        assert_eq!(c.written, 5);
        assert!(records.iter().any(|r|matches!(r,Record::Run3(Report{tick:80,rows:Rows::Acks(v),..}) if v==&vec![(102,[0,0])])));
        assert!(records.iter().any(|r| matches!(
            r,
            Record::Run3(Report {
                tick: 160,
                rows: Rows::TimingBounds([0, 20]),
                ..
            })
        )));
    }
}
