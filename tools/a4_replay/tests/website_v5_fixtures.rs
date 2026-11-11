//! The real website logs of 2026-11-10 from the 10 s practice worlds: the
//! production build 11101849 (diary format 4, 1250 ms snapshots) and the
//! escape probe build, which fills the cap with all 256 byte values.
use a4_replay::diary::{decode, probe_intact, Entry, Record};
use a4_replay::website_log::{frame, Line};
use std::path::PathBuf;

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/website-2026-11-10-v5").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn entries(name: &str) -> Vec<Entry> {
    decode(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

const PROD: [&str; 2] = ["log-v6-plain.log", "log-v6-landslide.log"];
const PROBE: [&str; 2] = ["log-v5-plain.log", "log-v5-landslide.log"];

#[test]
fn production_logs_have_four_format_4_headers_of_build_11101849() {
    for name in PROD {
        let mut headers: Vec<_> = entries(name)
            .into_iter()
            .filter_map(|e| match e.record {
                Record::Header { version, build, .. } => Some((e.switch, version, build)),
                _ => None,
            })
            .collect();
        headers.sort();
        assert_eq!(headers, [11, 12, 13, 14].map(|s| (s, 4, 11_101_849)), "{name}");
    }
}

#[test]
fn production_logs_hold_seven_delivery_snapshots_per_switch() {
    for name in PROD {
        let all = entries(name);
        for switch in [11, 12, 13, 14] {
            let snapshots = all.iter().filter(|e| e.switch == switch && matches!(e.record, Record::Delivery(_))).count();
            assert_eq!(snapshots, 7, "{name} switch {switch}");
        }
    }
}

#[test]
fn the_production_landslide_log_shows_link_1_down_at_3200_ms_and_up_at_7012_ms() {
    let link_1: Vec<_> = entries("log-v6-landslide.log")
        .into_iter()
        .filter_map(|e| match e.record {
            Record::Link { port: 1, up, .. } => Some((e.t_ms, up)),
            _ => None,
        })
        .collect();
    assert!(link_1.contains(&(3200, false)), "{link_1:?}");
    assert!(link_1.contains(&(7012, true)), "{link_1:?}");
}

#[test]
fn probe_logs_report_all_256_bytes_intact() {
    for name in PROBE {
        let probes: Vec<bool> = entries(name)
            .into_iter()
            .filter_map(|e| match e.record {
                Record::EscapeProbe { rendered } => Some(probe_intact(&rendered)),
                _ => None,
            })
            .collect();
        assert!(!probes.is_empty() && probes.iter().all(|&intact| intact), "{name}: {probes:?}");
    }
}

#[test]
fn probe_logs_kept_65535_raw_payload_bytes_and_ended_at_the_cap() {
    for name in PROBE {
        let lines = frame(&fixture(name)).unwrap();
        let raw: usize = lines.iter().map(|l| if let Line::Write { raw_bytes, .. } = l { *raw_bytes } else { 0 }).sum();
        assert_eq!(raw, 65_535, "{name}");
        assert!(matches!(lines.last(), Some(Line::LogFull { .. })), "{name}");
    }
}
