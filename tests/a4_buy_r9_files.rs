//! Our Round 9 on-time transit buys (submission/buy-r9/, 7 sellers; the 4 dropped W3 files are in dropped/), checked as the built wasm
//! the website gets: the embedded deal, the bill ($0.50 per on-time Mb either way), the refund
//! ($0.50 per late or lost Mb in our direction; seller pays us if it exceeds the bill), the cap ($150 small sellers, $300 others)
//! cap both ways, and the bill each would have made on the real Round 8 readings.
//!
//!     cargo test --offline --locked --release --features wasm --test a4_buy_r9_files -- --ignored --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use switch_program_types::{OutageW, ReadingW, A4_OUT_BORDER};

const MB: u64 = 125_000; // bytes in one Mb

/// [user] free on-time Mb per round by sector distance: adjacent 140, non-adjacent 30.
fn free(name: &str) -> u64 {
    if ["w1_jal_buys_from_jumbo_comets", "w2_jal_buys_from_123455", "w2_jal_buys_from_redbull"].contains(&name) { 30 } else { 140 }
}

/// [user] W2 123455 and RedBull keep their old $0.85; the rest $0.50.
fn price(name: &str) -> f64 { if ["w2_jal_buys_from_123455", "w2_jal_buys_from_redbull"].contains(&name) { 0.85 } else { 0.50 } }

/// [user] cache access folded into the transit file: cap on the cache charge (0 = none).
fn cache_cap(name: &str) -> f64 { match name { "w3_jal_buys_from_spatulameow" => 90.0, "w4_jal_buys_from_bmobile" => 85.0, _ => 0.0 } }

/// [user] spatulameow refund $0.25 per late/lost Mb; the rest $0.50.
fn refund(name: &str) -> f64 { if name == "w3_jal_buys_from_spatulameow" { 0.25 } else { 0.50 } }

/// [user] smaller sellers get a $150 cap, the rest $300.
fn cap(name: &str) -> f64 {
    if ["w1_jal_buys_from_jumbo_comets", "w2_jal_buys_from_redbull", "w4_jal_buys_from_bmobile"].contains(&name) { 150.0 } else { 300.0 }
}
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// (world, our AS, seller AS, seller team, file stem)
const FILES: [(u32, u32, u32, &str, &str); 7] = [
    (1, 5, 21, "Jumbo Comets", "w1_jal_buys_from_jumbo_comets"),
    (1, 5, 9, "Claude 2", "w1_jal_buys_from_claude_2"),
    (1, 5, 10, "LAN Lords", "w1_jal_buys_from_lan_lords"),
    (2, 29, 19, "123455", "w2_jal_buys_from_123455"),
    (2, 29, 14, "RedBull", "w2_jal_buys_from_redbull"),
    (3, 13, 19, "spatulameow", "w3_jal_buys_from_spatulameow"),
    (4, 13, 10, "Bmobile", "w4_jal_buys_from_bmobile"),
];

fn file(name: &str) -> (Vec<u8>, Deal) {
    let path = format!("{ROOT}/submission/buy-r9/{name}.wasm");
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{path}: {e}"));
    (wasm, deal)
}

/// [we pay, they pay] in dollars after the cap.
fn pay_with(name: &str, us: u32, them: u32, rows: Vec<ReadingW>, outages: Vec<OutageW>) -> [f64; 2] {
    let (wasm, deal) = file(name);
    let input = deal.agreement(&[us, them]).input(5000, 10000, rows, outages);
    let (paid, _) = settle::settle(&wasm, &input, &[deal.cap as f64; 2], &SettleLimits::default())
        .unwrap_or_else(|e| panic!("{name}: settle failed: {e}"));
    [(paid[0] * 1e4).round() / 1e4, (paid[1] * 1e4).round() / 1e4]
}

fn row(from: u32, to: u32, class: u8, on_time: u64, late: u64, lost: u64) -> ReadingW {
    ReadingW { from, to, class, bytes: (on_time + late + lost) * MB, on_time: on_time * MB, late: late * MB,
        lost: lost * MB, ..Default::default() }
}

fn real(world: u32, round: u32, us: u32, them: u32) -> Vec<ReadingW> {
    let path = format!("{ROOT}/runs/readings-w{world}-r{round}.csv");
    let csv = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    csv.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split(',').collect();
        let (from, to): (u32, u32) = (f[0].parse().ok()?, f[2].parse().ok()?);
        if !((from, to) == (us, them) || (from, to) == (them, us)) { return None; }
        let n = |i: usize| f[i].parse::<u64>().unwrap();
        Some(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10),
            late: n(11), lost: n(12), returned: n(13), returned_on_time: n(14) })
    }).collect()
}

