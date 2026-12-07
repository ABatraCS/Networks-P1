//! The files JalebiStreet offers its neighbours (submission/sell/w*/*.wasm,
//! built by examples/agreements/sell/build.py): embedded deal, "JalebiStreet
//! never pays", the arithmetic of each rule, and what each file would have
//! paid on the saved Round 3 readings. Checks the built wasm, not the source.
//!
//!     python3 examples/agreements/sell/build.py
//!     cargo test --offline --locked --release --features wasm --test a4_sell_files -- --nocapture
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{deal::Deal, settle::{self, SettleLimits}};
use std::path::PathBuf;
use switch_program_types::{OutageW, ReadingW};

const US: &str = "JalebiStreet";
const J: u32 = 29; // stand-in AS ids for the arithmetic
const T: u32 = 50;
const MB: u64 = 125_000; // bytes in one Mb

struct File { path: PathBuf, world: u32, kind: &'static str, wasm: Vec<u8>, deal: Deal }

fn files() -> Vec<File> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("submission/sell");
    let mut out = vec![];
    for world in 1..=4u32 {
        let Ok(dir) = std::fs::read_dir(root.join(format!("w{world}"))) else { continue };
        for path in dir.map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "wasm")) {
            let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
            let kind = if stem.ends_with("_cache_access") { "cache_access" } else if stem.ends_with("_transit") { "transit" }
                else if stem.ends_with("_peer") { "peer" } else { panic!("unknown kind: {stem}") };
            let wasm = std::fs::read(&path).unwrap();
            let deal = Deal::read(&wasm).unwrap_or_else(|e| panic!("{stem}: {e}"));
            out.push(File { path, world, kind, wasm, deal });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    assert!(!out.is_empty(), "no files: run examples/agreements/sell/build.py");
    out
}

fn name(f: &File) -> String { f.path.file_stem().unwrap().to_str().unwrap().into() }

/// Negotiated caps (build.py CAP_OVERRIDE): Bmobile declined #1540 in W4 and gets near transit at $125 or cache access at $85.
fn cap_override(n: &str) -> Option<u64> {
    match n { "w4_bmobile_near_transit" => Some(125), "w4_bmobile_cache_access" => Some(85), _ => None }
}

/// A cache-access file's bill when `share` of our Web and Video to them arrived on time: price x cache_mb x share, then the cap.
fn cache_bill(f: &File, share: f64) -> f64 {
    let full = term(f, "price") as f64 / 1e6 * term(f, "cache_mb") as f64 / 1e6;
    ((full * share * 1e4).round() / 1e4).min(f.deal.cap as f64)
}

fn term(f: &File, n: &str) -> i64 { f.deal.terms.iter().find(|t| t.0 == n).map_or(0, |t| t.3) }

/// What each party pays in dollars after the signed cap: [team, JalebiStreet].
fn pay(f: &File, ids: [u32; 2], rows: Vec<ReadingW>, outages: Vec<OutageW>) -> [f64; 2] {
    let input = f.deal.agreement(&ids).input(5000, 10000, rows, outages);
    let caps = vec![f.deal.cap as f64; 2];
    let (p, _) = settle::settle(&f.wasm, &input, &caps, &SettleLimits::default()).unwrap_or_else(|e| panic!("{}: {e}", name(f)));
    [(p[0] * 1e4).round() / 1e4, (p[1] * 1e4).round() / 1e4]
}

fn rd(from: u32, to: u32, epoch: u32, class: u8, on_time_mb: u64, late_mb: u64, lost_mb: u64) -> ReadingW {
    ReadingW { from, to, epoch, class, bytes: (on_time_mb + late_mb + lost_mb) * MB, on_time: on_time_mb * MB,
        late: late_mb * MB, lost: lost_mb * MB, ..Default::default() }
}

fn outage(as_id: u32, what: u8, start_ms: u64, end_ms: u64) -> OutageW { OutageW { as_id, what, start_ms, end_ms } }

