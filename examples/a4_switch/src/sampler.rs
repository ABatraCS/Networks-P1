//! Controller side of trace sampling: which class the data plane samples
//! now, and the T_PROBE entries that select it. The data plane marks every
//! packet of the sampled class arriving on an entry port (a border or a
//! host-facing port), in the fourth stage with no counter; a trace reply carries no class, so the
//! aggregator recovers it from `class_at` and the time the packet was marked.
use crate::router::edge_ports;
use switch_program_sdk::*;

/// Classes in rotation order; the position is the class index.
pub const CLASSES: [u8; 4] = [wire::A4_WEB, wire::A4_VIDEO, wire::A4_CALLS, wire::A4_TRADING];
/// Packets of the sampled class per marked packet, by class index. The data
/// plane marks every packet, so this is 1 for each class; the diary header
/// still records it.
pub const EVERY: [u64; 4] = [1, 1, 1, 1];
/// How long each class is sampled before the next.
pub const WINDOW_NS: u64 = 250_000_000;
/// Longest a swap's actions are assumed to take to reach the data plane
/// (`control_delay_us`: 10 us by default, 5 ms in the largest test world).
pub const CONTROL_DELAY_NS: u64 = 10_000_000;
/// Swaps remembered, enough for replies that come back seconds later.
const HISTORY: usize = 64;
/// Metadata key the matched entry sets to `every`.
pub const META_EVERY: u32 = 13;
/// A sample entry's key differs from every probe key (those are below 2^32).
const KEY_FLAG: u64 = 1 << 32;
const ID_BASE: u64 = 1 << 32;

pub fn class_index_at(now_ns: u64) -> usize {
    ((now_ns / WINDOW_NS) as usize) % CLASSES.len()
}

pub fn entry(port: u16, class_index: usize) -> TableEntry {
    let class = CLASSES[class_index] as u64;
    TableEntry {
        id: wire::EntryIdW(ID_BASE | (class_index as u64) << 16 | port as u64),
        key: KEY_FLAG | (port as u64) << 8 | class,
        prefix_len: 64,
        priority: 0,
        action: TableAction::SetMeta { key: wire::MetaKeyW(META_EVERY), value: EVERY[class_index] },
    }
}

pub struct Sampler {
    ports: Vec<u16>,
    current: usize,
    /// (time of the call that swapped the entries, class installed), oldest first.
    swaps: Vec<(u64, usize)>,
}

impl Sampler {
    pub fn new(info: &wire::A4InfoW, me: u32) -> Self {
        Self { ports: edge_ports(info, me), current: 0, swaps: vec![(0, 0)] }
    }

    /// Entries for the class sampled from the start.
    pub fn initial_entries(&self) -> Vec<TableEntry> {
        self.entries(0)
    }

    fn entries(&self, class_index: usize) -> Vec<TableEntry> {
        self.ports.iter().map(|&port| entry(port, class_index)).collect()
    }

    /// Swaps the entries when `now_ns` is in another class's window.
    pub fn tick(&mut self, now_ns: u64) -> Vec<Action> {
        let wanted = class_index_at(now_ns);
        if wanted == self.current {
            return vec![];
        }
        let old = self.entries(self.current);
        self.current = wanted;
        self.swaps.push((now_ns, wanted));
        if self.swaps.len() > HISTORY {
            self.swaps.remove(0);
        }
        old.into_iter()
            .map(|e| actions::delete_entry(crate::border::T_PROBE, e.id.0))
            .chain(self.entries(wanted).into_iter().map(|e| actions::install_entry(crate::border::T_PROBE, e)))
            .collect()
    }

