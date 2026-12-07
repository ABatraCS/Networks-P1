//! Run any agreement wasm on one round's real readings for one pair, and print who pays.
//! Used to check a file before it is offered or signed (#1942, the W2 GPT 1 strict file).
//!
//!     A4_WASM=path.wasm A4_CSV=runs/readings-w2-r7.csv A4_IDS=29,1 \
//!       cargo test --offline --locked --release --features wasm --test a4_settle_on_readings -- --ignored --nocapture
//!
//! A4_IDS lists the AS id of each party, in the file's party order.
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::ReadingW;

#[test]
#[ignore = "needs A4_WASM, A4_CSV, A4_IDS"]
fn pays_on_real_readings() {
    let wasm = std::fs::read(std::env::var("A4_WASM").unwrap()).unwrap();
    let deal = Deal::read(&wasm).unwrap();
    println!("{}", deal.show());
    let ids: Vec<u32> = std::env::var("A4_IDS").unwrap().split(',').map(|s| s.parse().unwrap()).collect();
    let csv = std::fs::read_to_string(std::env::var("A4_CSV").unwrap()).unwrap();
    let rows: Vec<ReadingW> = csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !(ids.contains(&from) && ids.contains(&to)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect();
    let mb = |f: &dyn Fn(&ReadingW) -> u64, a: u32, b: u32| rows.iter().filter(|r| r.from == a && r.to == b).map(f).sum::<u64>() as f64 * 8e-6;
    for (a, b) in [(ids[0], ids[1]), (ids[1], ids[0])] {
        println!("AS{a}->AS{b}: {:.1} Mb, on time {:.1}, late {:.1}, lost {:.1}", mb(&|r| r.bytes, a, b), mb(&|r| r.on_time, a, b), mb(&|r| r.late, a, b), mb(&|r| r.lost, a, b));
    }
    let agreement = deal.agreement(&ids);
    let input = agreement.input(5000, 10000, rows, vec![]);
    let (paid, _) = settle::settle(&wasm, &input, &vec![deal.cap as f64; ids.len()], &SettleLimits::default()).expect("settle");
    for (i, p) in paid.iter().enumerate() { println!("{} (AS{}) pays {:.2}", deal.parties[i], ids[i], p); }
}
