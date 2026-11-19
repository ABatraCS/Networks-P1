//! `a4::settle_check` on the transit template: party mapping, per-round
//! settlement with and without the cap, and the report.

#![cfg(feature = "wasm")]

use std::collections::BTreeMap;

use competitive_net_sim::a4::readings_csv::RoundReadings;
use competitive_net_sim::a4::settle::SettleLimits;
use competitive_net_sim::a4::deal::Deal;
use competitive_net_sim::a4::settle_check::{check_rounds, load_deal, merge_teams, party_ids, render, round_input, world_block};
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
    run_template("transit", rounds, limits)
}

fn run_template(name: &str, rounds: &[RoundReadings], limits: &SettleLimits) -> (Vec<competitive_net_sim::a4::settle_check::RoundResult>, String) {
    let module = template(name);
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
fn ramp_price_falls_after_a_good_round_because_state_is_threaded() {
    let (results, _) = run_template("ramp", &[round(50, 1.0), round(50, 1.0)], &SettleLimits::default());
    assert_close(&results[0].pay, &[40.0, -40.0]);
    assert_close(&results[1].pay, &[35.0, -35.0]);
}

fn pair_deal() -> Deal {
    load_deal(&template("transit")).unwrap()
}

fn reading(from: u32, to: u32) -> ReadingW {
    ReadingW { from, to, bytes: MB, on_time: MB, ..Default::default() }
}

#[test]
fn round_input_keeps_only_readings_between_the_parties() {
    let readings = RoundReadings { readings: vec![reading(1, 2), reading(2, 100), reading(1, 1)], ..round(1, 1.0) };
    let input = round_input(&pair_deal(), &[1, 2], 0, &[], &readings);
    assert_eq!(input.readings.len(), 1);
    assert_eq!((input.readings[0].from, input.readings[0].to), (1, 2));
}

#[test]
fn round_input_carries_round_index_and_state() {
    let readings = round(1, 1.0);
    let first = round_input(&pair_deal(), &[1, 2], 0, &[], &readings);
    let second = round_input(&pair_deal(), &[1, 2], 1, &[7], &readings);
    assert_eq!((first.rounds_run, first.state.clone()), (0, vec![]));
    assert_eq!((second.rounds_run, second.state.clone()), (1, vec![7]));
}

#[test]
fn duplicate_party_ids_are_refused_naming_the_codes() {
    let deal = pair_deal();
    let overrides = BTreeMap::from([("AAA".to_string(), 13), ("BBB".to_string(), 13)]);
    let error = party_ids(&deal, &BTreeMap::new(), &overrides).unwrap_err();
    assert!(error.contains("AAA") && error.contains("BBB") && error.contains("13"), "{error}");
}

#[test]
fn teams_are_merged_across_rounds() {
    let early = RoundReadings { teams: BTreeMap::from([("A".to_string(), 1)]), ..round(1, 1.0) };
    let late = RoundReadings { teams: BTreeMap::from([("A".to_string(), 1), ("B".to_string(), 2)]), ..round(1, 1.0) };
    let merged = merge_teams(&[(1, early), (2, late)]).unwrap();
    assert_eq!(merged, BTreeMap::from([("A".to_string(), 1), ("B".to_string(), 2)]));
}

#[test]
fn a_team_with_two_ids_is_refused_naming_name_ids_and_rounds() {
    let first = RoundReadings { teams: BTreeMap::from([("A".to_string(), 1)]), ..round(1, 1.0) };
    let second = RoundReadings { teams: BTreeMap::from([("A".to_string(), 9)]), ..round(1, 1.0) };
    let error = merge_teams(&[(1, first), (3, second)]).unwrap_err();
    for expected in ["\"A\"", "1", "9", "round 1", "round 3"] {
        assert!(error.contains(expected), "{expected} missing from {error}");
    }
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
fn report_explains_the_sign_of_pays() {
    let (_, report) = run(&[round(50, 1.0)], &SettleLimits::default());
    assert!(report.contains("pays (negative: receives)"), "{report}");
}

#[test]
fn third_party_outside_readings_is_flagged() {
    let deal = load_deal(&template("transit")).unwrap();
    let report = render(&deal, &[1, 2, 7], 1, &[]);
    assert!(report.contains("readings cover only links touching AS 1"), "{report}");
}

fn run_cli(name: &str, rounds: &str, wasm: &[u8]) -> std::process::Output {
    run_cli_with(name, rounds, wasm, &["--world", "1"])
}

fn run_cli_with(name: &str, rounds: &str, wasm: &[u8], extra: &[&str]) -> std::process::Output {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let header = "from,from_team,to,to_team,epoch,start_s,end_s,class,class_name,bytes,on_time,late,lost,returned,returned_on_time";
    let rows = ["1,AAA,2,BBB,0,0.0,5.0,1,Web,6250000,6250000,0,0,0,0", "2,BBB,1,AAA,0,0.0,5.0,1,Web,6250000,6250000,0,0,0,0"];
    std::fs::write(dir.join("readings-w1-r1.csv"), format!("{header}\n{}\n", rows.join("\n"))).unwrap();
    std::fs::write(dir.join("deal.wasm"), wasm).unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_a4_settle_check"))
        .args(["--wasm", dir.join("deal.wasm").to_str().unwrap(), "--rounds", rounds, "--runs", dir.to_str().unwrap()])
        .args(extra)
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

#[test]
fn cli_world_defaults_to_the_deals_world() {
    let output = run_cli_with("cli_default_world", "1", &template("transit"), &[]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn cli_world_mismatch_names_both_worlds() {
    let output = run_cli_with("cli_world_mismatch", "1", &template("transit"), &["--world", "4"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--world 4") && stderr.contains("world 1"), "{stderr}");
}

#[test]
fn world_block_for_transit_template() {
    let deal = load_deal(&template("transit")).unwrap();
    let block = world_block(&deal, &[3, 5], "agreements/transit \"x\".wasm").unwrap();
    for expected in ["[[a4.agreement]]", "parties = [3, 5]", "links = [[3, 5, \"transit\"]]", "price = 0.3", "refund = 10", "caps = [60, 60]", "program = \"agreements/transit \\\"x\\\".wasm\""] {
        assert!(block.contains(expected), "{expected} missing from {block}");
    }
}

#[test]
fn world_block_rejects_wrong_party_count() {
    let deal = load_deal(&template("transit")).unwrap();
    let error = world_block(&deal, &[3], "x.wasm").unwrap_err();
    assert!(error.contains("2 parties"), "{error}");
}

#[test]
fn cli_world_block_needs_no_readings() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli_world_block");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("deal.wasm"), template("transit")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_a4_settle_check"))
        .args(["--wasm", dir.join("deal.wasm").to_str().unwrap(), "--world-block", "3,5", "--program-path", "x.wasm", "--runs", dir.to_str().unwrap()])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(stdout.starts_with("[[a4.agreement]]"), "{stdout}");
}
