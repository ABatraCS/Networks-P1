//! The W1 microwave offers at $0.75 for every Mb, two rounds (Round 8 and 9),
//! checked as the built wasm the website gets: the embedded deal, who pays
//! what, and the bill on real Round 7 readings with GPT 1 and bevo_baddies,
//! the two IXP 6 buyers already on the same microwave.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_mw_75_files -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

const US: u32 = 5; // W1 AS ids
const BUYERS: [(&str, &str, u32); 4] = [
    ("jumbo_comets", "Jumbo Comets", 21),
    ("packet_lanterns", "Packet Lanterns", 22),
    ("dinnyrob19", "dinnyrob19", 24),
    ("lucky_comets", "Lucky Comets", 26),
];
const MB: u64 = 125_000; // bytes in one Mb

fn file(slug: &str) -> (Vec<u8>, Deal) {
    let path = format!("{}/submission/transit_sell/w1_{slug}_buys_from_jal_mw_r8.wasm", env!("CARGO_MANIFEST_DIR"));
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

/// [the buyer pays, we pay] in dollars after the cap.
fn pay(slug: &str, buyer: u32, rows: Vec<ReadingW>) -> [f64; 2] {
    let (wasm, deal) = file(slug);
    let input = deal.agreement(&[buyer, US]).input(5000, 10000, rows, vec![]);
    let (paid, _) = settle::settle(&wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("{slug}: settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn row(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, ..Default::default() }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn embedded_deal_is_75_cents_for_two_rounds_and_its_text_matches() {
    for (slug, team, _) in BUYERS {
        let (wasm, deal) = file(slug);
        println!("{}", deal.show());
        assert_eq!(deal.world, 1);
        assert_eq!(deal.parties, [team, "JalebiStreet"]);
        assert_eq!(deal.links, [(team.to_string(), "JalebiStreet".to_string(), "transit".to_string())], "they buy");
        assert_eq!((deal.cap, deal.rounds), (300, 2));
        let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
        assert_eq!(terms, [("price", 750_000)]);
        assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
        let text = deal.reads.join(" ");
        assert!(text.contains("$0.75 for every Mb that crosses between them, in either direction"), "{text}");
        assert!(text.contains("At most $300 a round") && text.contains("2 rounds"), "{text}");
        assert!(BUYERS.iter().all(|(_, other, _)| *other == team || !text.contains(other)), "names another team: {text}");
    }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn bills_every_mb_both_ways_up_to_the_cap_and_never_pays_the_buyer() {
    for (slug, _, buyer) in BUYERS {
        for class in 1..=4 {
            let rows = vec![row(buyer, US, class, 100, 30, 40), row(US, buyer, class, 20, 5, 5)];
            assert_eq!(pay(slug, buyer, rows), [150.0, -150.0], "200 Mb crossed");
        }
        assert_eq!(pay(slug, buyer, vec![]), [0.0, 0.0]);
        assert_eq!(pay(slug, buyer, vec![row(US, buyer, 2, 1000, 0, 0)]), [300.0, -300.0], "cap");
    }
}

#[test]
#[ignore = "needs the built wasm (gitignored)"]
fn real_round_7_buyers_would_have_paid_about_163_to_201_dollars() {
    let csv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/runs/readings-w1-r7.csv")).expect("readings-w1-r7.csv");
    for (name, real, low, high) in [("GPT 1", 25, 198.0, 204.0), ("bevo_baddies", 28, 160.0, 167.0)] {
        for (slug, _, buyer) in BUYERS {
            let rename = |a: u32| if a == real { buyer } else { a };
            let rows: Vec<ReadingW> = csv.lines().skip(1).filter_map(|line| {
                let f: Vec<&str> = line.split(',').collect();
                let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
                if (from, to) != (real, US) && (from, to) != (US, real) { return None; }
                let n = |i: usize| f[i].parse::<u64>().unwrap();
                Some(ReadingW { from: rename(from), to: rename(to), epoch: n(4) as u32, class: n(7) as u8, bytes: n(9),
                    on_time: n(10), late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
            }).collect();
            let mb = rows.iter().map(|r| r.bytes as f64).sum::<f64>() / MB as f64;
            let [they, we] = pay(slug, buyer, rows);
            println!("{slug} at {name}'s Round 7 volume, {mb:.1} Mb: pays ${they:.2}");
            assert!((they - 0.75 * mb).abs() < 0.01 && we == -they && (low..high).contains(&they));
        }
    }
}
