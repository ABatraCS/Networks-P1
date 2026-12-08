//! Our W1 counteroffer to Network Champions (replaces #1139), checked as the
//! built wasm the website gets: the embedded deal, and its bill on our real
//! Round 6 readings with Network Champions (AS27).
//!
//!     cargo test --offline --locked --release --features wasm --test a4_nch_tiered_file -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

const US: u32 = 5; // W1 AS ids
const NCH: u32 = 27;
const MB: f64 = 125_000.0; // bytes in one Mb
const WASM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/agreements/nch_transit/w1_jal_buys_from_nch_tiered.wasm");

fn file() -> (Vec<u8>, Deal) {
    let wasm = std::fs::read(WASM).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    (wasm, deal)
}

/// [we pay, Network Champions pays] in dollars after the cap.
fn pay(wasm: &[u8], deal: &Deal, rows: Vec<ReadingW>) -> [f64; 2] {
    let input = deal.agreement(&[US, NCH]).input(5000, 10000, rows, vec![]);
    let (paid, _) = settle::settle(wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn round_6_rows() -> Vec<ReadingW> {
    let csv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/runs/readings-w1-r6.csv")).expect("readings-w1-r6.csv");
    csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !matches!((from, to), (US, NCH) | (NCH, US)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect()
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn embedded_deal_is_the_tiered_counteroffer() {
    let (wasm, deal) = file();
    println!("{}", deal.show());
    assert_eq!(deal.world, 1);
    assert_eq!(deal.parties, ["JalebiStreet", "Network Champions"]);
    assert_eq!(deal.links, [("JalebiStreet".to_string(), "Network Champions".to_string(), "transit".to_string())], "we buy");
    assert_eq!((deal.cap, deal.rounds), (600, 3));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("base_price", 800_000), ("base_mb", 300_000_000), ("above_price", 400_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn round_6_readings_bill_about_381_dollars_instead_of_523() {
    let (wasm, deal) = file();
    let rows = round_6_rows();
    let on_time_mb = rows.iter().map(|r| r.on_time as f64).sum::<f64>() / MB;
    // #1139 billed $522.56 at $0.80 per on-time Mb in Round 6: the same readings basis.
    assert!((0.80 * on_time_mb - 522.56).abs() < 0.05, "on-time Mb {on_time_mb:.2} does not match #1139's R6 bill");
    let expected = 0.80 * on_time_mb.min(300.0) + 0.40 * (on_time_mb - 300.0).max(0.0);
    let [we_pay, nch_pays] = pay(&wasm, &deal, rows);
    println!("R6: {on_time_mb:.2} on-time Mb; we pay ${we_pay:.2} (terms say ${expected:.2}; #1139 billed $522.56)");
    assert!((we_pay - expected).abs() < 0.01 && nch_pays <= 0.0);
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn cap_holds_at_600_dollars() {
    let (wasm, deal) = file();
    let big = (2_000.0 * MB) as u64; // 2,000 on-time Mb would bill $940 uncapped
    let rows = vec![ReadingW { from: US, to: NCH, epoch: 0, class: 1, bytes: big, on_time: big, ..Default::default() }];
    assert_eq!(pay(&wasm, &deal, rows)[0], 600.0);
}