fn mb(rows: &[ReadingW], f: impl Fn(&ReadingW) -> u64) -> f64 {
    rows.iter().map(f).sum::<u64>() as f64 / MB as f64
}

#[test]
#[ignore = "needs the built wasm"]
fn deals_are_as_agreed() {
    for (world, _, _, them, name) in FILES {
        let (wasm, deal) = file(name);
        assert_eq!(deal.world, world, "{name}");
        assert_eq!(deal.parties, ["JalebiStreet", them], "{name}");
        assert_eq!(deal.links, [("JalebiStreet".to_string(), them.to_string(), "transit".to_string())], "{name}: we buy");
        assert_eq!((deal.cap as f64, deal.rounds), (cap(name), 1), "{name}");
        let terms: Vec<(&str, i64)> = deal.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
        let mut want = vec![("price", (price(name) * 1e6).round() as i64), ("free", free(name) as i64 * 1_000_000), ("refund", (refund(name) * 1e6).round() as i64)];
        if cache_cap(name) > 0.0 { want.extend([("cache_price", 750_000), ("cache_mb", 120_000_000)]); }
        assert_eq!(terms, want, "{name}");
        assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &wasm).unwrap().imports().count(), 0, "imports");
    }
}

#[test]
#[ignore = "needs the built wasm"]
fn bills_refund_and_cap() {
    for (_, us, them, _, name) in FILES {
        let pay0 = |rows: Vec<ReadingW>| pay_with(name, us, them, rows, vec![]);
        if cache_cap(name) > 0.0 {
            // Their traffic only: no cache charge, transit as usual.
            assert_eq!(pay0(vec![row(them, us, 3, free(name) + 10, 0, 0)]), [5.0, -5.0], "{name}: transit only");
            // Our Web 100% on time: cache charge 120 x $0.75 = $90, capped; inside the allowance, so the seller pays it.
            assert_eq!(pay0(vec![row(us, them, 1, 50, 0, 0)]), [-cache_cap(name), cache_cap(name)], "{name}: cache full");
            // Our Web half on time: $45 cache charge, plus $0.50 x 50 late refund = $70 to us.
            let r = 45.0 + 50.0 * refund(name);
            assert_eq!(pay0(vec![row(us, them, 1, 50, 50, 0)]), [-r, r], "{name}: cache half");
            continue;
        }
        if price(name) != 0.50 {
            // $0.85 file: allowance, price past it, refund at $0.50, cap.
            assert_eq!(pay0(vec![row(them, us, 3, free(name), 0, 0)]), [0.0, 0.0], "{name}: free allowance");
            assert_eq!(pay0(vec![row(them, us, 3, free(name) + 10, 0, 0)]), [8.5, -8.5], "{name}: past the allowance");
            assert_eq!(pay0(vec![row(us, them, 1, 20, 0, 10)]), [-5.0, 5.0], "{name}: refund inside allowance");
            assert_eq!(pay0(vec![row(them, us, 2, 20_000, 0, 0)]), [cap(name), -cap(name)], "{name}: cap");
            continue;
        }
        // The free allowance: exactly `free` on-time Mb costs nothing; 10 more cost $5.
        assert_eq!(pay0(vec![row(them, us, 3, free(name), 0, 0)]), [0.0, 0.0], "{name}: free allowance");
        assert_eq!(pay0(vec![row(them, us, 3, free(name) + 10, 0, 0)]), [5.0, -5.0], "{name}: past the allowance");
        // [user] the late/lost refund still applies inside the free allowance.
        assert_eq!(pay0(vec![row(us, them, 1, 20, 0, 10)]), [-5.0, 5.0], "{name}: refund inside allowance");
        // Below, a filler row uses up the allowance so the rest bills as without it.
        let pay = |mut rows: Vec<ReadingW>| { if !rows.is_empty() { rows.push(ReadingW { epoch: 1, ..row(them, us, 3, free(name), 0, 0) }); } pay_with(name, us, them, rows, vec![]) };
        assert_eq!(pay0(vec![]), [0.0, 0.0], "{name}: no readings");
        assert_eq!(pay0(vec![row(us, them, 1, 0, 0, 0)]), [0.0, 0.0], "{name}: zero readings");
        // Bill: on-time Mb both ways x $0.50; late and lost free. Ours 5 Mb late/lost: $2.50 back.
        for class in 1..=4 {
            assert_eq!(pay(vec![row(us, them, class, 95, 3, 2), row(them, us, class, 60, 50, 5)]),
                [75.0, -75.0], "{name}: class {class}");
        }
        // Refund is $0.50 per late or lost Mb of ours, no threshold.
        assert_eq!(pay(vec![row(us, them, 1, 90, 10, 0), row(them, us, 1, 100, 0, 0)]), [90.0, -90.0], "{name}: 90%");
        assert_eq!(pay(vec![row(us, them, 1, 89, 6, 5), row(them, us, 1, 101, 0, 0)]), [89.5, -89.5], "{name}: 89%");
        // Their direction late does not trigger the refund (only ours counts).
        assert_eq!(pay(vec![row(us, them, 1, 100, 0, 0), row(them, us, 1, 0, 100, 0)]), [50.0, -50.0], "{name}: theirs late");
        // Refund larger than the bill: the seller pays us the difference.
        assert_eq!(pay(vec![row(us, them, 1, 20, 80, 0)]), [-30.0, 30.0], "{name}: seller pays");
        assert_eq!(pay(vec![row(us, them, 1, 0, 0, 100)]), [-50.0, 50.0], "{name}: all lost");
        // The only way we receive money is the refund: with none of ours late or lost we never receive.
        assert_eq!(pay(vec![row(them, us, 2, 0, 1000, 1000)]), [0.0, 0.0], "{name}: only their late traffic");
        // Cap $300 both ways (bill 20000 Mb x $0.50 = $10000; with refund still capped).
        assert_eq!(pay(vec![row(them, us, 2, 20_000, 0, 0)]), [cap(name), -cap(name)], "{name}: cap");
        assert_eq!(pay(vec![row(us, them, 2, 1_000, 9_000, 0)]), [-cap(name), cap(name)], "{name}: cap with refund");
        // Outage alone changes nothing.
        let outage = OutageW { as_id: them, what: A4_OUT_BORDER, start_ms: 0, end_ms: 10000 };
        assert_eq!(pay_with(name, us, them, vec![row(us, them, 1, 100, 0, 0), ReadingW { epoch: 1, ..row(them, us, 3, free(name), 0, 0) }], vec![outage]), [50.0, -50.0], "{name}: outage");
        // A full round's worth of rows runs within fuel.
        let many: Vec<ReadingW> = (0..2000).map(|i| ReadingW { epoch: i / 8, ..row(if i % 2 == 0 { us } else { them },
            if i % 2 == 0 { them } else { us }, (i % 4 + 1) as u8, 1, 0, 0) }).collect();
        assert_eq!(pay(many), [1000.0 * 0.5, -500.0].map(|x: f64| x.clamp(-cap(name), cap(name))), "{name}: 2000 rows");
    }
}

