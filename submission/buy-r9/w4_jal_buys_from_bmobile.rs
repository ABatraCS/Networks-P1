//! World 4: JalebiStreet (party 0) buys full transit from Bmobile (party 1) for Round 9.
//! [user, 2026-12-09] $0.50 per Mb crossing between us, either direction, that arrives on time
//! end to end (late and lost free). Refund: [user] $0.50 back for every Mb JalebiStreet hands to
//! Bmobile that arrives late or is lost; below $0 the seller pays JalebiStreet the difference.
//! Cap $150 either way. No fixed fee. 1 round. [claude] built.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> Bmobile
    let theirs = input.sum(1, 0, |_| true); // Bmobile -> JalebiStreet
    // The first `free` Mb on time each round (both directions together) are not billed.
    let free_bytes = (input.term("free").max(0) as u64) / 8; // term is Mb x 1e6; 1 Mb = 125,000 bytes
    let billed = ours.on_time.saturating_add(theirs.on_time).saturating_sub(free_bytes);
    let mut owed = wire::per_mb(input.term("price"), billed);
    // Refund: $0.50 back for every Mb JalebiStreet handed the seller that was late or lost.
    owed -= wire::per_mb(input.term("refund"), ours.late.saturating_add(ours.lost));
    // Cache access (was #1653): Bmobile pays $0.75 per Mb for cache_mb (120 Mb) times the on-time share of
    // JalebiStreet's Web and Video to Bmobile, at most $85. Nothing sent, nothing owed.
    let (us, them) = (input.as_id(0), input.as_id(1));
    let (mut sent, mut sent_on) = (0u64, 0u64);
    for r in input.readings.iter().filter(|r| r.from == us && r.to == them && (r.class == 1 || r.class == 2)) {
        sent = sent.saturating_add(r.bytes);
        sent_on = sent_on.saturating_add(r.on_time.min(r.bytes));
    }
    if sent > 0 {
        let full = (input.term("cache_mb").max(0) as u64) / 8;
        let billed_cache = (full as u128 * sent_on as u128 / sent as u128) as u64;
        owed -= wire::per_mb(input.term("cache_price"), billed_cache).clamp(0, 85_000_000);
    }
    let owed = owed.clamp(-150_000_000, 150_000_000); // cap $150 either way
    let mut out = input.out();
    if owed != 0 {
        out.pay(0, 1, owed); // positive: JalebiStreet pays Bmobile; negative: Bmobile pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["JalebiStreet", "Bmobile"],
    links: [("JalebiStreet", "Bmobile", "transit")],
    cap: 150,
    rounds: 1,
    terms: [
        ("price", "$/Mb on time", 0.50),
        ("free", "Mb", 140.0),
        ("refund", "$/Mb late or lost", 0.50),
        ("cache_price", "$/Mb", 0.75),
        ("cache_mb", "Mb", 120.0),
    ],
    reads: [
        "JalebiStreet buys transit from Bmobile.",
        "JalebiStreet pays Bmobile $0.50 for every Mb that crosses between them, either way, and arrives on time. Late or lost Mb are free.",
        "The first 140 on-time Mb each round are free: about what free peering between us would carry anyway.",
        "Bmobile pays back $0.50 for every Mb from JalebiStreet that is late or lost.",
        "Includes cache access (replaces #1653): Bmobile pays $0.75/Mb for 120 Mb of cache traffic a round,",
        "times the on-time share of JalebiStreet's Web and Video to Bmobile, at most $85. It comes off the bill.",
        "At most $150 in a round. No fixed fee.",
        "Runs 1 round.",
    ],
}
