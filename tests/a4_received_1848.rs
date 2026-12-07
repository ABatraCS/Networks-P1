//! GPT 1's W1 file #1848 (received, not ours), checked before we sign it:
//! the embedded deal, "JalebiStreet never pays", $0.50 per on-time Mb with a
//! $100 cap over several renewal rounds (state carried), and its bill on real
//! readings. Checks the downloaded wasm, not the attached source; check its
//! sha256 against the read API first (e947888e…, as_of 2026-12-05T02:37:18Z).
//!
//!     A4_RECEIVED_WASM=/path/to/1848.wasm \
//!       cargo test --offline --locked --release --features wasm --test a4_received_1848 -- --ignored --nocapture --test-threads 1
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::{OutageW, ReadingW};

const GPT1: u32 = 25; // W1 AS ids
const US: u32 = 5;
const MB: u64 = 125_000; // bytes in one Mb
const PRICE: f64 = 0.50;
const CAP: f64 = 100.0;

fn received() -> (Vec<u8>, Deal) {
    let path = std::env::var("A4_RECEIVED_WASM").expect("set A4_RECEIVED_WASM to the downloaded #1848 wasm");
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }

/// [GPT 1 pays, JalebiStreet pays] in dollars after the cap, and the state for the next round.
fn pay(wasm: &[u8], deal: &Deal, rounds_run: u32, state: &[u8], rows: Vec<ReadingW>, outages: Vec<OutageW>) -> ([f64; 2], Vec<u8>) {
    let mut agreement = deal.agreement(&[GPT1, US]);
    agreement.rounds_run = rounds_run;
    agreement.state = hex(state);
    let input = agreement.input(5000, 10000, rows, outages);
    let (paid, next) = settle::settle(wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("settle failed (round {rounds_run}): {e}"));
    ([(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4], next)
}

fn rd(from: u32, to: u32, epoch: u32, class: u8, on_time_mb: u64, late_mb: u64, lost_mb: u64) -> ReadingW {
    ReadingW { from, to, epoch, class, bytes: (on_time_mb + late_mb + lost_mb) * MB, on_time: on_time_mb * MB,
        late: late_mb * MB, lost: lost_mb * MB, ..Default::default() }
}

/// What the file says it bills: $0.50 per on-time Mb in either direction, at most $100.
fn expected(rows: &[ReadingW]) -> f64 {
    (PRICE * rows.iter().map(|r| r.on_time as f64 / MB as f64).sum::<f64>()).min(CAP)
}

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #1848 wasm); run with --ignored"]
fn embedded_deal_matches_the_website() {
    let (wasm, deal) = received();
    println!("{}", deal.show());
    assert_eq!(deal.abi, 2);
    assert_eq!(deal.world, 1);
    assert_eq!(deal.parties, ["GPT 1", "JalebiStreet"]);
    assert_eq!(deal.links, [("GPT 1".to_string(), "JalebiStreet".to_string(), "transit".to_string())], "GPT 1 buys from us");
    assert_eq!(deal.cap, 100);
    assert_eq!(deal.rounds, 1);
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 500_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
    assert_eq!(settle::abi(&wasm).unwrap(), 2);
}

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #1848 wasm); run with --ignored"]
fn jalebistreet_never_pays_and_bill_is_half_a_dollar_per_on_time_mb_every_round() {
    let (wasm, deal) = received();
    let volumes: [(u64, u64, u64); 4] = [(0, 0, 0), (60, 0, 0), (40, 30, 20), (400, 50, 50)];
    let outages: [Vec<OutageW>; 3] = [vec![],
        vec![OutageW { as_id: GPT1, what: 2, start_ms: 0, end_ms: 10_000 }],
        vec![OutageW { as_id: US, what: 1, start_ms: 6_000, end_ms: 7_000 }]];
    let mut mismatches = vec![];
    for (o, out) in outages.iter().enumerate() {
        for &(a_on, a_late, a_lost) in &volumes {
            for &(b_on, b_late, b_lost) in &volumes {
                for class in 1u8..=4 {
                    // Five renewal rounds in a row, state carried as the game does.
                    let mut state = vec![];
                    for round in 0..5u32 {
                        let rows = vec![rd(GPT1, US, 0, class, a_on, a_late, a_lost), rd(GPT1, US, 1, class, a_on / 2, 0, 0),
                                        rd(US, GPT1, 0, class, b_on, b_late, b_lost), rd(US, GPT1, 1, class, b_on / 2, 0, 0)];
                        let want = expected(&rows);
                        let ([gpt1, us], next) = pay(&wasm, &deal, round, &state, rows, out.clone());
                        assert!(us <= 0.0 && gpt1 >= 0.0 && gpt1 <= CAP + 1e-6, "round {round}: GPT 1 {gpt1}, us {us}");
                        if (gpt1 - want).abs() > 0.01 {
                            mismatches.push(format!("round {round} class {class} outage {o} gpt1->us {a_on}/{a_late}/{a_lost} us->gpt1 {b_on}/{b_late}/{b_lost}: paid {gpt1}, terms say {want}"));
                        }
                        state = next;
                    }
                }
            }
        }
    }
    for m in mismatches.iter().take(20) { println!("{m}"); }
    assert!(mismatches.is_empty(), "{} cases differ from $0.50 x on-time Mb (cap $100)", mismatches.len());
}

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #1848 wasm); run with --ignored"]
fn bills_real_round_6_volumes() {
    // Our W4 Round 6 readings with GPT 1 (W4 AS17, us AS13), renumbered to W1 ids: a real volume and mix.
    let (wasm, deal) = received();
    let csv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/runs/readings-w4-r6.csv")).expect("readings-w4-r6.csv");
    let w1 = |a: u32| match a { 17 => GPT1, 13 => US, _ => a };
    let rows: Vec<ReadingW> = csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !matches!((from, to), (17, 13) | (13, 17)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from: w1(from), to: w1(to), epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect();
    assert!(!rows.is_empty(), "no GPT 1 rows");
    let mut state = vec![];
    for round in 0..3u32 {
        let ([gpt1, us], next) = pay(&wasm, &deal, round, &state, rows.clone(), vec![]);
        println!("round {round}: GPT 1 pays {gpt1}, we pay {us}; terms say {:.4}", expected(&rows));
        assert!(us <= 0.0 && (gpt1 - expected(&rows)).abs() < 0.01, "round {round}");
        state = next;
    }
}

