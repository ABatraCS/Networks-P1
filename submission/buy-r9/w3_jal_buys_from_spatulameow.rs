//! World 3: JalebiStreet (party 0) buys full transit from spatulameow (party 1) for Round 9.
//! [user, 2026-12-09] $0.50 per Mb crossing between us, either direction, that arrives on time
//! end to end (late and lost free). Refund: [user] $0.25 back for every Mb JalebiStreet hands to
//! spatulameow that arrives late or is lost; below $0 the seller pays JalebiStreet the difference.
//! Cap $300 either way. No fixed fee. 1 round. [claude] built.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> spatulameow
    let theirs = input.sum(1, 0, |_| true); // spatulameow -> JalebiStreet
    // The first `free` Mb on time each round (both directions together) are not billed.
    let free_bytes = (input.term("free").max(0) as u64) / 8; // term is Mb x 1e6; 1 Mb = 125,000 bytes
    let billed = ours.on_time.saturating_add(theirs.on_time).saturating_sub(free_bytes);
    let mut owed = wire::per_mb(input.term("price"), billed);
    // Refund: $0.25 back for every Mb JalebiStreet handed the seller that was late or lost.
    owed -= wire::per_mb(input.term("refund"), ours.late.saturating_add(ours.lost));
    // Cache access (was #1480): spatulameow pays $0.75 per Mb for cache_mb (120 Mb) times the on-time share of
    // JalebiStreet's Web and Video to spatulameow, at most $90. Nothing sent, nothing owed.
    let (us, them) = (input.as_id(0), input.as_id(1));
    let (mut sent, mut sent_on) = (0u64, 0u64);
    for r in input.readings.iter().filter(|r| r.from == us && r.to == them && (r.class == 1 || r.class == 2)) {
        sent = sent.saturating_add(r.bytes);
        sent_on = sent_on.saturating_add(r.on_time.min(r.bytes));
    }
    if sent > 0 {
        let full = (input.term("cache_mb").max(0) as u64) / 8;
        let billed_cache = (full as u128 * sent_on as u128 / sent as u128) as u64;
        owed -= wire::per_mb(input.term("cache_price"), billed_cache).clamp(0, 90_000_000);
    }
    let owed = owed.clamp(-300_000_000, 300_000_000); // cap $300 either way
    let mut out = input.out();
    if owed != 0 {
        out.pay(0, 1, owed); // positive: JalebiStreet pays spatulameow; negative: spatulameow pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "spatulameow"],
    links: [("JalebiStreet", "spatulameow", "transit")],
    cap: 300,
    rounds: 1,
    terms: [
        ("price", "$/Mb on time", 0.50),
        ("free", "Mb", 140.0),
        ("refund", "$/Mb late or lost", 0.25),
        ("cache_price", "$/Mb", 0.75),
        ("cache_mb", "Mb", 120.0),
    ],
    reads: [
        "JalebiStreet buys transit from spatulameow.",
        "JalebiStreet pays spatulameow $0.50 for every Mb that crosses between them, either way, and arrives on time. Late or lost Mb are free.",
        "The first 140 on-time Mb each round are free: about what free peering between us would carry anyway.",
        "spatulameow pays back $0.25 for every Mb from JalebiStreet that is late or lost.",
        "Includes cache access (replaces #1480): spatulameow pays $0.75/Mb for 120 Mb of cache traffic a round,",
        "times the on-time share of JalebiStreet's Web and Video to spatulameow, at most $90. It comes off the bill.",
        "At most $300 in a round. No fixed fee.",
        "Runs 1 round.",
    ],
}