#[test]
fn embedded_deals_are_as_specified() {
    for f in files() {
        let (d, n) = (&f.deal, name(&f));
        assert_eq!(d.abi, 2, "{n}");
        assert_eq!(d.world, f.world, "{n}");
        assert_eq!(d.parties.len(), 2, "{n}");
        assert_eq!(d.parties[1], US, "{n}");
        assert_ne!(d.parties[0], US, "{n}");
        let link = if f.kind == "transit" { "transit" } else { "peer" };
        assert_eq!(d.links, [(d.parties[0].clone(), US.to_string(), link.to_string())], "{n}: team first, buyer first");
        assert_eq!(d.rounds, 1, "{n}");
        let terms: Vec<(&str, i64)> = d.terms.iter().map(|t| (t.0.as_str(), t.3)).collect();
        match f.kind {
            "peer" => { assert_eq!(d.cap, 0, "{n}"); assert!(terms.is_empty(), "{n}"); }
            "transit" => {
                // Two tiers: near $0.50 capped at $100, full at our cost (W1 $0.80, W2 $0.85) capped at $300; 80 Mb free (adjacent), 160 (sector-mate) or 40 (across the ring).
                let (price, cap) = if n.ends_with("_near_transit") { (500_000, 100) } else { assert!(n.ends_with("_full_transit"), "{n}"); (if f.world == 1 { 800_000 } else { 850_000 }, 300) };
                // Caps raised to $250 / $400 except for the three teams messaged at the old caps.
                let old = ["w1_123455_", "w3_123455_", "w4_123455_", "w1_anycast_badgers_", "w2_anycast_badgers_", "w3_anycast_badgers_", "w4_anycast_owls_"].iter().any(|p| n.starts_with(p));
                let cap = cap_override(&n).unwrap_or(if old { cap } else if cap == 100 { 250 } else { 400 });
                assert_eq!(d.cap, cap, "{n}");
                let free = term(&f, "free_mb");
                assert!([40_000_000, 80_000_000, 160_000_000].contains(&free), "{n}: free_mb {free}");
                assert_eq!(terms, [("price", price), ("free_mb", free)], "{n}");
            }
            _ => {
                let max_mb = term(&f, "cache_mb");
                assert!(max_mb == 120_000_000 || max_mb == 192_000_000, "{n}: cache_mb {max_mb}");
                assert_eq!(terms, [("price", 750_000), ("cache_mb", max_mb)], "{n}");
                let cap = cap_override(&n).map_or((750_000 * (max_mb / 1_000_000) + 999_999) / 1_000_000, |c| c as i64);
                assert_eq!(d.cap as i64, cap, "{n}: cap = ceil(0.75 x max_mb) unless negotiated");
                assert!(d.reads.iter().any(|r| r.contains("One cache: about 120 Mb") && r.contains("$180") && r.contains("Two caches: about 192 Mb") && r.contains("$288")), "{n}");
            }
        }
        assert!(d.reads.iter().all(|r| !r.to_lowercase().contains("profit") && !r.contains("Round ")), "{n}: {:?}", d.reads);
        assert!(f.wasm.len() <= 1_048_576, "{n}"); // rules.json settlement_program.max_wasm_bytes
        assert_eq!(wasmtime::Module::new(&wasmtime::Engine::default(), &f.wasm).unwrap().imports().count(), 0, "{n}");
        assert_eq!(settle::abi(&f.wasm).unwrap(), 2, "{n}");
    }
}

#[test]
fn jalebistreet_never_pays() {
    // Each settle compiles the module, so the grid is kept to 72 cases a file.
    let volumes: [(u64, u64, u64); 3] = [(0, 0, 0), (900, 0, 0), (40, 300, 200)];
    let outages: [Vec<OutageW>; 4] = [vec![], vec![outage(T, 2, 0, 10_000)], vec![outage(J, 1, 6_000, 7_000)],
        vec![outage(J, 3, 0, 1), outage(T, 1, 9_999, 10_000)]];
    for f in files() {
        for out in &outages {
            for &(a_on, a_late, a_lost) in &volumes {
                for &(b_on, b_late, b_lost) in &volumes {
                    for class in [2u8, 4] {
                        let rows = vec![rd(J, T, 0, class, a_on, a_late, a_lost), rd(J, T, 1, class, a_on, 0, 0),
                                        rd(T, J, 0, class, b_on, b_late, b_lost), rd(T, J, 1, 1, b_lost, b_on, 0)];
                        let [team, us] = pay(&f, [T, J], rows, out.clone());
                        assert!(us <= 0.0 && team >= 0.0 && (us + team).abs() < 1e-6 && team <= f.deal.cap as f64 + 1e-6,
                                "{}: team {team}, us {us}", name(&f));
                    }
                }
            }
        }
    }
}

