//! A diary format 4 log from our own volume test (30 s practice world with
//! repeated link failures, snapshots written on change every 10 s), run
//! through the website model. Regenerate with A4_DIARY_TEXT=<path> as in
//! obsolete/a4-notes/diary-dry-run.md.
use a4_replay::diary::{decode, Entry, Record};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn entries() -> Vec<Entry> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/local-format4/volume-30s.log");
    decode(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

#[test]
fn every_switch_writes_a_format_4_header_and_no_full_marker() {
    let entries = entries();
    let switches = |keep: fn(&Record) -> bool| -> Vec<u32> { entries.iter().filter(|e| keep(&e.record)).map(|e| e.switch).collect() };
    assert_eq!(switches(|r| matches!(r, Record::Header { version: 4, .. })), vec![11, 12, 13, 14]);
    assert!(switches(|r| matches!(r, Record::Full { .. })).is_empty());
}

#[test]
fn cumulative_delivery_counts_never_fall_between_the_snapshots_that_hold_a_key() {
    let mut last: BTreeMap<(u32, u8, u8, u16, u32), u64> = BTreeMap::new();
    let mut rows = 0;
    for e in entries() {
        let Record::Delivery(delivery) = e.record else { continue };
        for r in delivery {
            let was = last.insert((e.switch, r.class, r.direction, r.port, r.remote_switch), r.samples).unwrap_or(0);
            assert!(r.samples >= was, "switch {} t={}: {} after {was}", e.switch, e.t_ms, r.samples);
            rows += 1;
        }
    }
    assert!(rows > 0);
}
