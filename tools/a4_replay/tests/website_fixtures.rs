//! Line framing of the real website logs from 2026-11-10. They hold diary
//! format 2 whatever their file names say, so only the prefix, the escapes
//! and the cap are checked here, not the records.
use a4_replay::website_log::{frame, Line};
use std::path::PathBuf;

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/website-2026-11-10").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn raw_total(lines: &[Line]) -> usize {
    lines.iter().map(|l| if let Line::Write { raw_bytes, .. } = l { *raw_bytes } else { 0 }).sum()
}

#[test]
fn the_landslide_probe_log_holds_exactly_the_cap_in_raw_bytes_then_the_end_marker() {
    let lines = frame(&fixture("Probe/log-v2-landslide.log")).unwrap();
    assert_eq!(raw_total(&lines), 65_536);
    assert_eq!(lines.len(), 1034 + 1);
    assert_eq!(lines.last(), Some(&Line::LogFull { dropped: 1035 }));
}

#[test]
fn the_plain_probe_log_stays_under_the_cap_because_a_larger_write_was_dropped() {
    let lines = frame(&fixture("Probe/log-v2-plain.log")).unwrap();
    assert_eq!(raw_total(&lines), 65_519);
    assert_eq!(lines.last(), Some(&Line::LogFull { dropped: 1029 }));
}

#[test]
fn production_logs_frame_into_writes_with_no_end_marker() {
    for (name, writes) in [("Prod/log-v3-plain.log", 8), ("Prod/log-v3-landslide.log", 20)] {
        let lines = frame(&fixture(name)).unwrap();
        assert_eq!(lines.len(), writes, "{name}");
        assert!(lines.iter().all(|l| matches!(l, Line::Write { .. })), "{name}");
    }
}

#[test]
fn a_line_that_is_neither_a_write_nor_the_end_marker_is_an_error() {
    let err = frame(b"1 11 \x01\nnonsense\n").unwrap_err();
    assert!(err.contains("line 2"), "{err}");
}
