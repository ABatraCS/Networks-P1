//! Probe agreement wasms with random readings to see how late and lost traffic
//! is billed. Skipped unless PROBE_JSON names a list of
//! {"id", "wasm", "links": [[x, y, kind]], "terms": [[name, millionths]]}
//! (x, y are party indexes; kind 1 peer, 2 transit, 3 backup).
//!
//! Each of PROBE_ROUNDS (default 30) random rounds (seed PROBE_SEED, default 1)
//! has a random volume, on-time share, class mix and late/lost split, and is
//! settled three ways, caps off:
//! - `actual`: the readings as drawn;
//! - `all_on_time`: the same bytes, every one on time;
//! - `on_time_only`: the late and lost bytes removed.
//! actual == all_on_time: every Mb billed. actual == on_time_only: late/lost
//! free. actual < on_time_only: late/lost Mb cost the payee (per-Mb refund).
//! In between: a fixed refund. Prints one JSON line per file and round, party
//! 0's payment (negative: receives).
//!
//!   PROBE_JSON=probe.json cargo test --release --test a4_refund_probe -- --nocapture

#![cfg(feature = "wasm")]

use competitive_net_sim::a4::settle::{self, SettleLimits};
use switch_program_types::{ReadingW, SettleInput2W};

const MB: u64 = 125_000;
const EPOCHS: u32 = 10;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// xorshift64*: deterministic, no extra crate.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// One random round: readings both ways. For backup, the buyer's traffic is all `returned`.
fn random_round(rng: &mut Rng, backup_buyer: Option<(u32, u32)>) -> Vec<ReadingW> {
    let max_mb = 1.0 + rng.next() * 40.0; // Mb an epoch each way: 10 to 400 Mb a direction a round
    let share = rng.next(); // the round's on-time share, 0 to 1
    let late_part = rng.next(); // how the rest splits between late and lost
    let mut out = Vec::new();
    for (from, to) in [(1u32, 2u32), (2, 1)] {
        for epoch in 0..EPOCHS {
            let class = 1 + (rng.next() * 4.0) as u8;
            let bytes = ((rng.next() * max_mb).max(0.1) * MB as f64) as u64;
            let s = (share + (rng.next() - 0.5) * 0.2).clamp(0.0, 1.0);
            let on_time = (bytes as f64 * s) as u64;
            let late = ((bytes - on_time) as f64 * late_part) as u64;
            let lost = bytes - on_time - late;
            let mut r = ReadingW { from, to, epoch, class, bytes, on_time, late, lost, ..Default::default() };
            if backup_buyer == Some((from, to)) {
                r.returned = bytes;
                r.returned_on_time = on_time;
            }
            out.push(r);
        }
    }
    out
}

fn all_on_time(rs: &[ReadingW]) -> Vec<ReadingW> {
    rs.iter().map(|r| ReadingW { on_time: r.bytes, late: 0, lost: 0, returned_on_time: r.returned, ..*r }).collect()
}

fn on_time_only(rs: &[ReadingW]) -> Vec<ReadingW> {
    rs.iter().map(|r| ReadingW {
        bytes: r.on_time, late: 0, lost: 0,
        returned: if r.returned > 0 { r.returned_on_time } else { 0 },
        ..*r
    }).collect()
}

#[test]
fn probe() {
    let Ok(path) = std::env::var("PROBE_JSON") else { return };
    let rounds: u32 = env("PROBE_ROUNDS", 30);
    let seed: u64 = env("PROBE_SEED", 1);
    let files: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for f in files {
        let wasm = std::fs::read(f["wasm"].as_str().unwrap()).unwrap();
        let links: Vec<(u32, u32, u8)> = f["links"].as_array().unwrap().iter()
            .map(|l| (l[0].as_u64().unwrap() as u32 + 1, l[1].as_u64().unwrap() as u32 + 1, l[2].as_u64().unwrap() as u8))
            .collect();
        let backup_buyer = links.iter().find(|l| l.2 == 3).map(|l| (l.0, l.1));
        let terms: Vec<(String, i64)> = f["terms"].as_array().unwrap().iter()
            .map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_i64().unwrap())).collect();
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for round in 0..rounds {
            let actual = random_round(&mut rng, backup_buyer);
            let pay = |readings: Vec<ReadingW>| {
                let input = SettleInput2W {
                    parties: vec![1, 2], links: links.clone(), terms: terms.clone(), rounds_run: 0, state: vec![],
                    epoch_ms: 5000, round_ms: 5000 * EPOCHS as u64, readings, outages: vec![],
                };
                match settle::settle(&wasm, &input, &[1e9, 1e9], &SettleLimits::default()) {
                    Ok((pay, _)) => serde_json::json!((pay[0] * 100.0).round() / 100.0),
                    Err(e) => serde_json::json!(format!("error: {e}")),
                }
            };
            let sum = |field: fn(&ReadingW) -> u64| actual.iter().map(field).sum::<u64>() as f64 / MB as f64;
            // On-time share of Web and Video one way (cache files bill a fixed volume times it).
            let web_video_share = [(1u32, 2u32), (2, 1)].map(|(a, b)| {
                let (on, all) = actual.iter().filter(|r| r.from == a && r.to == b && r.class <= 2)
                    .fold((0u64, 0u64), |(o, t), r| (o + r.on_time, t + r.bytes));
                if all == 0 { 1.0 } else { (on as f64 / all as f64 * 1000.0).round() / 1000.0 }
            });
            let line = serde_json::json!({
                "id": f["id"], "round": round,
                "mb": (sum(|r| r.bytes) * 10.0).round() / 10.0,
                "on_time_share": (sum(|r| r.on_time) / sum(|r| r.bytes) * 1000.0).round() / 1000.0,
                "web_video_share": web_video_share,
                "actual": pay(actual.clone()),
                "all_on_time": pay(all_on_time(&actual)),
                "on_time_only": pay(on_time_only(&actual)),
            });
            println!("PROBE {line}");
        }
    }
}
