//! Probe agreement wasms with synthetic readings to see how late and lost
//! traffic is billed. Skipped unless PROBE_JSON names a list of
//! {"id", "wasm", "links": [[x, y, kind]], "terms": [[name, millionths]]}
//! (x, y are party indexes; kind 1 peer, 2 transit, 3 backup). Prints one
//! JSON line per file: party 0's payment (negative: receives) per scenario.
//!
//!   PROBE_JSON=probe.json cargo test --release --test a4_refund_probe -- --nocapture

#![cfg(feature = "wasm")]

use competitive_net_sim::a4::settle::{self, SettleLimits};
use switch_program_types::{ReadingW, SettleInput2W};

const MB: u64 = 125_000;
const EPOCHS: u32 = 10;
// Mb an epoch each way (default 100, so 1000 Mb a direction: above any free allowance we sell).
// Lower it with PROBE_MB_PER_EPOCH when a file caps its own payment.
fn mb_per_epoch() -> u64 { std::env::var("PROBE_MB_PER_EPOCH").ok().and_then(|v| v.parse().ok()).unwrap_or(100) }

/// Readings both ways, class 1 (Web). `late` and `lost` are the fractions of
/// each epoch's Mb; for backup the buyer's traffic is all `returned`.
fn readings(backup_buyer: Option<(u32, u32)>, late: f64, lost: f64) -> Vec<ReadingW> {
    let mut out = Vec::new();
    for (from, to) in [(1u32, 2u32), (2, 1)] {
        for epoch in 0..EPOCHS {
            let bytes = mb_per_epoch() * MB;
            let late_b = (bytes as f64 * late) as u64;
            let lost_b = (bytes as f64 * lost) as u64;
            let on_time = bytes - late_b - lost_b;
            let mut r = ReadingW { from, to, epoch, class: 1, bytes, on_time, late: late_b, lost: lost_b, ..Default::default() };
            if backup_buyer == Some((from, to)) {
                r.returned = bytes;
                r.returned_on_time = on_time;
            }
            out.push(r);
        }
    }
    out
}

#[test]
fn probe() {
    let Ok(path) = std::env::var("PROBE_JSON") else { return };
    let files: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for f in files {
        let wasm = std::fs::read(f["wasm"].as_str().unwrap()).unwrap();
        let links: Vec<(u32, u32, u8)> = f["links"].as_array().unwrap().iter()
            .map(|l| (l[0].as_u64().unwrap() as u32 + 1, l[1].as_u64().unwrap() as u32 + 1, l[2].as_u64().unwrap() as u8))
            .collect();
        let backup_buyer = links.iter().find(|l| l.2 == 3).map(|l| (l.0, l.1));
        let terms: Vec<(String, i64)> = f["terms"].as_array().unwrap().iter()
            .map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_i64().unwrap())).collect();
        let mut result = serde_json::Map::new();
        result.insert("id".into(), f["id"].clone());
        for (name, late, lost) in [("on_time", 0.0, 0.0), ("half_late", 0.5, 0.0), ("half_lost", 0.0, 0.5)] {
            let input = SettleInput2W {
                parties: vec![1, 2], links: links.clone(), terms: terms.clone(), rounds_run: 0, state: vec![],
                epoch_ms: 5000, round_ms: 5000 * EPOCHS as u64, readings: readings(backup_buyer, late, lost), outages: vec![],
            };
            let value = match settle::settle(&wasm, &input, &[1e9, 1e9], &SettleLimits::default()) {
                Ok((pay, _)) => serde_json::json!(pay[0]),
                Err(e) => serde_json::json!(format!("error: {e}")),
            };
            result.insert(name.into(), value);
        }
        println!("PROBE {}", serde_json::Value::Object(result));
    }
}