#[test]
#[ignore = "needs the real readings"]
fn round_8_would_have_billed() {
    for (world, us, them, team, name) in FILES {
        let rows = real(world, 8, us, them);
        let ours: Vec<ReadingW> = rows.iter().copied().filter(|r| r.from == us).collect();
        let (all, on) = (mb(&rows, |r| r.bytes), mb(&rows, |r| r.on_time));
        let (o_all, o_on) = (mb(&ours, |r| r.bytes), mb(&ours, |r| r.on_time));
        let [we, they] = pay_with(name, us, them, rows, vec![]);
        println!("R8W{world} {team} (AS{them}): {all:.1} Mb crossed, {on:.1} on time; ours {o_all:.1} Mb, {:.1}% on time; we pay ${we:.2}",
            100.0 * o_on / o_all.max(1e-9));
        assert_eq!(they, -we);
        let expect = {
            let mut b = price(name) * (on - free(name) as f64).max(0.0);
            b -= refund(name) * mb(&ours, |r| r.late + r.lost);
            let web: Vec<&ReadingW> = ours.iter().filter(|r| r.class == 1 || r.class == 2).collect();
            let (sent, son) = (web.iter().map(|r| r.bytes).sum::<u64>() as f64, web.iter().map(|r| r.on_time.min(r.bytes)).sum::<u64>() as f64);
            if cache_cap(name) > 0.0 && sent > 0.0 { b -= (0.75 * 120.0 * son / sent).min(cache_cap(name)); }
            b.clamp(-cap(name), cap(name))
        };
        assert!((we - expect).abs() < 0.01, "{name}: {we} vs {expect}");
    }
}