#[test]
fn rule_arithmetic() {
    for f in files() {
        let n = name(&f);
        let p = |rows, out| pay(&f, [T, J], rows, out);
        assert_eq!(p(vec![], vec![]), [0.0, 0.0], "{n}"); // nothing crossed, nothing owed
        match f.kind {
            "peer" => assert_eq!(p(vec![rd(J, T, 0, 1, 500, 0, 0), rd(T, J, 1, 2, 300, 9, 9)], vec![]), [0.0, 0.0], "{n}"),
            "transit" => {
                let price = term(&f, "price") as f64 / 1e6;
                let free = (term(&f, "free_mb") / 1_000_000) as u64;
                let cap = f.deal.cap as f64;
                let bill = |mb: f64| ((price * mb * 1e4).round() / 1e4).min(cap);
                // price x (Mb crossed - free), late and lost included, either way, any class.
                let x = free + 40;
                assert_eq!(p(vec![rd(T, J, 0, 1, x - 60, 0, 0), rd(J, T, 1, 3, 30, 20, 10)], vec![]), [bill(40.0), -bill(40.0)], "{n}");
                // At or under the free Mb, nothing; an outage changes nothing by itself.
                assert_eq!(p(vec![rd(T, J, 0, 2, free, 0, 0)], vec![outage(T, 2, 0, 10_000)]), [0.0, 0.0], "{n}");
                // The cap holds.
                assert_eq!(p(vec![rd(T, J, 0, 2, free + 5000, 0, 0)], vec![]), [cap, -cap], "{n}");
            }
            _ => {
                let (cap, bill) = (f.deal.cap as f64, |share: f64| cache_bill(&f, share));
                // All of our Web and Video to them on time: the full fee, however much crossed.
                assert_eq!(p(vec![rd(J, T, 0, 2, 900, 0, 0), rd(J, T, 1, 1, 5, 0, 0)], vec![]), [cap, -cap], "{n}");
                // Scaled by the on-time share over the whole round: 300 of 400 Mb on time is 3/4 of the fee.
                assert_eq!(p(vec![rd(J, T, 0, 2, 200, 50, 0), rd(J, T, 1, 1, 100, 0, 50)], vec![]), [bill(0.75), -bill(0.75)], "{n}");
                // Only our Web and Video to them count: their traffic to us, and our Calls and Trading, do not.
                assert_eq!(p(vec![rd(J, T, 0, 1, 10, 10, 0), rd(T, J, 0, 2, 0, 0, 500), rd(J, T, 0, 3, 0, 0, 90),
                                  rd(J, T, 1, 4, 0, 90, 0)], vec![]), [bill(0.5), -bill(0.5)], "{n}");
                // Outages change nothing by themselves; only what arrived counts.
                assert_eq!(p(vec![rd(J, T, 0, 2, 40, 0, 0)], vec![outage(T, 2, 0, 10_000)]), [cap, -cap], "{n}");
                // Nothing of ours delivered on time: nothing owed.
                assert_eq!(p(vec![rd(J, T, 0, 2, 0, 0, 70)], vec![]), [0.0, 0.0], "{n}");
            }
        }
    }
}

/// The saved Round 3 readings between us and `team` in `world`: (their AS, our AS, rows).
fn real(world: u32, team: &str) -> Option<(u32, u32, Vec<ReadingW>)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("runs/readings-w{world}-r3.csv"));
    let text = std::fs::read_to_string(path).ok()?;
    let (mut them, mut us, mut rows) = (None, None, vec![]);
    for line in text.lines().skip(1) {
        let c: Vec<&str> = line.split(',').collect();
        if c.len() != 15 { continue; }
        let pair = (c[1] == team && c[3] == US) || (c[1] == US && c[3] == team);
        if !pair { continue; }
        let n = |i: usize| c[i].parse::<u64>().unwrap();
        let (from, to) = (n(0) as u32, n(2) as u32);
        if c[1] == US { us = Some(from); them = Some(to); } else { us = Some(to); them = Some(from); }
        rows.push(ReadingW { from, to, epoch: n(4) as u32, class: n(7) as u8, bytes: n(9), on_time: n(10), late: n(11),
            lost: n(12), returned: n(13), returned_on_time: n(14) });
    }
    Some((them?, us?, rows))
}

