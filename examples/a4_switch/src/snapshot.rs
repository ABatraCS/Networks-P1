//! Changes-only snapshots of cumulative per-key records (diary kinds 16 to
//! 19). A snapshot writes the entries whose cumulative values changed since
//! the last successful write of that kind, still as cumulative values, and
//! every `FULL_EVERY`-th written snapshot writes all of them again so a
//! reader can resynchronise. A record is `kind, n v, n x entry`, so an
//! empty changed-set writes nothing.
use crate::diary::varint;
use std::collections::BTreeMap;

/// One written snapshot in this many holds every entry.
pub const FULL_EVERY: u32 = 10;

/// One key and its values. `cumulative` decides whether the entry changed;
/// `extra` (a max since the last snapshot) is written but never compared.
/// Written in the order key, cumulative, extra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: Vec<u64>,
    pub cumulative: Vec<u64>,
    pub extra: Vec<u64>,
}

/// What `record` chose to write; give it to `commit` once the write is out.
pub struct Pending {
    kind: u8,
    full: bool,
    entries: Vec<Entry>,
}

#[derive(Default)]
struct KindState {
    last: BTreeMap<Vec<u64>, Vec<u64>>,
    partials_since_full: u32,
}

#[derive(Default)]
pub struct Snapshots {
    kinds: BTreeMap<u8, KindState>,
}

impl Snapshots {
    /// The record for the entries to write, if any.
    pub fn record(&self, kind: u8, entries: Vec<Entry>) -> Option<(Vec<u8>, Pending)> {
        let state = self.kinds.get(&kind);
        let full = state.is_none_or(|s| s.partials_since_full + 1 >= FULL_EVERY);
        let chosen: Vec<Entry> = entries
            .into_iter()
            .filter(|e| full || state.and_then(|s| s.last.get(&e.key)) != Some(&e.cumulative))
            .collect();
        if chosen.is_empty() {
            return None;
        }
        let mut bytes = vec![kind];
        varint(&mut bytes, chosen.len() as u64);
        chosen
            .iter()
            .flat_map(|e| e.key.iter().chain(&e.cumulative).chain(&e.extra))
            .for_each(|&n| varint(&mut bytes, n));
        Some((bytes, Pending { kind, full, entries: chosen }))
    }

    /// Remembers what a successful write held.
    pub fn commit(&mut self, pending: Pending) {
        let state = self.kinds.entry(pending.kind).or_default();
        state.partials_since_full = if pending.full { 0 } else { state.partials_since_full + 1 };
        pending.entries.into_iter().for_each(|e| {
            state.last.insert(e.key, e.cumulative);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: u64, cumulative: u64, extra: u64) -> Entry {
        Entry { key: vec![key], cumulative: vec![cumulative], extra: vec![extra] }
    }

    fn write(snapshots: &mut Snapshots, entries: Vec<Entry>) -> Option<Vec<u8>> {
        let (bytes, pending) = snapshots.record(16, entries)?;
        snapshots.commit(pending);
        Some(bytes)
    }

    #[test]
    fn the_first_snapshot_writes_every_entry_as_kind_count_then_key_cumulative_extra() {
        let mut snapshots = Snapshots::default();
        assert_eq!(write(&mut snapshots, vec![entry(1, 5, 2), entry(2, 7, 0)]), Some(vec![16, 2, 1, 5, 2, 2, 7, 0]));
    }

    #[test]
    fn an_unchanged_snapshot_writes_nothing() {
        let mut snapshots = Snapshots::default();
        write(&mut snapshots, vec![entry(1, 5, 2)]);
        assert_eq!(write(&mut snapshots, vec![entry(1, 5, 2)]), None);
    }

    #[test]
    fn a_changed_snapshot_writes_only_the_changed_keys_with_their_cumulative_values() {
        let mut snapshots = Snapshots::default();
        write(&mut snapshots, vec![entry(1, 5, 2), entry(2, 7, 0)]);
        assert_eq!(write(&mut snapshots, vec![entry(1, 5, 0), entry(2, 9, 3)]), Some(vec![16, 1, 2, 9, 3]));
    }

    #[test]
    fn a_max_that_restarts_at_zero_is_not_a_change() {
        let mut snapshots = Snapshots::default();
        write(&mut snapshots, vec![entry(1, 5, 2)]);
        assert_eq!(write(&mut snapshots, vec![entry(1, 5, 0)]), None);
    }

    #[test]
    fn a_new_key_is_a_change() {
        let mut snapshots = Snapshots::default();
        write(&mut snapshots, vec![entry(1, 5, 0)]);
        assert_eq!(write(&mut snapshots, vec![entry(1, 5, 0), entry(3, 1, 0)]), Some(vec![16, 1, 3, 1, 0]));
    }

    #[test]
    fn every_full_every_th_written_snapshot_holds_every_entry() {
        let mut snapshots = Snapshots::default();
        let both = |n: u64| vec![entry(1, n, 0), entry(2, 100, 0)];
        let counts: Vec<u8> = (1..=FULL_EVERY * 2 + 1)
            .map(|n| write(&mut snapshots, both(n as u64)).unwrap()[1])
            .collect();
        let want: Vec<u8> = (0..FULL_EVERY * 2 + 1).map(|i| if i % FULL_EVERY == 0 { 2 } else { 1 }).collect();
        assert_eq!(counts, want);
    }

    #[test]
    fn a_write_that_was_not_committed_leaves_the_entries_changed() {
        let snapshots = Snapshots::default();
        let (first, _dropped) = snapshots.record(16, vec![entry(1, 5, 0)]).unwrap();
        let (again, _) = snapshots.record(16, vec![entry(1, 5, 0)]).unwrap();
        assert_eq!(first, again);
    }

    #[test]
    fn no_entries_writes_no_record() {
        assert!(Snapshots::default().record(16, vec![]).is_none());
    }

    #[test]
    fn kinds_keep_separate_state() {
        let mut snapshots = Snapshots::default();
        let (_, pending) = snapshots.record(16, vec![entry(1, 5, 0)]).unwrap();
        snapshots.commit(pending);
        assert!(snapshots.record(17, vec![entry(1, 5, 0)]).is_some());
    }
}
