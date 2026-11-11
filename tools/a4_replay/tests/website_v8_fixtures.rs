//! The real website logs of the 10 s practice worlds from build 11101941,
//! submitted for Round 1: diary format 5, 500 ms snapshots, sampling 2/4/1/1.
use a4_replay::diary::{decode, Entry, Record};
use std::path::PathBuf;

fn entries(name: &str) -> Vec<Entry> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/website-2026-11-10-v8").join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    decode(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"))
}

const LOGS: [&str; 2] = ["log-v8-plain.log", "log-v8-landslide.log"];

#[test]
fn round_1_logs_have_four_format_5_headers_of_build_11101941() {
    for name in LOGS {
        let mut headers: Vec<_> = entries(name)
            .into_iter()
            .filter_map(|e| match e.record {
                Record::Header { version, build, .. } => Some((e.switch, version, build)),
                _ => None,
            })
            .collect();
        headers.sort();
        assert_eq!(headers, [11, 12, 13, 14].map(|s| (s, 5, 11_101_941)), "{name}");
    }
}

#[test]
fn round_1_logs_hold_nineteen_delivery_snapshots_per_switch() {
    for name in LOGS {
        let all = entries(name);
        for switch in [11, 12, 13, 14] {
            let snapshots = all.iter().filter(|e| e.switch == switch && matches!(e.record, Record::Delivery(_))).count();
            assert_eq!(snapshots, 19, "{name} switch {switch}");
        }
    }
}

#[test]
fn the_round_1_landslide_log_shows_link_1_down_at_3200_ms_and_up_at_7012_ms() {
    let link_1: Vec<_> = entries("log-v8-landslide.log")
        .into_iter()
        .filter_map(|e| match e.record {
            Record::Link { port: 1, up, .. } => Some((e.t_ms, up)),
            _ => None,
        })
        .collect();
    assert!(link_1.contains(&(3200, false)), "{link_1:?}");
    assert!(link_1.contains(&(7012, true)), "{link_1:?}");
}
