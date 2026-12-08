//! 123455's W3 file #2021 (received, not ours), checked before we sign it: the
//! embedded deal, its bill against its own words on random readings over
//! renewal rounds (state carried), that it never bills more than #1544, and
//! its bill on real readings. Checks the downloaded wasm, not the attached
//! source; check its sha256 against the read API first (396406f7…, as_of
//! 2026-12-07T23:09:58Z).
//!
//!     A4_RECEIVED_WASM=/path/to/2021.wasm \
//!       cargo test --offline --locked --release --features wasm --test a4_received_2021 -- --ignored --nocapture --test-threads 1
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::{OutageW, ReadingW};

const THEM: u32 = 3; // W3 AS ids
const US: u32 = 13;
const CAP: f64 = 800.0;

fn received() -> (Vec<u8>, Deal) {
    let path = std::env::var("A4_RECEIVED_WASM").expect("set A4_RECEIVED_WASM to the downloaded #2021 wasm");
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

/// [123455 pays, we pay] in dollars after the cap, and the state for the next round.
fn pay(wasm: &[u8], deal: &Deal, rounds_run: u32, state: &[u8], rows: Vec<ReadingW>, outages: Vec<OutageW>) -> ([f64; 2], Vec<u8>) {
    let mut agreement = deal.agreement(&[THEM, US]);
    agreement.rounds_run = rounds_run;
    agreement.state = state.iter().map(|b| format!("{b:02x}")).collect();
    let input = agreement.input(5000, 10000, rows, outages);
    let (paid, next) = settle::settle(wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("settle failed (round {rounds_run}): {e}"));
    ([paid[0], paid[1]], next)
}

fn bill(bytes: u64) -> f64 { (0.85 * (bytes as f64 * 8e-6 - 100.0).max(0.0)).min(CAP) }

/// Its own words: what we send counts when on time, what they send counts as it crosses.
fn bill_2021(rows: &[ReadingW]) -> f64 {
    bill(rows.iter().map(|r| if r.from == US { r.on_time } else { r.bytes }).sum())
}

/// #1544: every byte either way.
fn bill_1544(rows: &[ReadingW]) -> f64 { bill(rows.iter().map(|r| r.bytes).sum()) }

fn real(round: u32) -> Vec<ReadingW> {
    let path = format!("{}/runs/readings-w3-r{round}.csv", env!("CARGO_MANIFEST_DIR"));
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

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #2021 wasm); run with --ignored"]
fn embedded_deal_matches_the_website() {
    let (wasm, deal) = received();
    println!("{}", deal.show());
    assert_eq!(deal.world, 3);
    assert_eq!(deal.parties, ["123", "JAL"]);
    assert_eq!(deal.links, [("JAL".to_string(), "123".to_string(), "transit".to_string())], "we buy");
    assert_eq!((deal.cap, deal.rounds), (800, 2));
    let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
    assert_eq!(terms, [("price", 850_000), ("free_mb", 100_000_000)]);
    assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
}

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #2021 wasm); run with --ignored"]
fn bills_what_its_text_says_and_never_more_than_1544() {
    let (wasm, deal) = received();
    let mut seed = 0x2021u64; // fixed: the same cases every run
    let mut next_below = |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
    let (mut billed, mut capped) = (0, 0);
    for case in 0..400 {
        let scale = [200_000, 2_000_000, 6_000_000, 40_000_000][case % 4]; // bytes per row and outcome
        let mut state = vec![];
        for round in 0..4u32 {
            let mut rows = vec![];
            for (from, to) in [(US, THEM), (THEM, US)] {
                for epoch in 0..2 {
                    for class in 1u8..=4 {
                        let (on_time, late, lost) = (next_below(scale), next_below(scale), next_below(scale));
                        let returned = next_below(on_time + 1);
                        rows.push(ReadingW { from, to, epoch, class, bytes: on_time + late + lost, on_time, late, lost,
                            returned, returned_on_time: returned / 2 });
                    }
                }
            }
            let outages = if next_below(2) == 0 { vec![] } else {
                vec![OutageW { as_id: [US, THEM][next_below(2) as usize], what: next_below(3) as u8, start_ms: 1000, end_ms: 9000 }]
            };
            let (want, old) = (bill_2021(&rows), bill_1544(&rows));
            let ([they, we], next) = pay(&wasm, &deal, round, &state, rows, outages);
            assert!((we - want).abs() < 0.01 && (they + we).abs() < 1e-6, "case {case} round {round}: we pay {we}, its text says {want}");
            assert!(we <= old + 0.01, "case {case} round {round}: {we} is more than #1544's {old}");
            billed += (we > 0.0) as u32;
            capped += (we >= CAP - 0.01) as u32;
            state = next;
        }
    }
    println!("1600 rounds: {billed} with a bill, {capped} at the cap");
    assert!(billed > 100 && billed < 1600 && capped > 0, "cases should cover free, billed and capped rounds");
}

#[test]
#[ignore = "needs A4_RECEIVED_WASM (the downloaded #2021 wasm); run with --ignored"]
fn saves_about_five_dollars_on_round_7_and_nothing_before() {
    let (wasm, deal) = received();
    for (round, new, old) in [(5, 0.0, 0.0), (6, 0.0, 0.0), (7, 106.488, 111.72)] {
        let rows = real(round);
        let was = bill_1544(&rows);
        let ([_, we], _) = pay(&wasm, &deal, 0, &[], rows, vec![]);
        println!("R{round}: #1544 ${was:.2}, #2021 ${we:.2}");
        assert!((we - new).abs() < 0.01 && (was - old).abs() < 0.01);
    }
}
