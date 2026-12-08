//! Our W1 counter to jknetwork's #1942, checked as the built wasm the website
//! gets: the embedded deal, who pays what, and its bill on real Round 7
//! readings with GPT 1, another IXP 6 buyer on the same microwave.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_jk_counter_file -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

const JK: u32 = 23; // W1 AS ids
const US: u32 = 5;
const GPT1: u32 = 25;
const MB: u64 = 125_000; // bytes in one Mb
const WASM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/submission/transit_sell/w1_jknetwork_buys_from_jal_mw_r8.wasm");

fn file() -> (Vec<u8>, Deal) {
    let wasm = std::fs::read(WASM).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    (wasm, deal)
}

/// [jknetwork pays, we pay] in dollars after the cap.
fn pay(rows: Vec<ReadingW>) -> [f64; 2] {
    let (wasm, deal) = file();
    let input = deal.agreement(&[JK, US]).input(5000, 10000, rows, vec![]);
    let (paid, _) = settle::settle(&wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn row(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, ..Default::default() }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn embedded_deal_is_the_70_cent_counter_with_their_cap() {
    let (wasm, deal) = file();
    println!("{}", deal.show());
    assert_eq!(deal.world, 1);
    assert_eq!(deal.parties, ["jknetwork", "JalebiStreet"]);
    assert_eq!(deal.links, [("jknetwork".to_string(), "JalebiStreet".to_string(), "transit".to_string())], "they buy");
    assert_eq!((deal.cap, deal.rounds), (200, 1));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 700_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn bills_only_on_time_mb_both_ways_up_to_the_cap() {
    for class in 1..=4 {
        assert_eq!(pay(vec![row(JK, US, class, 100, 30, 40), row(US, JK, class, 50, 10, 5)]), [105.0, -105.0]);
    }
    assert_eq!(pay(vec![]), [0.0, 0.0]);
    assert_eq!(pay(vec![row(JK, US, 2, 0, 80, 80)]), [0.0, 0.0], "late and lost are free");
    assert_eq!(pay(vec![row(US, JK, 2, 1000, 0, 0)]), [200.0, -200.0], "cap");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn gpt_1_round_7_volume_bills_about_158_dollars() {
    let csv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/runs/readings-w1-r7.csv")).expect("readings-w1-r7.csv");
    let as_jk = |a: u32| if a == GPT1 { JK } else { a };
    let rows: Vec<ReadingW> = csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !matches!((from, to), (GPT1, US) | (US, GPT1)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from: as_jk(from), to: as_jk(to), epoch: n(4) as u32, class: n(7) as u8, bytes: n(9),
            on_time: n(10), late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect();
    let on_time_mb = rows.iter().map(|r| r.on_time as f64).sum::<f64>() / MB as f64;
    let [jk, us] = pay(rows);
    println!("{on_time_mb:.1} on-time Mb: jknetwork pays {jk}, we pay {us}");
    assert!((jk - 0.70 * on_time_mb).abs() < 0.01 && us == -jk);
    assert!((155.0..162.0).contains(&jk));
}
