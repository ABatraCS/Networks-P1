//! The real website logs of 2026-11-10 18:04 (diary format 3, build
//! 11101802, practice worlds plain and landslide): the first with the
//! website's final escaping. They must decode in full.
use a4_replay::diary::{decode, Entry, Record};
use a4_replay::website_log::{frame, Line};
use std::path::PathBuf;

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/website-2026-11-10-v4").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn entries(name: &str) -> Vec<Entry> {
    decode(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn both_logs_decode_with_one_header_per_switch_of_build_11101802() {
    for name in ["log-v4-plain.log", "log-v4-landslide.log"] {
        let mut headers: Vec<_> = entries(name)
            .into_iter()
            .filter_map(|e| match e.record {
                Record::Header { version, build, .. } => Some((e.switch, version, build)),
                _ => None,
            })
            .collect();
        headers.sort();
        assert_eq!(headers, [11, 12, 13, 14].map(|s| (s, 3, 11_101_802)), "{name}");
    }
}

#[test]
fn traces_came_back_on_the_website_in_both_runs() {
    for name in ["log-v4-plain.log", "log-v4-landslide.log"] {
        let first_trace: Vec<u64> = entries(name)
            .into_iter()
            .filter_map(|e| match e.record {
                Record::SelfCheck { first_trace_ms, .. } => Some(first_trace_ms),
                _ => None,
            })
            .collect();
        assert!(first_trace.len() >= 4 && first_trace.iter().all(|&ms| ms > 0), "{name}: {first_trace:?}");
    }
}

#[test]
fn the_landslide_log_shows_link_1_down_at_3200_ms_and_up_at_7011_ms() {
    let link_1: Vec<_> = entries("log-v4-landslide.log")
        .into_iter()
        .filter_map(|e| match e.record {
            Record::Link { port: 1, up, .. } => Some((e.t_ms, up)),
            _ => None,
        })
        .collect();
    assert!(link_1.contains(&(3200, false)), "{link_1:?}");
    assert!(link_1.contains(&(7011, true)), "{link_1:?}");
}

#[test]
fn neither_log_hit_the_cap() {
    for name in ["log-v4-plain.log", "log-v4-landslide.log"] {
        let lines = frame(&fixture(name)).unwrap();
        assert!(lines.iter().all(|l| matches!(l, Line::Write { .. })), "{name}");
        let raw: usize = lines.iter().map(|l| if let Line::Write { raw_bytes, .. } = l { *raw_bytes } else { 0 }).sum();
        assert!(raw > 1000 && raw < 2000, "{name}: {raw} raw bytes");
    }
}

#[test]
fn a_line_that_is_neither_a_write_nor_the_end_marker_is_an_error() {
    let err = frame(b"1 11 \\x01\nnonsense\n").unwrap_err();
    assert!(err.contains("line 2"), "{err}");
}
