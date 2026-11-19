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

fn run_cli(name: &str, rounds: &str, wasm: &[u8]) -> std::process::Output {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let header = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time";
    let rows = ["1,AAA,2,BBB,0,0.0,5.0,1,Web,6250000,6250000,0,0,0,0", "2,BBB,1,AAA,0,0.0,5.0,1,Web,6250000,6250000,0,0,0,0"];
    std::fs::write(dir.join("readings-w1-r1.csv"), format!("{header}\n{}\n", rows.join("\n"))).unwrap();
    std::fs::write(dir.join("deal.wasm"), wasm).unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_a4_settle_check"))
        .args(["--wasm", dir.join("deal.wasm").to_str().unwrap(), "--world", "1", "--rounds", rounds, "--runs", dir.to_str().unwrap()])
        .output()
        .unwrap()
}

#[test]
fn cli_prints_contract_and_payments() {
    let output = run_cli("cli_ok", "1", &template("transit"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    for expected in ["AAA buys transit from BBB", "30.00", "outages: none supplied"] {
        assert!(stdout.contains(expected), "{expected} missing from {stdout}");
    }
}

#[test]
fn cli_missing_csv_names_the_path() {
    let output = run_cli("cli_missing", "9", &template("transit"));
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("readings-w1-r9.csv"));
}

#[test]
fn cli_wasm_without_deal_section_exits_1() {
    let output = run_cli("cli_no_deal", "1", b"\0asm\x01\0\0\0");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no na.deal section: build it with agreement_program!"));
}
