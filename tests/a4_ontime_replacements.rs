//! Our Round 9 on-time replacements for the W2 buys #498 (RedBull) and #434 (123455),
//! checked as the built wasm the website gets: the embedded deal, what it bills, and its
//! bill on the real readings of Rounds 6-8 against the old file's.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_ontime_replacements -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::{OutageW, ReadingW, A4_OUT_BORDER, A4_OUT_CROSSING};

const US: u32 = 29; // W2 AS ids
const REDBULL: u32 = 14;
const T123: u32 = 19;
const MB: u64 = 125_000; // bytes in one Mb
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn file(name: &str) -> (Vec<u8>, Deal) {
    let path = format!("{ROOT}/submission/ontime/{name}.wasm");
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

/// [we pay, they pay] in dollars after the cap.
fn pay_with(name: &str, them: u32, rows: Vec<ReadingW>, outages: Vec<OutageW>) -> [f64; 2] {
    let (wasm, deal) = file(name);
    let input = deal.agreement(&[US, them]).input(5000, 10000, rows, outages);
    let (paid, _) = settle::settle(&wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("{name}: settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn pay(name: &str, them: u32, rows: Vec<ReadingW>) -> [f64; 2] {
    pay_with(name, them, rows, vec![])
}

fn row(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, ..Default::default() }
}

fn real(round: u32, them: u32) -> Vec<ReadingW> {
    let path = format!("{ROOT}/runs/readings-w2-r{round}.csv");
    let csv = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !((from, to) == (US, them) || (from, to) == (them, US)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect()
}

fn mb(rows: &[ReadingW], f: impl Fn(&ReadingW) -> u64) -> f64 {
    rows.iter().map(f).sum::<u64>() as f64 / MB as f64
}

/// #498: $0.85 per Mb crossed, every byte, cap $300.
fn bill_498(rows: &[ReadingW]) -> f64 { (0.85 * mb(rows, |r| r.bytes)).min(300.0) }

/// #434: $0.85 per Mb crossed, cap $800; $10 back below 70% on time, never below $0.
fn bill_434(rows: &[ReadingW]) -> f64 {
    let (all, on) = (mb(rows, |r| r.bytes), mb(rows, |r| r.on_time));
    let refund = if all > 0.0 && on / all < 0.70 { 10.0 } else { 0.0 };
    ((0.85 * all).min(800.0) - refund).max(0.0)
}

fn check_deal(name: &str, them: &str, cap: u64) {
    let (wasm, deal) = file(name);
    println!("{}", deal.show());
    assert_eq!(deal.world, 2);
    assert_eq!(deal.parties, ["JalebiStreet", them]);
    assert_eq!(deal.links, [("JalebiStreet".to_string(), them.to_string(), "transit".to_string())], "we buy");
    assert_eq!((deal.cap, deal.rounds), (cap, 1));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 850_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
}

fn check_bills(name: &str, them: u32, cap: f64) {
    assert_eq!(pay(name, them, vec![]), [0.0, 0.0], "no readings");
    assert_eq!(pay(name, them, vec![row(US, them, 1, 0, 0, 0)]), [0.0, 0.0], "zero readings");
    assert_eq!(pay(name, them, vec![row(US, them, 1, 0, 300, 300), row(them, US, 3, 0, 400, 50)]), [0.0, 0.0],
        "late and lost are free");
    for class in 1..=4 {
        // 100 on time ours + 60 on time theirs = 160 Mb x $0.85 = $136
        assert_eq!(pay(name, them, vec![row(US, them, class, 100, 30, 10), row(them, US, class, 60, 50, 5)]),
            [136.0, -136.0], "class {class}");
    }
    assert_eq!(pay(name, them, vec![row(them, US, 2, 20_000, 0, 0)]), [cap, -cap], "cap");
    let outage = |what| OutageW { as_id: them, what, start_ms: 0, end_ms: 10000 };
    assert_eq!(pay_with(name, them, vec![], vec![outage(A4_OUT_BORDER), outage(A4_OUT_CROSSING)]), [0.0, 0.0],
        "outage, no traffic");
    assert_eq!(pay_with(name, them, vec![row(US, them, 1, 10, 90, 0)], vec![outage(A4_OUT_BORDER)]), [8.5, -8.5],
        "outage changes nothing but the readings");
    // Many epochs and classes (a full round's worth of rows) run within fuel.
    let many: Vec<ReadingW> = (0..2000).map(|i| ReadingW { epoch: i / 8, ..row(if i % 2 == 0 { US } else { them },
        if i % 2 == 0 { them } else { US }, (i % 4 + 1) as u8, 0, 1, 0) }).collect();
    assert_eq!(pay(name, them, many), [0.0, 0.0], "2000 late rows");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn redbull_file_is_498_on_on_time_mb() {
    check_deal("w2_jal_buys_from_redbull_ontime", "RedBull", 300);
    check_bills("w2_jal_buys_from_redbull_ontime", REDBULL, 300.0);
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn t123455_file_is_434_on_on_time_mb() {
    check_deal("w2_jal_buys_from_123455_ontime", "123455", 800);
    check_bills("w2_jal_buys_from_123455_ontime", T123, 800.0);
}

#[test]
#[ignore = "needs the real readings"]
fn real_rounds_6_to_8_never_bill_more_than_the_old_files() {
    for (name, them, old, label) in [
        ("w2_jal_buys_from_redbull_ontime", REDBULL, bill_498 as fn(&[ReadingW]) -> f64, "#498"),
        ("w2_jal_buys_from_123455_ontime", T123, bill_434, "#434"),
    ] {
        for round in 6..=8 {
            let rows = real(round, them);
            let (all, on) = (mb(&rows, |r| r.bytes), mb(&rows, |r| r.on_time));
            let was = old(&rows);
            let [we, they] = pay(name, them, rows);
            println!("W2 R{round} AS{them}: {all:.1} Mb crossed, {on:.1} on time ({:.1}%); {label} ${was:.2}, new ${we:.2}",
                100.0 * on / all.max(1e-9));
            assert!(we <= was + 0.01 && they == -we && we >= 0.0);
        }
    }
}
