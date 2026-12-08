//! Our W2 transit offer to network ($0.85 for every Mb above 80, two rounds),
//! checked as the built wasm the website gets: the embedded deal and its text,
//! who pays what, and the bill on real readings with network.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_w2_network_file -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

const NETWORK: u32 = 28; // W2 AS ids
const US: u32 = 29;
const MB: u64 = 125_000; // bytes in one Mb
const WASM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/submission/transit_sell/w2_network_buys_from_jal_r8_cap400.wasm");

fn file() -> (Vec<u8>, Deal) {
    let wasm = std::fs::read(WASM).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{WASM}: {e}"));
    (wasm, deal)
}

/// [network pays, we pay] in dollars after the cap.
fn pay(rows: Vec<ReadingW>) -> [f64; 2] {
    let (wasm, deal) = file();
    let input = deal.agreement(&[NETWORK, US]).input(5000, 10000, rows, vec![]);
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
fn embedded_deal_is_85_cents_for_two_rounds_and_its_text_matches() {
    let (wasm, deal) = file();
    println!("{}", deal.show());
    assert_eq!(deal.world, 2);
    assert_eq!(deal.parties, ["network", "JalebiStreet"]);
    assert_eq!(deal.links, [("network".to_string(), "JalebiStreet".to_string(), "transit".to_string())], "they buy");
    assert_eq!((deal.cap, deal.rounds), (400, 2));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 850_000), ("free_mb", 80_000_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
    let text = deal.reads.join(" ");
    for stated in ["first 80 Mb a round are free", "$0.85 for every Mb that crosses between them, in either direction", "At most $400 a round", "29 of the 30 other networks", "Routes can change"] {
        assert!(text.contains(stated), "{stated:?} missing from: {text}");
    }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn bills_every_mb_above_80_both_ways_up_to_the_cap_and_never_pays_network() {
    for class in 1..=4 {
        assert_eq!(pay(vec![row(NETWORK, US, class, 100, 30, 40), row(US, NETWORK, class, 5, 3, 2)]), [85.0, -85.0], "180 Mb");
    }
    assert_eq!(pay(vec![]), [0.0, 0.0]);
    assert_eq!(pay(vec![row(NETWORK, US, 2, 80, 0, 0)]), [0.0, 0.0], "the free allowance");
    assert_eq!(pay(vec![row(US, NETWORK, 2, 1000, 0, 0)]), [400.0, -400.0], "cap");
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn plain_peering_volume_in_rounds_6_and_7_bills_nothing() {
    for round in [6, 7] {
        let path = format!("{}/runs/readings-w2-r{round}.csv", env!("CARGO_MANIFEST_DIR"));
        let csv = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let rows: Vec<ReadingW> = csv.lines().skip(1).filter_map(|line| {
            let f: Vec<&str> = line.split(',').collect();
            let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
            if !matches!((from, to), (NETWORK, US) | (US, NETWORK)) { return None; }
            let n = |i: usize| f[i].parse::<u64>().unwrap();
            Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9),
                on_time: n(10), late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
        }).collect();
        let mb = rows.iter().map(|r| r.bytes as f64).sum::<f64>() / MB as f64;
        println!("Round {round}: {mb:.1} Mb");
        assert!((30.0..45.0).contains(&mb));
        assert_eq!(pay(rows), [0.0, 0.0]);
    }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn the_selling_points_in_the_text_match_the_bill_and_leave_out_world_1() {
    let text = file().1.reads.join(" ");
    // $1.50 = rules.json tier1_fee_per_mb. The last billed Mb costs $0.85, the free ones $0.
    assert!(text.contains("43% below the Tier-1 price of $1.50 per Mb"), "{text}");
    assert!(text.contains("550 Mb in a round costs $399.50 here and $825 on the Tier-1"), "{text}");
    let bill = |mb| pay(vec![row(NETWORK, US, 2, mb, 0, 0)])[0];
    assert_eq!((100.0 * (1.0 - (bill(200) - bill(199)) / 1.50)).round(), 43.0);
    assert_eq!((bill(550), 550.0 * 1.50), (399.5, 825.0));
    assert!(text.contains("past about 551 Mb"), "{text}");
    assert!(bill(550) < 400.0 && bill(551) == 400.0 && bill(2000) == 400.0);
    assert!(!text.contains("World 1") && !text.contains("W1"), "{text}");
}