#[test]
fn bills_on_saved_round_3_readings() {
    println!("{:<44} {:>9} {:>10}", "file", "Mb", "would pay");
    for f in files() {
        let Some((them, us, rows)) = real(f.world, &f.deal.parties[0]) else {
            println!("{:<44} {:>9} {:>10}", name(&f), "-", "no readings");
            continue;
        };
        let mb = rows.iter().map(|r| r.bytes).sum::<u64>() as f64 / MB as f64;
        let [team, we] = pay(&f, [them, us], rows.clone(), vec![]);
        println!("{:<44} {:>9.1} {:>10.2}", name(&f), mb, team);
        assert!(we <= 0.0, "{}", name(&f));
        match f.kind {
            "peer" => assert_eq!(team, 0.0, "{}", name(&f)),
            "transit" => {
                let want = (term(&f, "price") as f64 / 1e6 * (mb - term(&f, "free_mb") as f64 / 1e6).max(0.0)).min(f.deal.cap as f64);
                assert!((team - want).abs() < 0.01, "{}: {team} for {mb} Mb, expected {want}", name(&f))
            }
            _ => {
                // cache_mb x price, scaled by the on-time share of our Web and Video to them.
                let ours = rows.iter().filter(|r| r.from == us && r.to == them && (r.class == 1 || r.class == 2));
                let (sent, on) = ours.fold((0u64, 0u64), |(s, o), r| (s + r.bytes, o + r.on_time.min(r.bytes)));
                let want = if sent == 0 { 0.0 } else { cache_bill(&f, on as f64 / sent as f64) };
                assert!((team - want).abs() < 0.01, "{}: {team}, expected {want}", name(&f));
            }
        }
    }
}

/// For review by a person or an agent: writes target/sell-review/<name>.txt with what the built wasm
/// itself holds (embedded deal) and what it pays on fixed scenarios. Run with `-- --ignored dump_for_review`.
#[test]
#[ignore]
fn dump_for_review() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/sell-review");
    std::fs::create_dir_all(&dir).unwrap();
    for f in files() {
        let d = &f.deal;
        let mut t = format!("FILE {}.wasm ({} bytes)\nEMBEDDED DEAL (read from the wasm)\nworld: {}\nparties: {:?}\nlinks (first buys from second for transit): {:?}\ncap: ${} a round per party\nrounds: {}\nterms: {:?}\nreads:\n",
            name(&f), f.wasm.len(), d.world, d.parties, d.links, d.cap, d.rounds,
            d.terms.iter().map(|x| format!("{} = {} {}", x.0, x.2, x.1)).collect::<Vec<_>>());
        for r in &d.reads { t += &format!("  - {r}\n"); }
        t += "\nPAYMENTS (the wasm's settle run in the kit; a round is two 5 s periods; dollars; positive = pays, negative = receives)\n";
        let cases: Vec<(&str, Vec<ReadingW>, Vec<OutageW>)> = vec![
            ("nothing crossed, no outage", vec![], vec![]),
            ("100 Mb Web team->JalebiStreet on time", vec![rd(T, J, 0, 1, 100, 0, 0)], vec![]),
            ("100 Mb Video JalebiStreet->team on time", vec![rd(J, T, 1, 2, 100, 0, 0)], vec![]),
            ("50 Mb Calls each way, of which 20 Mb late each way", vec![rd(T, J, 0, 3, 30, 20, 0), rd(J, T, 0, 3, 30, 20, 0)], vec![]),
            ("5000 Mb Video team->JalebiStreet on time", vec![rd(T, J, 0, 2, 5000, 0, 0)], vec![]),
            ("100 Mb Web team->JalebiStreet on time; the team has a link outage in the first 5 s period only", vec![rd(T, J, 0, 1, 100, 0, 0)], vec![outage(T, 2, 1_000, 3_000)]),
            ("100 Mb Web team->JalebiStreet on time; JalebiStreet has a link outage for the whole round", vec![rd(T, J, 0, 1, 100, 0, 0)], vec![outage(J, 2, 0, 10_000)]),
        ];
        for (label, rows, outs) in cases {
            let p = pay(&f, [T, J], rows, outs);
            t += &format!("  {label}: team {:.2}, JalebiStreet {:.2}\n", p[0], p[1]);
        }
        std::fs::write(dir.join(format!("{}.txt", name(&f))), t).unwrap();
    }
}
