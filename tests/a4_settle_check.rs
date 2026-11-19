//! `a4::settle_check` on the transit template: party mapping, per-round
//! settlement with and without the cap, and the report.

#![cfg(feature = "wasm")]

use std::collections::BTreeMap;

use competitive_net_sim::a4::readings_csv::RoundReadings;
use competitive_net_sim::a4::settle::SettleLimits;
use competitive_net_sim::a4::settle_check::{check_rounds, load_deal, party_ids, render};
use switch_program_types::ReadingW;

mod common;
use common::template;

const MB: u64 = 125_000;

fn teams() -> BTreeMap<String, u32> {
    BTreeMap::from([("AAA".to_string(), 1), ("BBB".to_string(), 2)])
}

fn round(mb_each_way: u64, on_time_fraction: f64) -> RoundReadings {
    let reading = |from, to| ReadingW {
        from,
        to,
        epoch: 0,
        class: 1,
        bytes: mb_each_way * MB,
        on_time: (mb_each_way as f64 * on_time_fraction) as u64 * MB,
        late: 0,
        lost: mb_each_way * MB - (mb_each_way as f64 * on_time_fraction) as u64 * MB,
        ..Default::default()
    };
    RoundReadings { our_as: 1, teams: teams(), epoch_ms: 5000, round_ms: 10000, readings: vec![reading(1, 2), reading(2, 1)] }
}

fn run(rounds: &[RoundReadings], limits: &SettleLimits) -> (Vec<competitive_net_sim::a4::settle_check::RoundResult>, String) {
    let module = template("transit");
    let deal = load_deal(&module).unwrap();
    let ids = party_ids(&deal, &teams(), &BTreeMap::new()).unwrap();
    let numbered: Vec<_> = rounds.iter().cloned().enumerate().map(|(i, r)| (i as u32 + 1, r)).collect();
    let results = check_rounds(&module, &deal, &ids, &numbered, limits);
    let report = render(&deal, &ids, 1, &results);
    (results, report)
}

fn assert_close(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len());
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < 0.005, "{actual:?} != {expected:?}");
    }
}

#[test]
fn transit_template_pays_price_per_mb_both_ways() {
    let (results, _) = run(&[round(50, 1.0)], &SettleLimits::default());
    assert_close(&results[0].pay, &[30.0, -30.0]);
    assert_close(&results[0].uncapped, &[30.0, -30.0]);
}

#[test]
fn cap_binds_and_report_says_so() {
    let (results, report) = run(&[round(150, 1.0)], &SettleLimits::default());
    assert_close(&results[0].pay, &[60.0, -60.0]);
    assert_close(&results[0].uncapped, &[90.0, -90.0]);
    assert!(report.contains("cap $60 reached"), "{report}");
}

#[test]
fn cap_not_reached_is_reported() {
    let (_, report) = run(&[round(50, 1.0)], &SettleLimits::default());
    assert!(report.contains("cap $60 not reached"), "{report}");
    assert!(report.contains("outages: none supplied (outage-based refunds not checked)"), "{report}");
}

#[test]
fn refund_applies_below_min_on_time() {
    let (results, _) = run(&[round(50, 0.5)], &SettleLimits::default());
    assert_close(&results[0].pay, &[20.0, -20.0]);
}

#[test]
fn unmatched_party_lists_known_teams() {
    let deal = load_deal(&template("transit")).unwrap();
    let error = party_ids(&deal, &BTreeMap::from([("Alpha".to_string(), 1)]), &BTreeMap::new()).unwrap_err();
    assert!(error.contains("AAA") && error.contains("Alpha=1") && error.contains("--as"), "{error}");
}

#[test]
fn override_maps_party_code() {
    let deal = load_deal(&template("transit")).unwrap();
    let overrides = BTreeMap::from([("AAA".to_string(), 1), ("BBB".to_string(), 2)]);
    assert_eq!(party_ids(&deal, &BTreeMap::new(), &overrides), Ok(vec![1, 2]));
}

#[test]
fn missing_deal_section_is_explained() {
    let error = load_deal(b"\0asm\x01\0\0\0").unwrap_err();
    assert!(error.contains("no na.deal section"), "{error}");
}

#[test]
fn fuel_exhaustion_pays_nothing_and_continues() {
    let limits = SettleLimits { fuel: 1, ..Default::default() };
    let (results, report) = run(&[round(50, 1.0), round(50, 1.0)], &limits);
    assert_eq!(results.len(), 2);
    for result in &results {
        assert!(result.error.is_some());
        assert_eq!(result.pay, vec![0.0, 0.0]);
    }
    assert!(report.contains("paid nothing"), "{report}");
}

#[test]
fn third_party_outside_readings_is_flagged() {
    let deal = load_deal(&template("transit")).unwrap();
    let report = render(&deal, &[1, 2, 7], 1, &[]);
    assert!(report.contains("readings cover only links touching AS 1"), "{report}");
}
