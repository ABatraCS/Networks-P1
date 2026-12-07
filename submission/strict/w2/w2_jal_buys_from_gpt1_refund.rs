//! World 2: JalebiStreet (party 0) buys transit from GPT 1 (party 1), replacing #1273
//! ($0.65 per on-time Mb, cap $200). The milder fallback to the strict file. [user, 2026-12-07]
//!
//! Bill: $0.50 per Mb that crosses between us, either way, and arrives on time end to end.
//! Refund (the R17 template's kind): in a round where under 70% of JalebiStreet's traffic
//! handed to GPT 1 arrives on time, $30 comes off the bill (never below $0). Cap $150.
//! R7: 48% of what we handed GPT 1 arrived on time; R6: 58%.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> GPT 1
    let theirs = input.sum(1, 0, |_| true); // GPT 1 -> JalebiStreet
    let mut owed = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    if ours.bytes > 0 && (ours.on_time as i128) * 1_000_000 < input.term("min_on_time") as i128 * ours.bytes as i128 {
        owed -= input.term("refund");
    }
    let mut out = input.out();
    if owed > 0 {
        out.pay(0, 1, owed.min(150_000_000)); // JalebiStreet pays GPT 1
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "GPT 1"],
    links: [("JalebiStreet", "GPT 1", "transit")],
    cap: 150,
    rounds: 1,
    terms: [
        ("price", "$/Mb", 0.50),
        ("min_on_time", "fraction", 0.70),
        ("refund", "$", 30.00),
    ],
    reads: [
        "JalebiStreet buys transit from GPT 1 in World 2.",
        "JalebiStreet pays GPT 1 $0.50 per Mb that crosses between them, in either direction, and arrives on time end to end. Late and lost traffic costs nothing.",
        "In a round where less than 70% of JalebiStreet's traffic handed to GPT 1 arrives on time, GPT 1 refunds $30 of the bill (never below $0).",
        "Payments are capped at $150 per round. No fixed fee or allowance.",
        "The agreement runs for one round, then renews one round at a time unless either party declines renewal.",
    ],
}