    /// The class a packet marked at `marked_ns` was sampled as. A swap takes
    /// effect up to `CONTROL_DELAY_NS` after the timer that made it, so a
    /// mark in that gap is unknown, as is one older than the history.
    pub fn class_at(&self, marked_ns: u64) -> Option<usize> {
        let &(called_ns, class) = self.swaps.iter().rev().find(|&&(called_ns, _)| called_ns <= marked_ns)?;
        (called_ns == 0 || marked_ns >= called_ns + CONTROL_DELAY_NS).then_some(class)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::info;

    fn table_ids(actions: &[Action]) -> (Vec<u64>, Vec<u64>) {
        let mut deleted = vec![];
        let mut installed = vec![];
        for a in actions {
            match a {
                Action::DeleteTableEntry { table_id, entry_id } => {
                    assert_eq!(table_id.0, crate::border::T_PROBE);
                    deleted.push(entry_id.0);
                }
                Action::InstallTableEntry { table_id, entry } => {
                    assert_eq!(table_id.0, crate::border::T_PROBE);
                    installed.push(entry.id.0);
                }
                other => panic!("sampler emitted {other:?}"),
            }
        }
        (deleted, installed)
    }

    #[test]
    fn classes_take_turns_one_window_each_and_wrap() {
        assert_eq!(class_index_at(0), 0);
        assert_eq!(class_index_at(WINDOW_NS - 1), 0);
        assert_eq!(class_index_at(WINDOW_NS), 1);
        assert_eq!(class_index_at(4 * WINDOW_NS), 0);
    }

    #[test]
    fn an_entry_names_the_port_and_class_and_sets_the_sampling_interval() {
        let e = entry(3, 2);
        assert_eq!(e.key, KEY_FLAG | 3 << 8 | CLASSES[2] as u64);
        let TableAction::SetMeta { key, value } = e.action else { panic!("{:?}", e.action) };
        assert_eq!((key.0, value), (META_EVERY, EVERY[2]));
        assert_ne!(entry(3, 2).id, entry(3, 1).id);
        assert_ne!(entry(3, 2).id, entry(4, 2).id);
    }

    #[test]
    fn a_hub_samples_its_border_ports_and_an_access_switch_its_host_port() {
        let ports = |me| Sampler::new(&info(), me).initial_entries().iter().map(|e| (e.key >> 8) & 0xffff).collect::<Vec<_>>();
        assert_eq!(ports(11), vec![3]);
        assert_eq!(ports(13), vec![100]);
        assert_eq!(ports(14), vec![100]);
    }

    #[test]
    fn initial_entries_sample_the_first_class() {
        let sampler = Sampler::new(&info(), 11);
        assert!(!sampler.initial_entries().is_empty());
        assert!(sampler.initial_entries().iter().all(|e| e.key & 0xff == CLASSES[0] as u64));
    }

    #[test]
    fn nothing_changes_inside_a_window() {
        let mut sampler = Sampler::new(&info(), 11);
        assert!(sampler.tick(0).is_empty());
        assert!(sampler.tick(WINDOW_NS - 1).is_empty());
    }

    #[test]
    fn a_new_window_deletes_the_old_entries_and_installs_the_next_classes_once() {
        let mut sampler = Sampler::new(&info(), 11);
        let first = sampler.initial_entries();
        let (deleted, installed) = table_ids(&sampler.tick(WINDOW_NS));
        assert_eq!(deleted, first.iter().map(|e| e.id.0).collect::<Vec<_>>());
        assert_eq!(installed, vec![entry(3, 1).id.0]);
        assert!(sampler.tick(WINDOW_NS + 50_000_000).is_empty());
    }

    #[test]
    fn a_late_timer_jumps_straight_to_the_class_of_its_window() {
        let mut sampler = Sampler::new(&info(), 11);
        let (_, installed) = table_ids(&sampler.tick(3 * WINDOW_NS + 5));
        assert_eq!(installed, vec![entry(3, 3).id.0]);
    }

    #[test]
    fn the_class_of_a_mark_follows_the_timer_that_swapped_not_the_window_boundary() {
        let mut sampler = Sampler::new(&info(), 11);
        assert_eq!(sampler.class_at(0), Some(0));
        assert_eq!(sampler.class_at(10 * WINDOW_NS), Some(0), "no swap yet, so still the first class");
        let called = WINDOW_NS + 30_000_000;
        sampler.tick(called);
        assert_eq!(sampler.class_at(WINDOW_NS + 10_000_000), Some(0), "marked before the late timer: old entries");
        assert_eq!(sampler.class_at(called), None, "the swap is in flight");
        assert_eq!(sampler.class_at(called + CONTROL_DELAY_NS - 1), None);
        assert_eq!(sampler.class_at(called + CONTROL_DELAY_NS), Some(1));
    }

    #[test]
    fn marks_older_than_the_remembered_swaps_are_unknown() {
        let mut sampler = Sampler::new(&info(), 11);
        for window in 1..=(HISTORY as u64 + 1) {
            sampler.tick(window * WINDOW_NS);
        }
        assert_eq!(sampler.class_at(WINDOW_NS + CONTROL_DELAY_NS), None);
        assert!(sampler.class_at((HISTORY as u64 + 1) * WINDOW_NS + CONTROL_DELAY_NS).is_some());
    }
}
