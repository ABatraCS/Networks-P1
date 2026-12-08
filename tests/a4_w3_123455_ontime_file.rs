//! Our W3 replacement for #1544 (we buy transit from 123455), checked as the
//! built wasm the website gets: the embedded deal, what it bills, and its bill
//! on the real readings of Rounds 6 and 7 against #1544's.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_w3_123455_ontime_file -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

const US: u32 = 13; // W3 AS ids
const THEM: u32 = 3;
const MB: u64 = 125_000; // bytes in one Mb
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn file() -> (Vec<u8>, Deal) {
    let path = format!("{ROOT}/submission/transit_buy/w3_jal_buys_from_123455_ontime.wasm");
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

/// [we pay, 123455 pays] in dollars after the cap.
fn pay(rows: Vec<ReadingW>) -> [f64; 2] {
    let (wasm, deal) = file();
    let input = deal.agreement(&[US, THEM]).input(5000, 10000, rows, vec![]);
    let (paid, _) = settle::settle(&wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn row(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, ..Default::default() }
}

fn real(round: u32) -> Vec<ReadingW> {
    let path = format!("{ROOT}/runs/readings-w3-r{round}.csv");
    let csv = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !matches!((from, to), (US, THEM) | (THEM, US)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect()
}

/// #1544: $0.85 per Mb crossed, every byte, above 100 Mb.
fn bill_1544(rows: &[ReadingW]) -> f64 {
    0.85 * (rows.iter().map(|r| r.bytes).sum::<u64>() as f64 / MB as f64 - 100.0).max(0.0)
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn embedded_deal_is_1544_on_on_time_mb() {
    let (wasm, deal) = file();
    println!("{}", deal.show());
    assert_eq!(deal.world, 3);
    assert_eq!(deal.parties, ["JalebiStreet", "123455"]);
    assert_eq!(deal.links, [("JalebiStreet".to_string(), "123455".to_string(), "transit".to_string())], "we buy");
    assert_eq!((deal.cap, deal.rounds), (800, 1));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 850_000), ("free_mb", 100_000_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn bills_only_on_time_mb_above_the_free_100() {
    assert_eq!(pay(vec![]), [0.0, 0.0]);
    assert_eq!(pay(vec![row(US, THEM, 1, 60, 0, 0), row(THEM, US, 2, 40, 500, 500)]), [0.0, 0.0], "free 100, late and lost don't count");
    for class in 1..=4 {
        assert_eq!(pay(vec![row(US, THEM, class, 120, 30, 10), row(THEM, US, class, 80, 50, 0)]), [85.0, -85.0]);
    }
    assert_eq!(pay(vec![row(THEM, US, 2, 5000, 0, 0)]), [800.0, -800.0], "cap");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn round_7_bills_about_62_dollars_instead_of_112_and_round_6_nothing() {
    for (round, new, old) in [(6, 0.0, 0.0), (7, 62.0, 111.72)] {
        let rows = real(round);
        let was = bill_1544(&rows);
        let [we, they] = pay(rows);
        println!("R{round}: #1544 ${was:.2}, this file ${we:.2}");
        assert!((was - old).abs() < 0.01 && (we - new).abs() < 1.0 && they == -we);
    }
}
