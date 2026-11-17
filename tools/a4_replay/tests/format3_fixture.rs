//! A diary format 3 log from our own volume test (30 s practice world with
//! repeated link failures), run through the website model. Regenerate with
//! A4_DIARY_TEXT=<path> as in obsolete/a4-notes/diary-dry-run.md.
use a4_replay::diary::{decode, Record};
use std::path::PathBuf;

fn entries() -> Vec<a4_replay::diary::Entry> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/local-format3/volume-30s.log");
    decode(&std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

#[test]
fn every_switch_has_one_header_and_only_the_lowest_one_offers_routes_and_ports() {
    let entries = entries();
    let switches_with = |keep: fn(&Record) -> bool| -> Vec<u32> {
        entries.iter().filter(|e| keep(&e.record)).map(|e| e.switch).collect()
    };
    assert_eq!(switches_with(|r| matches!(r, Record::Header { version: 3, .. })), vec![11, 12, 13, 14]);
    assert_eq!(switches_with(|r| matches!(r, Record::RoutesOffered(routes) if !routes.is_empty())), vec![11]);
    assert_eq!(switches_with(|r| matches!(r, Record::Ports { borders, .. } if !borders.is_empty())), vec![11]);
}

#[test]
fn every_switch_logs_its_selfcheck_and_coverage() {
    let entries = entries();
    for switch in [11, 12, 13, 14] {
        let has = |keep: fn(&Record) -> bool| entries.iter().any(|e| e.switch == switch && keep(&e.record));
        assert!(has(|r| matches!(r, Record::SelfCheck { .. })), "selfcheck of {switch}");
        assert!(has(|r| matches!(r, Record::Coverage(_))), "coverage of {switch}");
    }
}

#[test]
fn every_switch_logs_link_delay_for_its_internal_ports_each_period() {
    let entries = entries();
    for switch in [11, 12, 13, 14] {
        let snapshots: Vec<_> = entries
            .iter()
            .filter(|e| e.switch == switch)
            .filter_map(|e| match &e.record {
                Record::LinkDelay(rows) => Some(rows),
                _ => None,
            })
            .collect();
        assert!(snapshots.len() >= 5, "switch {switch}: {} link_delay snapshots", snapshots.len());
        assert!(snapshots.iter().all(|rows| rows.iter().all(|r| r.hellos > 0 && r.sum_us / r.hellos < 20_000)));
    }
}

#[test]
fn border_switches_log_replies_and_their_helpers_log_the_probes_sent() {
    let entries = entries();
    let last_rows = |switch: u32| {
        entries
            .iter()
            .filter(|e| e.switch == switch)
            .filter_map(|e| match &e.record {
                Record::BorderRtt(rows) => Some(rows.clone()),
                _ => None,
            })
            .last()
            .unwrap_or_else(|| panic!("switch {switch} logs no border_rtt"))
    };
    for switch in [11, 12] {
        let rows = last_rows(switch);
        let replied: Vec<_> = rows.iter().filter(|r| r.switch == switch && r.replied > 0).collect();
        assert!(!replied.is_empty(), "switch {switch} logs replies for its own borders");
        assert!(replied.iter().all(|r| r.sum_us / r.replied < 10_000));
    }
    for helper in [13, 14] {
        assert!(last_rows(helper).iter().all(|r| r.switch != helper && r.sent > 0 && r.replied == 0));
    }
}

#[test]
fn inject_records_exist_only_for_periods_with_refusals() {
    for e in entries() {
        if let Record::Inject { refused } = e.record {
            assert!(!refused.is_empty() && refused.iter().all(|(_, n)| *n > 0), "switch {} t={}: {refused:?}", e.switch, e.t_ms);
        }
    }
}
