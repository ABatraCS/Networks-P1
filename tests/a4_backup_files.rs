//! The backup files built by examples/agreements/backup_offers/build.py
//! (submission/backup/w*/*.wasm): embedded deal, pay per on-time Mb only,
//! nothing for late or lost Mb, the seller never pays. Checks the built wasm.
//!
//!     python3 examples/agreements/backup_offers/build.py
//!     cargo test --offline --locked --release --features wasm --test a4_backup_files -- --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use std::path::PathBuf;
use switch_program_types::ReadingW;

const US: &str = "JalebiStreet";
const MB: u64 = 125_000; // bytes in one Mb
const SELL: [i64; 4] = [800_000, 800_000, 20_000_000, 5_000_000];
const BUY: [i64; 4] = [600_000, 600_000, 15_000_000, 4_000_000];

/// Carried between the buyer's towns: on-time, late and lost Mb.
fn rd(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, epoch: 0, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, returned: (on_time + late + lost) * MB, returned_on_time: on_time * MB, ..Default::default() }
}

#[test]
fn every_backup_file_pays_on_time_mb_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/backup");
    let mut seen = 0;
    for world in 1..=4u32 {
        let Ok(dir) = std::fs::read_dir(root.join(format!("w{world}"))) else { continue };
        for path in dir.map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "wasm")) {
            let n = path.file_stem().unwrap().to_str().unwrap().to_string();
            let wasm = std::fs::read(&path).unwrap();
            let d = Deal::read(&wasm).unwrap_or_else(|e| panic!("{n}: {e}"));
            let we_buy = n.contains("_jal_buys_from_");
            assert_eq!(d.world, world, "{n}");
            assert_eq!(d.parties.len(), 2, "{n}");
            assert_eq!(d.parties[if we_buy { 0 } else { 1 }], US, "{n}");
            assert_eq!(d.links, [(d.parties[0].clone(), d.parties[1].clone(), "backup".to_string())], "{n}: buyer first");
            // A buyer with a repair crew (estimate line says 1.35 s) has half the cap.
            let crew = d.reads.iter().any(|r| r.starts_with("Estimate") && r.contains("1.35 s"));
            assert_eq!((d.rounds, d.cap), (1, if we_buy { 200 } else if crew { 50 } else { 100 }), "{n}");
            let p: Vec<i64> = d.terms.iter().map(|t| t.3).collect();
            assert_eq!(d.terms.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["price_web", "price_video", "price_calls", "price_trading"], "{n}");
            if we_buy {
                // BUY plus 0, 1 or 2 half-steps toward SELL, the same step for every class.
                let step = (0..=2).find(|s| (0..4).all(|i| p[i] == BUY[i] + (SELL[i] - BUY[i]) * s / 2));
                assert!(step.is_some(), "{n}: prices {p:?}");
            } else {
                assert_eq!(p, SELL, "{n}");
                assert!(d.reads.iter().any(|r| r.starts_with("JalebiStreet has ")), "{n}: states our hardware");
            }
            assert!(!d.reads.iter().any(|r| r.contains("pays") && r.contains("back") && !r.contains("nothing")), "{n}: no refund clause");

            let pay = |rows: Vec<ReadingW>| {
                let input = d.agreement(&[50, 60]).input(5000, 10000, rows, vec![]);
                let (p, _) = settle::settle(&wasm, &input, &[d.cap as f64; 2], &SettleLimits::default()).unwrap_or_else(|e| panic!("{n}: {e}"));
                [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4]
            };
            let price = |c: usize| p[c] as f64 / 1e6;
            // 10 Web, 20 Video, 1 Calls, 1 Trading on time; late and lost Mb beside them change nothing.
            let want = 10.0 * price(0) + 20.0 * price(1) + price(2) + price(3);
            let clean = pay(vec![rd(50, 60, 1, 10, 0, 0), rd(50, 60, 2, 20, 0, 0), rd(50, 60, 3, 1, 0, 0), rd(50, 60, 4, 1, 0, 0)]);
            let dirty = pay(vec![rd(50, 60, 1, 10, 7, 3), rd(50, 60, 2, 20, 9, 9), rd(50, 60, 3, 1, 4, 4), rd(50, 60, 4, 1, 5, 5)]);
            assert!((clean[0] - want).abs() < 1e-3 && (clean[0] + clean[1]).abs() < 1e-6, "{n}: {clean:?} want {want}");
            assert_eq!(clean, dirty, "{n}: late and lost Mb must not change the payment");
            // All late or lost: nobody pays. The seller's own traffic the other way: nobody pays.
            assert_eq!(pay(vec![rd(50, 60, 1, 0, 50, 50), rd(50, 60, 3, 0, 9, 9)]), [0.0, 0.0], "{n}");
            assert_eq!(pay(vec![rd(60, 50, 1, 50, 0, 0), rd(60, 50, 3, 9, 0, 0)]), [0.0, 0.0], "{n}");
            // The cap holds and the seller never pays.
            let big = pay(vec![rd(50, 60, 3, 500, 0, 0)]);
            assert_eq!(big, [d.cap as f64, -(d.cap as f64)], "{n}");
            seen += 1;
        }
    }
    assert!(seen > 0, "no files: run examples/agreements/backup_offers/build.py");
    println!("{seen} backup files checked");
}
